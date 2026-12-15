# Plan: Global Media Shortcuts (macOS)

## Table of Contents

- [Summary](#summary)
- [User experience on macOS](#user-experience-on-macos)
- [Technical Approach](#technical-approach)
- [Component Breakdown](#component-breakdown)
- [Dependencies](#dependencies)
- [External / Vendor Documentation Evidence](#external--vendor-documentation-evidence)
- [Flow](#flow)
- [Risk Assessment](#risk-assessment)

## Summary

This plan adds a `MacRegistry` backend behind the existing `ShortcutRegistry` trait, plus a tiny per-user agent. The agent is the same binary, run as `global-media-shortcuts agent` from a background-only app bundle by a LaunchAgent. It owns ⌘⌥{Space,↑,↓,←,→} through Carbon `RegisterEventHotKey` and, on press, posts the **native** media key events (`NX_KEYTYPE_*`). macOS then applies its own volume step, HUD and Now Playing routing. Conflicting macOS system shortcuts are listed and always overridden, the same as on KDE. The planner, backup format and CLI flow from Phase 1 are reused, with two small extensions: per-backend binding tables, and a `commit()` / `health()` hook. The binary is cross-compiled in the same pinned Rust container (podman/docker) against the host's macOS SDK, mounted read-only.

## User experience on macOS

What the user sees during `make install`, in order.

**1. Terminal: build and notice** (FR10, FR17). The exact wording is settled in `cli.rs` / `build.sh`. Example:

```text
>> Using docker with pinned image docker.io/library/rust:1.100.1-alpine3.25 (build-only container)
>> Cross-compiling for macOS (aarch64-apple-darwin) with SDK MacOSX27.2.sdk (read-only, build step only)
>> Built dist/Global Media Shortcuts.app
>> Installed ~/Applications/Global Media Shortcuts.app
Global Media Shortcuts will bind:
  Cmd+Option+Space  -> Play/Pause      (media/play)
  Cmd+Option+Up     -> Volume up       (media/sound_up)
  Cmd+Option+Down   -> Volume down     (media/sound_down)
  Cmd+Option+Left   -> Previous track  (media/previous)
  Cmd+Option+Right  -> Next track      (media/next)
  (If you swapped Control and Command, press Ctrl+Alt on that keyboard.)

NOTE: any other shortcut that uses these key combinations is always overridden.
The following system shortcuts will be overridden:
  Cmd+Option+Space  was "Show Finder search window" (symbolichotkeys/65)  -> now media/play
App shortcuts using these keys (e.g. VS Code ⌥⌘←/→/↑/↓, Chrome ⌥⌘←/→) will not reach those apps while installed.

Installed. Backup: ~/.local/state/global-media-shortcuts/backup.json

One more step: allow "Global Media Shortcuts" in Accessibility.
macOS requires this so the tool can send the media keys (play/pause, volume, next/previous).
It does not let the tool read what you type.
  1. In the macOS dialog, click "Open System Settings" (it is opened for you now).
  2. Turn on "Global Media Shortcuts" (macOS asks for your password or Touch ID).
The shortcuts work as soon as it is on. Check with: make status
```

**2. macOS notification "Background Items Added"** (macOS 13+, shown by the OS when the LaunchAgent is first loaded). It names "Global Media Shortcuts" and points to System Settings → General → Login Items & Extensions. The item appears there under *Allow in the Background*, enabled. The exact wording varies by macOS version.

**3. macOS system dialog**, shown by the agent's first `CGRequestPostEventAccess()`. It says roughly *"'Global Media Shortcuts' would like to control this computer using accessibility features"*, with **Open System Settings** and **Deny** buttons. The OS shows it once per app identity.

**4. System Settings → Privacy & Security → Accessibility** opens, showing "Global Media Shortcuts" (generic app icon) with its switch off. The user turns it on and authenticates. Nothing needs restarting: the agent checks again on the next key press, and `agent.json` updates.

**5. Afterwards:** no Dock icon and no menu-bar icon (`LSUIElement`). The tool is visible only in Login Items, the Accessibility list, and Activity Monitor (`global-media-shortcuts`). Pressing a combination gives the same HUD as the media keys. ⌘⌥Space no longer opens the Finder search window.

**If the user denies or skips the permission:** the hot keys are registered but do nothing. `make status` prints `NOT active (Accessibility not granted)` and the command that reopens the pane. Running `make install` again also reopens it.

**After an update (binary changed):** before replacing the bundle, `make install` prints:

```text
>> The app changed since the last install. macOS ties the Accessibility permission to the exact app,
>> so it will ask once more. Clearing the old entry (tccutil reset Accessibility io.github.fabiornobrega.global-media-shortcuts).
```

Steps 3–4 above then repeat. Reinstalling the same version never asks again (FR14).

**If the system shortcut doesn't release live:** this is decided once by the device test, not detected at runtime. If `activateSettings -u` turns out to be insufficient on macOS 27, every install that overrides a system shortcut ends with `Log out and back in once to finish freeing Cmd+Option+Space.` (FR11).

**Uninstall:** the terminal lists each restored system shortcut, for example `Restored symbolichotkeys/65: [Cmd+Option+Space]`. The Login Items entry disappears, and the Accessibility row is removed with `tccutil reset Accessibility <bundle id>`, per user, without `sudo`. If that fails, uninstall prints a one-line hint to remove it by hand.

## Technical Approach

**Why an agent, and why media key events.** The alternatives considered:

| Option | Verdict |
| --- | --- |
| Settings-only binding (like KDE) | Impossible: macOS system shortcuts have no media or volume actions. |
| CoreAudio volume + private MediaRemote `MRMediaRemoteSendCommand` | Rejected. It reimplements volume (no HUD, wrong step; breaks rule 1). MediaRemote is private and restricted to entitled processes since macOS 15.4. |
| `osascript` / AppleScript per player | Rejected: player-specific, no HUD, and needs an Automation permission per app. |
| **Carbon hot key + posted `NX_SYSDEFINED` media event** | **Chosen.** It uses the exact event that F7–F12 produce, so macOS behaves natively (FR7, FR8). Hot key registration needs no permission. Posting needs Accessibility (FR17b). |
| `CGEventTap` / Input Monitoring | Rejected: it would see every keystroke (rule 2). |

**Modifiers (FR9).** macOS applies "Modifier Keys" remapping (`com.apple.keyboard.modifiermapping.*`, HID usage swaps) in the HID event system, before WindowServer, Carbon hot keys or apps see the event. The agent registers `cmdKey | optionKey` and never inspects physical keys. On the reference machine's built-in keyboard (Ctrl ↔ Cmd swapped), the physical Ctrl+Alt+… therefore produces ⌘⌥… and triggers the binding. On a keyboard without the swap, the user presses ⌘⌥.

**Mapping the agent onto `ShortcutRegistry`** (rule 8: the planner and CLI stay backend-agnostic):

- `media/<name>` actions (`play`, `sound_up`, `sound_down`, `previous`, `next`) are the agent's bindings. Their single source of truth is the LaunchAgent plist's `ProgramArguments` (`agent media/play=Meta+Alt+Space …`), so there's no extra config file. `get_keys` reads the pending state, which is loaded from the plist through `plutil -convert json`. `set_keys` updates the pending state.
- `symbolichotkeys/<id>` actions are macOS system shortcuts. An enabled entry whose `(virtualKey, modifiers & !0x800000)` translates to a known combination yields `[seq(qt)]`. A disabled one yields `[]`. `set_keys(id, [])` sets `enabled = 0` (override, FR11). `set_keys(id, [k])`, where `k` equals the stored value, sets `enabled = 1` (restore). Any other value is rejected, because the planner never produces one. Writes go through `defaults write com.apple.symbolichotkeys AppleSymbolicHotKeys -dict-add <id> <xml>` (cfprefsd-safe), and the `value` is preserved byte-for-byte.
- `actions_using(key)` returns the `media/*` actions that hold the key, plus the enabled symbolic hotkeys that match it.
- Key ints stay in the **canonical Qt encoding** already used by `shortcuts.rs` and `backup.json`. On the Mac backend, `Meta` means Command and `Alt` means Option. Only `macos/keys.rs` translates:

  | Qt | macOS virtual key | Carbon modifiers | `symbolichotkeys` flags |
  | --- | --- | --- | --- |
  | Space | `kVK_Space` 0x31 | Command (Meta) `1<<8` | Command `0x100000` |
  | Left / Right | 0x7B / 0x7C | Option (Alt) `1<<11` | Option `0x80000` |
  | Down / Up | 0x7D / 0x7E | Control `1<<12`, Shift `1<<9` | Control `0x40000`, Shift `0x20000` (the function flag `0x800000` is ignored) |

  ⌘⌥Space = Qt `Meta+Alt+Space` ↔ `(0x31, 0x0900)` ↔ flags `1572864` (`0x180000`). That's the value found in shortcut 65.

**Trait and table changes (small, backward compatible):**

- `registry.rs`:
  - add `fn commit(&mut self) -> Result<()> { Ok(()) }`. The CLI calls it once after applying an install or uninstall, **before** `store.remove_all()`. KDE: no-op. macOS:
    1. write or remove the LaunchAgent plist;
    2. `launchctl bootout gui/$UID/<label>`, ignoring "not loaded";
    3. `launchctl bootstrap gui/$UID <plist>`, when bindings exist;
    4. run `activateSettings -u` if a symbolic hotkey changed. If the device test showed that a logout is still needed, print the "log out once" line whenever a symbolic hotkey changed;
    5. on install, wait up to 2 s for `agent.json`. If Accessibility isn't granted yet, print the onboarding text and `open "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"`.
  - add `fn health(&self, key: i32) -> Option<String> { None }`. `status` prints it next to the line and counts the line as not active when it is `Some` (FR18).
- `shortcuts.rs`:
  - add `enum Backend { Kde, Mac }`, `fn bindings(Backend) -> [Binding; 5]` and `fn current_backend()`. The KDE table is unchanged (`Ctrl+Alt+…` → `kmix`/`mediacontrol`). The Mac table is `Meta+Alt+…` → `media/*`, with the same labels.
  - add `fn display(code, Backend)`, which prints `Cmd+Option+…` on Mac and `Ctrl+Alt+…` on KDE.
- `cli.rs`:
  - `install`, `uninstall` and `status` take `&[Binding]` and the `Backend` from `main.rs`;
  - install also prints a backend-provided notice: `ShortcutRegistry::install_notice() -> Option<String>`, defaulted to `None`. Mac returns the swap hint and the app-shortcut warning (FR10).

**Agent (`src/macos/agent.rs` + `ffi.rs`, `cfg(target_os = "macos")`):**

1. Parse `media/<name>=<combo>` arguments into `(NX code, virtual key, Carbon modifiers)`.
2. `CGRequestPostEventAccess()` once at start (system prompt). `CGPreflightPostEventAccess()` is called again on each press until access is granted. `agent.json` is rewritten whenever the state changes.
3. `InstallEventHandler(GetApplicationEventTarget(), …)` for `kEventClassKeyboard` / `kEventHotKeyPressed` + `kEventHotKeyReleased`. Then one `RegisterEventHotKey(vk, mods, id, target, kEventHotKeyExclusive, …)` per binding. Each per-combo `OSStatus` is recorded in `agent.json`.
4. On press, post a key-down and a key-up event. The event is built with `NSEvent otherEventWithType:NSEventTypeSystemDefined(14) location:{0,0} modifierFlags:0xa00|0xb00 timestamp:0 windowNumber:0 context:nil subtype:8 data1:(nx<<16)|(0xa|0xb)<<8 data2:-1`, converted with `.CGEvent`, then sent with `CGEventPost(kCGHIDEventTap, …)`. The flags explicitly exclude Command and Option, so macOS doesn't apply ⌥+Volume ("open Sound settings").
5. Volume only: on press, start a `CFRunLoopTimer` (first fire after `NSEvent.keyRepeatDelay`, then every `NSEvent.keyRepeatInterval`), which posts another step each tick. On release, invalidate it. While the key is held, any OS-delivered repeat presses are ignored. Evidence (Lanterna PR #227, macOS 26) says Carbon hot keys don't auto-repeat, and the SDK has no no-repeat option, so the agent must provide the repeat itself.
6. `RunApplicationEventLoop()`. No polling, no network, no other input APIs.

FFI is hand-written: about 150 lines of `extern "C"` for Carbon, CoreGraphics and CoreFoundation, plus `objc_getClass` / `sel_registerName` / `objc_msgSend`, transmuted to exact function-pointer types for arm64. All `unsafe` stays in `ffi.rs`. No new crates (rule 9).

**App bundle and LaunchAgent:**

- `dist/Global Media Shortcuts.app/Contents/{Info.plist, MacOS/global-media-shortcuts}`. `Info.plist` sets:
  - `CFBundleIdentifier = io.github.fabiornobrega.global-media-shortcuts`;
  - `CFBundleExecutable`;
  - `CFBundleName`;
  - `CFBundleShortVersionString` (from `Cargo.toml`);
  - `LSUIElement = true`;
  - `LSMinimumSystemVersion = 13.0`.

  The bundle is assembled on the host by `build.sh` and signed with `/usr/bin/codesign --force --sign - --identifier <bundle id>` (part of macOS).
- LaunchAgent `~/Library/LaunchAgents/io.github.fabiornobrega.global-media-shortcuts.plist`:
  - `Label`;
  - `ProgramArguments` = [bundle executable, `agent`, bindings…];
  - `RunAtLoad = true`;
  - `KeepAlive = { SuccessfulExit = false }`;
  - `LimitLoadToSessionType = Aqua`;
  - `ProcessType = Interactive`;
  - `AssociatedBundleIdentifiers = [bundle id]`, so Login Items shows the app name;
  - `StandardErrorPath = ~/Library/Logs/global-media-shortcuts.log`.

  `macos/launchd.rs` renders it as XML text and parses bindings back from the `plutil` JSON.

**Platform detection (`platform.rs`):** add `macos_version: Option<(u32, u32)>`, read from `sw_vers -productVersion` through a pure `parse_version`. `check_supported` accepts `os == "macos"` with major ≥ 13 (FR16). Linux rules are unchanged. The test `rejects_others` is updated.

**Build: cross-compiled in the pinned container (FR17).** The engine order is the same as on Linux: podman → docker → host cargo → rustup.

- A separate `Containerfile.macos` holds the macOS stages. This leaves the Linux `Containerfile` byte-identical to Phase 1, so SteamOS Podman never parses the SDK bind mount (implementation amendment, 2026-12-14):

  ```dockerfile
  FROM ${RUST_IMAGE} AS toolchain-macos
  RUN rustup target add aarch64-apple-darwin x86_64-unknown-linux-musl  # both pre-installed: rust-toolchain.toml never downloads at test time
  # rust-lld ships with Rust; the SDK's .tbd stubs resolve framework symbols.
  ENV SDKROOT=/sdk MACOSX_DEPLOYMENT_TARGET=13.0 \
      CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER=rust-lld

  FROM toolchain-macos AS build-macos
  WORKDIR /src
  COPY . .
  RUN --mount=type=bind,from=sdk,target=/sdk \
      cargo build --release --locked --target aarch64-apple-darwin

  FROM scratch AS export-macos
  COPY --from=build-macos /src/target/aarch64-apple-darwin/release/global-media-shortcuts /global-media-shortcuts
  ```

- `scripts/build.sh` on `Darwin`:
  1. Resolve the SDK with `xcrun --show-sdk-path`. If it's missing, stop with the `xcode-select --install` hint.
  2. `<engine> build --build-context sdk="$SDK" --target export-macos --output type=local,dest=dist -t localhost/global-media-shortcuts-build-macos .`. The SDK is a BuildKit/Buildah bind mount, so it's never stored in a layer.
  3. Print the SDK name.
  4. Assemble `dist/Global Media Shortcuts.app` and ad-hoc sign it on the host.
- `build.sh test` on Darwin runs in the `toolchain-macos` image: `cargo test --locked`, then `cargo check --locked --target aarch64-apple-darwin`. The first command runs every pure test, including the macOS modules, on Linux. The second type-checks the `cfg(macos)` FFI and agent code without needing the SDK. There's no host Rust.
- Fallback when no engine works (`GMS_NO_CONTAINER=1`, or none present): host cargo or user-local rustup, then a native `cargo build --release --locked` (needs the CLT linker), and the same bundle step.
- `Makefile`:
  - `check-platform` branches on `uname -s`: Linux keeps the KDE check; Darwin passes, and the binary does the version check.
  - Replace GNU-only `install -Dm755` with `mkdir -p` + `install -m755`.
  - Darwin `install`: if the installed bundle's executable is byte-identical (`cmp -s`), leave it in place (FR14). If a different one is installed, print the update notice, run `tccutil reset Accessibility <bundle id>` (failure is only a warning), then replace the bundle with `ditto`. Then `ln -sf` to `~/.local/bin`, then `global-media-shortcuts install`.
  - Darwin `uninstall`: run the binary's uninstall, then remove the bundle and the link.
  - `clean` also removes the `-build-macos` image tag.
  - Update the `help` banner.

## Component Breakdown

**Existing files to modify:**

- `Cargo.toml`: move `zbus` to `[target.'cfg(target_os = "linux")'.dependencies]`. Frameworks are linked with `#[link(name = "Carbon", kind = "framework")]` etc. in `ffi.rs`. No `build.rs`.
- `Containerfile.macos` (new): the `toolchain-macos`, `build-macos` and `export-macos` stages. `Containerfile` is unchanged.
- `scripts/build.sh`: the Darwin branch (container cross-build, SDK bind mount, bundle + codesign, test mode), with the fallback.
- `Makefile`: as described above.
- `src/main.rs`:
  - `cfg`-select `kde::KdeRegistry` (Linux) or `macos::MacRegistry` (macOS);
  - the hidden `agent` subcommand on macOS;
  - pass `bindings(current_backend())`.
- `src/registry.rs`: `commit()`, `health()`, `install_notice()` and `describe()` default methods. `describe` gives the friendly name of a system shortcut, for example "Show Finder search window". `InMemoryRegistry` records `commit` calls and can simulate `health` problems.
- `src/shortcuts.rs`: `decode` now uses Qt's modifier order (Meta+Ctrl+Alt+Shift), so `Meta+Alt+…` round-trips. KDE's `Ctrl+Alt+…` text is unchanged.
- `src/shortcuts.rs`: `Backend`, `bindings()` and `display()`.
- `src/cli.rs`: take bindings and backend; call `commit()`; print the notice and `health()`.
- `src/platform.rs`: macOS detection and version gate.
- `src/kde.rs`: `#![cfg(target_os = "linux")]`.
- `README.md` (FR20), `AGENTS.md` (FR21), `specs/Roadmap.md` (FR22).

**New files to create:**

- `src/macos/mod.rs`: `MacRegistry` (cfg macos) and module wiring.
- `src/macos/keys.rs`: pure. Qt ↔ (virtual key, Carbon modifiers, symbolic-hotkey flags), plus the `media/<name>` ↔ `NX_KEYTYPE` table.
- `src/macos/symbolic.rs`: pure. Parses the `plutil -convert json` output of `com.apple.symbolichotkeys`, matches conflicts, renders the `-dict-add` XML value, and holds an id → name table (60, 61, 64 Spotlight, 65 Finder search window, 32–36, 79–82).
- `src/macos/launchd.rs`: pure. Renders the LaunchAgent plist, and parses the plist JSON and `agent.json`.
- `src/macos/ffi.rs`: cfg macos. Carbon, CoreGraphics, CoreFoundation and objc bindings.
- `src/macos/agent.rs`: cfg macos. The event loop, repeat timer and status file.
- `packaging/macos/Info.plist`: bundle template.

## Dependencies

- macOS 13 or later in an Aqua (GUI) session. Verified only on macOS 27.2.1, MacBook Air M4.
- Podman or Docker with BuildKit/`--build-context` support. Docker 29.9.3 is present on the reference machine. Otherwise the host cargo/rustup fallback is used.
- Xcode Command Line Tools: the source of the macOS SDK (both paths) and the linker (fallback path only).
- OS tools: `codesign`, `launchctl`, `plutil`, `defaults`, `sw_vers`, `open`, `ditto`, `xcrun`, `activateSettings` (private path). All are present on the reference machine.
- Network only during the first build (image + crates).
- The user grants Accessibility once to "Global Media Shortcuts".

## External / Vendor Documentation Evidence

- **SDK headers on the reference machine** (`/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk`; installed SDKs: 26, 26.5, 27, 27.2):
  - `IOKit/hidsystem/ev_keymap.h`: `NX_KEYTYPE_SOUND_UP 0`, `SOUND_DOWN 1`, `PLAY 16`, `NEXT 17`, `PREVIOUS 18`, `FAST 19`, `REWIND 20`.
  - `IOKit/hidsystem/IOLLEvent.h`: `NX_SYSDEFINED 14`, `NX_SUBTYPE_AUX_CONTROL_BUTTONS 8`.
  - `HIToolbox/Events.h`: `kVK_Space 0x31`, `kVK_LeftArrow 0x7B`, `kVK_RightArrow 0x7C`, `kVK_DownArrow 0x7D`, `kVK_UpArrow 0x7E`; `cmdKeyBit 8`, `shiftKeyBit 9`, `optionKeyBit 11`, `controlKeyBit 12`.
  - `HIToolbox/CarbonEventsCore.h`: `eventHotKeyExistsErr -9878` is returned only for a duplicate in the same process or an exclusive collision; several processes may register the same hot key. `kEventHotKeyExclusive = 1<<0`.
  - `CoreGraphics/CGEvent.h`: `CGPreflightPostEventAccess` / `CGRequestPostEventAccess`, macOS 10.15+.
  - `Carbon.framework/Carbon.tbd`: `tbd-version: 4`, targets `x86_64-macos`, `arm64e-macos`.
- **Live system on the reference machine:**
  - `com.apple.symbolichotkeys` has 108 entries. 65 is `{enabled: true, parameters: [65535, 49, 1572864]}` (⌘⌥Space, "Show Finder search window"), the only enabled ⌘⌥ entry on Space or arrows.
  - Arrow entries carry `0x800000` in their flags.
  - `com.apple.keyboard.modifiermapping.0-0-0` swaps HID `0x7000000E0` (Left Ctrl) ↔ `0x7000000E3` (Left GUI/Cmd) and `0xE4` ↔ `0xE7` (right side). `0-0-0` is the built-in keyboard (`hidutil list`: vendor 0, product 0, Built-In 1). `1452-591` and `2652-34050` are other keyboards, not connected on 2026-12-15.
  - `docker info`: `29.9.3 linux/aarch64`.
- **Apple documentation**, to be cited in AGENTS.md during implementation:
  - `launchd.plist(5)` and `launchctl(1)` (`bootstrap` / `bootout gui/<uid>`);
  - `NSEvent otherEventWithType:…` and `keyRepeatDelay` / `keyRepeatInterval`;
  - Privacy & Security → Accessibility (TCC "PostEvent");
  - the Xcode/SDK licence, which limits SDK use to Apple-branded hardware. That's why the SDK is only mounted from the user's own Mac and never baked into or published with an image.
- **Web research (2026-12-14) behind the resolved open questions:**
  - Cross-linking: objc2 *Cross-compiling* guide (`rust-lld` + `SDKROOT`, Command Line Tools are enough): <https://docs.rs/crate/objc2/0.6.3/source/src/topics/cross_compiling.md>; Rust platform support for `apple-darwin`: <https://doc.rust-lang.org/stable/rustc/platform-support/apple-darwin.html>; fallback `cargo-zigbuild` (`SDKROOT` for frameworks): <https://github.com/rust-cross/cargo-zigbuild/>.
  - Hot key repeat: Lanterna PR #227 (no auto-repeat, macOS 26 arm64): <https://github.com/peacock0803sz/Lanterna/pull/227>; NotchDo PR #13 (bot claim, nonexistent option): <https://github.com/lkuczborski/NotchDo/pull/13>.
  - TCC and ad-hoc signing: Apple DTS, forums thread 795739: <https://developer.apple.com/forums/thread/795739>; Apple, *Resetting access to protected resources in macOS* (`tccutil` is per user by default): <https://developer.apple.com/documentation/xcode/resetting-access-to-protected-resources-in-macos>.
  - Live symbolic hotkeys: mixed community reports. Jamf: <https://community.jamf.com/t5/jamf-pro/symbolic-keys/td-p/14581>, <https://community.jamf.com/general-discussions-2/restore-keyboard-shortcuts-and-screenshots-shortcuts-32060>. Private `CGSSetSymbolicHotKeyEnabled` (rejected): <https://github.com/lwouis/alt-tab-macos/issues/2053>.
- Microsoft docs: not applicable.

## Flow

```mermaid
sequenceDiagram
    participant U as User
    participant M as Makefile
    participant S as build.sh + container
    participant B as global-media-shortcuts (CLI)
    participant P as planner
    participant R as MacRegistry
    participant D as defaults / activateSettings
    participant L as launchd
    participant A as agent (same binary)
    participant X as macOS media handling
    U->>M: make install
    M->>M: uname = Darwin
    M->>S: build
    S->>S: docker build --build-context sdk=(host SDK, ro), cross-compile aarch64-apple-darwin
    S-->>M: dist/global-media-shortcuts (Mach-O) -> bundle + ad-hoc codesign on host
    M->>M: copy to ~/Applications if changed, link ~/.local/bin
    M->>B: install
    B->>R: read media/* (LaunchAgent) + symbolichotkeys
    B->>P: plan_install
    P-->>B: conflict symbolichotkeys/65, 5 additions
    B->>U: print override notice + app-shortcut warning
    B->>B: write backup.json
    B->>R: set_keys(65, []) then set_keys(media/*)
    R->>D: defaults write enabled=0
    B->>R: commit()
    R->>D: activateSettings -u
    R->>L: write plist, bootstrap gui/UID
    L->>A: start agent
    A->>U: Accessibility prompt (first time), install opens the pane
    A->>A: RegisterEventHotKey x5, write agent.json
    U->>A: press Cmd+Option+Up (or Ctrl+Alt+Up on a swapped keyboard)
    A->>X: post NX_KEYTYPE_SOUND_UP down/up
    X-->>U: native volume step + HUD
```

## Risk Assessment

| Risk | Evidence | Mitigation |
| --- | --- | --- |
| Synthetic media events ignored without Accessibility | `CGEventPost` needs TCC "PostEvent" since 10.14 | Request at agent start; install opens the pane; `status` shows the reason |
| Accessibility grant lost after an update | Confirmed by Apple DTS: ad-hoc code has no stable designated requirement | Reproducible container build + skip the copy when identical (FR14). On change: notice + per-user `tccutil reset` + one-time re-grant. Later: stable local signing identity |
| ⌘⌥ shadows app shortcuts (VS Code, Chrome) | Known app defaults | Accepted by the owner (2026-12-14); announced at install (FR10) and in README |
| `rust-lld` fails to link against the 27.2 SDK | Documented to work by objc2 with CLT SDKs; not yet run here | First implementation step; fallback `cargo-zigbuild` in the container (spec amendment) or the host cargo path |
| Podman build lacks `--build-context` | Older Buildah | Require a recent engine; otherwise `run --rm -v "$SDK":/sdk:ro` with the same commands |
| SDK licence | Apple SDK licence ties it to Apple hardware | Only bind-mounted from the user's own Mac at build time; never in a layer, image, cache or CI artifact |
| Held modifiers turn ⌘⌥↑ into "⌥+Volume = open Sound settings" | Known ⌥ behaviour of the volume keys | Explicit event flags without ⌘/⌥; manual check; otherwise `CGEventSetFlags(ev, 0)` and try `kCGSessionEventTap` |
| Carbon hot keys don't repeat (expected), or do repeat | Lanterna PR #227: no repeat on macOS 26 | Own repeat timer, ignore OS repeats; manual hold test vs F12 |
| Next/Previous code differs from the built-in keys | F7/F9 emit REWIND/FAST in practice | Check on the device; one table in `keys.rs` |
| `activateSettings -u` doesn't release ⌘⌥Space live, or disappears in a future macOS | Mixed community reports; private path | Device test decides; if needed, always print "log out once to finish" when a system shortcut was overridden; the persisted `enabled = 0` applies at next login anyway |
| Third-party app holds a combo non-exclusively | SDK: multiple processes allowed | Documented limitation |
| "Background Items Added" notification surprises users | macOS 13+ behaviour | Announced in the install output and README |
| Linux build broken by macOS edits (or the reverse) | `cfg`-split code | `make test` runs the pure tests + `cargo check` for the macOS target in the container; Linux tests are unchanged |
