# AGENTS.md

Guide for coding agents and contributors working on **Global Media Shortcuts**: a Rust utility that gives any keyboard five global media shortcuts. They are Ctrl+Alt+Space/↑/↓/←/→ on Linux/KDE and Cmd+Option+Space/↑/↓/←/→ (⌘⌥) on macOS.

## Current state

- Phase 1, the Linux MVP for KDE Plasma 6, is implemented. See [specs/Roadmap.md](specs/Roadmap.md).
- Phase 4, macOS 13+ (Apple Silicon), is implemented and works on the reference Mac. Open follow-ups are in the Roadmap. Its spec is [specs/20261214202341-macos-global-media-shortcuts/](specs/20261214202341-macos-global-media-shortcuts/).
- Dev/test machines:
  - **Linux:** SteamOS Desktop Mode, KDE Plasma 6 on Wayland.
  - **macOS:** MacBook Air M4, macOS 27.2.1, with Docker.

## Commands

| Command | What it does |
|---|---|
| `make` / `make help` | List the targets (default goal) |
| `make install` | Platform check → build in a container (`scripts/build.sh`) → install for the user → `global-media-shortcuts install` |
| `make uninstall` | Restore shortcuts from the backup; remove the binary (and on macOS the app bundle and agent) and the state |
| `make status` | Show whether the 5 bindings are active, and why not |
| `make test` | `cargo test --locked` inside the pinned Rust container. On macOS it also runs `cargo check --target aarch64-apple-darwin` |
| `make build` | Build into `dist/` only |
| `make clean` | Remove `dist/`, `target/` and the build images |

Build environment: `docker.io/library/rust:1.100.1-alpine3.25`. The engine order is podman → docker → host cargo → user-local rustup. Set `GMS_NO_CONTAINER=1` to skip containers. Keep the Rust version in `scripts/build.sh` and `rust-toolchain.toml` the same.

- **Linux:** `Containerfile`, target `x86_64-unknown-linux-musl`, producing a static binary.
- **macOS:** `Containerfile.macos` cross-compiles `aarch64-apple-darwin` on Linux with `rust-lld`, which ships with Rust (no clang or ld64 needed).
  - The host SDK (`xcrun --show-sdk-path`, from the Xcode Command Line Tools) is passed as the build context `sdk` and bind-mounted read-only at `/sdk` (`SDKROOT`) only during the build. Apple's licence ties the SDK to Apple hardware, so **never** copy it into an image, a cache or CI artifacts.
  - The host then wraps the binary in `dist/Global Media Shortcuts.app` (`packaging/macos/Info.plist`) and signs it ad hoc with `codesign --identifier io.github.fabiornobrega.global-media-shortcuts`.
  - The build is reproducible: rebuilding produces a byte-identical bundle executable, and `make install` relies on that (see the TCC notes).

## Repo map

```
Makefile               thin orchestration; per-user install (PREFIX=~/.local; macOS bundle in ~/Applications)
Containerfile          Linux build-only image; `export` stage holds just the binary
Containerfile.macos    macOS cross-build: `toolchain-macos` (also used by make test), `build-macos`, `export-macos`
packaging/macos/       Info.plist template of the background-only app bundle
scripts/build.sh       engine selection + build/test; macOS bundle + ad-hoc codesign
src/main.rs            entry: parse subcommand (+ hidden `agent` on macOS), platform check, pick the backend
src/cli.rs             install / uninstall / status flows and user messages (backend-agnostic)
src/platform.rs        OS / desktop / KDE / macOS version detection and support check
src/shortcuts.rs       Backend enum, the 5 bindings per backend, canonical Qt key-code encode/decode/display
src/registry.rs        ShortcutRegistry trait (+ commit/health/install_notice/describe hooks), ActionId, KeySeq; InMemoryRegistry fake
src/planner.rs         pure logic: plan_install (conflicts, additions), plan_uninstall
src/backup.rs          backup.json store under $XDG_STATE_HOME/global-media-shortcuts/
src/kde.rs             KdeRegistry (Linux only): zbus calls to org.kde.kglobalaccel
src/macos/mod.rs       MacRegistry (macOS only): LaunchAgent + symbolic hotkeys + agent health
src/macos/keys.rs      pure: Qt <-> virtual key / Carbon modifiers / symbolichotkeys flags; NX_KEYTYPE table
src/macos/symbolic.rs  pure: parse/match/render com.apple.symbolichotkeys entries
src/macos/launchd.rs   pure: LaunchAgent plist render/parse, agent.json (AgentState)
src/macos/ffi.rs       macOS only: all unsafe FFI (Carbon, CoreGraphics, CoreFoundation, objc/AppKit)
src/macos/agent.rs     macOS only: the background agent (hot keys -> media key events, repeat timer)
specs/                 SDD specs: <YYYYMMDDHHMMSS>-<slug>/{Requirements,Plan,Validation}.md
```

## Critical rules

1. **Bind to native desktop actions; don't reimplement media or volume control.**
   - On KDE these are `kmix/increase_volume`, `kmix/decrease_volume`, `mediacontrol/{playpausemedia,previousmedia,nextmedia}`.
   - On macOS, the agent posts the native media key events (`NX_KEYTYPE_*`), the same as F7–F12.

   This is what gives native step size, OSD, auto-repeat and player choice.
2. **Never read input devices** (`/dev/input`, uinput, keyloggers) and **never run a resident daemon** unless a backend truly needs one, documented in its spec.
   - **macOS is the documented exception:** macOS has no settings-only binding, so one per-user LaunchAgent runs the agent.
   - The agent may use only Carbon `RegisterEventHotKey` for input. **Never** `CGEventTap`, `NSEvent addGlobalMonitor…`, IOHID or anything that needs Input Monitoring.
   - It posts only the five media key events, does no polling while idle, and only re-checks the Accessibility permission until it is granted.
3. **No network at runtime, no telemetry.**
4. **Per-user only**: no `sudo`, no writes outside `$HOME`.
5. **Add keys alongside existing ones**, never replace an action's keys. Conflicting owners lose only the conflicting combination. On macOS, a conflicting system shortcut is *disabled*: a symbolic hotkey has exactly one key, and its stored value is kept.
6. **Back up before modifying**. The backup keeps the *original* `before` forever (write-once per action); `after` tracks the latest install.
7. **Compare key lists order-insensitively** (`planner::same_keys`): KDE reorders sequences when storing them.
8. Desktop-specific code lives only in a backend that implements `ShortcutRegistry` (`kde.rs`, `macos/`). The planner and CLI must stay backend-agnostic and testable with `InMemoryRegistry`. Backend-specific behaviour goes through the trait's defaulted hooks (`commit`, `health`, `install_notice`, `describe`).
9. Keep dependencies minimal (currently `serde`, `serde_json`, plus `zbus` on Linux only). macOS uses hand-written FFI in `src/macos/ffi.rs`, the only place with `unsafe`. Justify any new crate in the spec.
10. Keep pure logic out of `cfg(target_os = …)` so the Linux container tests it. Only FFI and process-spawning code is OS-gated.

## kglobalaccel notes (verified on Plasma 6.7.3)

- Service `org.kde.kglobalaccel`, path `/kglobalaccel`, interface `org.kde.KGlobalAccel`.
- Action id: `[componentUnique, actionUnique, "", ""]`.
- `shortcutKeys(as) -> a(ai)` and `setForeignShortcutKeys(as, a(ai))`. Each sequence is 4 ints padded with 0.
- `getGlobalShortcutsByKey(i) -> a(ssssssaiai)`: (action, actionFriendly, component, componentFriendly, context, contextFriendly, keys, defaultKeys).
- Key ints are Qt: `Ctrl=0x04000000`, `Alt=0x08000000`, `Shift=0x02000000`, `Meta=0x10000000`, ORed with the key code.
- Changes are written to `~/.config/kglobalshortcutsrc` a few seconds later.

## macOS notes (macOS 27.2.1, SDK 27.2)

- **Key codes:** canonical key ints stay Qt-encoded (also in `backup.json`). On macOS, Meta = Command, Alt = Option, Ctrl = Control. Bindings use *logical* modifiers. macOS applies "Modifier Keys" remapping before hot keys, so with Ctrl↔Cmd swapped, physical Ctrl+Alt triggers ⌘⌥.
- **Actions:**
  - `media/{play,sound_up,sound_down,previous,next}` are the agent's bindings. Their single source of truth is `ProgramArguments` in `~/Library/LaunchAgents/io.github.fabiornobrega.global-media-shortcuts.plist` (`agent media/play=Meta+Alt+Space …`).
  - `symbolichotkeys/<id>` are system shortcuts (`com.apple.symbolichotkeys` → `AppleSymbolicHotKeys`).
- **Symbolic hotkeys:**
  - Entry format: `{enabled, value: {type: standard, parameters: [ascii|65535, virtualKey, modifierFlags]}}`. Flags: Shift `0x20000`, Control `0x40000`, Option `0x80000`, Command `0x100000`. Arrows add `0x800000`, which is masked out when matching.
  - On the reference Mac, **65 "Show Finder search window" = ⌘⌥Space** (`1572864`) is enabled by default, which is the expected conflict.
  - Read them with `defaults export com.apple.symbolichotkeys -` piped to `plutil -convert json`. Write one with `defaults write … -dict-add <id> '<dict>…</dict>'`, then apply it with `/System/Library/PrivateFrameworks/SystemAdministration.framework/Resources/activateSettings -u`. ⚠️ Whether that applies without a logout is still to be verified on the device.
- **Media events** (SDK `IOKit/hidsystem`): `NSEventTypeSystemDefined` (14), subtype 8, `data1 = (NX_KEYTYPE << 16) | (0xA down / 0xB up) << 8`, posted with `CGEventPost(kCGHIDEventTap)`. Codes: `SOUND_UP 0`, `SOUND_DOWN 1`, `PLAY 16`, `FAST 19` (next), `REWIND 20` (previous). Apple keyboards send FAST/REWIND on F9/F7; ⚠️ still to be confirmed on the device.
- **Hot keys** (SDK `CarbonEvents*.h`):
  - Several processes may register the same hot key. `eventHotKeyExistsErr` (-9878) is returned only for exclusive registrations. The agent tries `kEventHotKeyExclusive` first, then shares.
  - Carbon hot keys don't auto-repeat (Lanterna PR #227, macOS 26), and there is no `kEventHotKeyNoRepeat` option. The agent repeats volume keys itself, using `NSEvent.keyRepeatDelay` / `keyRepeatInterval`, until release, capped at 64 steps in case a release is lost.
- **TCC (Accessibility):**
  - `CGEventPost` needs Accessibility. The agent calls `CGRequestPostEventAccess()` at start, which shows the system prompt, and reports the result in `~/.local/state/global-media-shortcuts/agent.json`.
  - **Verified 2026-12-14:** `CGPreflightPostEventAccess()` caches "denied" for the life of the process, so a grant made while the agent runs is not seen. While not granted, the agent polls the live `AXIsProcessTrusted()` every 2 s. On a grant it exits with code 75, and launchd (`KeepAlive.SuccessfulExit=false`) restarts it at once with the permission in effect.
  - Login Items lists the agent as "global-media-shortcuts" (executable name) under *Allow in the Background*. That switch is separate from Privacy & Security → Accessibility.
  - Ad-hoc code has no stable designated requirement (Apple DTS), so a *changed* binary needs a new grant. `make install` keeps an identical bundle and runs `tccutil reset Accessibility <bundle id>` (per user, no `sudo`) when the binary changed.
- **launchd:**
  - Restart the agent with `launchctl bootout gui/$UID/<label>`, then `launchctl bootstrap gui/$UID <plist>` (retried while the old instance exits).
  - macOS shows "Background Items Added" the first time.
  - The agent logs to `~/Library/Logs/global-media-shortcuts.log`.

## Tests

- Unit tests are in-module `#[cfg(test)]`, run with `make test`. Every behaviour change in `planner`, `backup`, `shortcuts`, `platform` or the pure `macos/{keys,symbolic,launchd}` modules needs a test.
- `make test` on a Mac runs the same tests on Linux in the container, then type-checks the macOS-only code (`cargo check --target aarch64-apple-darwin`).
- Live integration tests (KDE D-Bus, macOS `MacRegistry`) are not yet written; see each spec's Validation TODO.

## Spec workflow

New work starts as a spec folder `specs/<14-digit timestamp>-<slug>/` with `Requirements.md`, `Plan.md` and `Validation.md`. FR labels tie the three together. Add each new spec to `specs/Roadmap.md`.
