# Requirements: Global Media Shortcuts (macOS)

## Table of Contents

- [Problem Statement](#problem-statement)
- [User Stories](#user-stories)
- [Functional Requirements](#functional-requirements)
- [Non-Functional Requirements](#non-functional-requirements)
- [Out of Scope](#out-of-scope)
- [Open Questions](#open-questions)

## Problem Statement

Phase 1 delivered the five shortcuts on Linux/KDE Plasma 6. On macOS, `make install` currently stops with "Darwin is not supported yet". External and compact keyboards connected to a Mac often lack media keys. Even on a MacBook, F7–F12 only act as media keys while "Use F1, F2, etc. keys as standard function keys" is off. This spec adds **macOS** support (Roadmap Phase 4), built and tested on the dev machine described below.

**On macOS the five shortcuts use Command + Option (⌘⌥):** ⌘⌥Space, ⌘⌥↑, ⌘⌥↓, ⌘⌥←, ⌘⌥→. Command is the Mac's primary modifier, and many people who come from PC keyboards swap Control and Command. That's the case on the reference machine: its **built-in** keyboard (`modifiermapping.0-0-0`, vendor/product 0) swaps Left Ctrl ↔ Left Cmd and Right Ctrl ↔ Right Cmd. macOS applies modifier remapping in the HID layer *before* any app or hot key sees the event. So bindings are defined on the *logical* modifiers, and the result is:

- on a keyboard with Ctrl ↔ Cmd swapped, the user presses the physical **Ctrl + Alt** keys, the same as on Linux/Windows;
- on a keyboard without the swap, the user presses **⌘ + ⌥**;
- the swap is set per keyboard. The reference machine is also a Synergy client; on 2026-12-15, physical Ctrl+Alt on the Synergy keyboard arrived as ⌘⌥ and triggered the shortcuts.

Discovery findings on the reference machine (MacBook Air M4 `Mac16,12`, Apple Silicon `arm64`, macOS 27.2.1 build 26B131):

- **macOS has no settings-only way to bind a key to the media actions.** System Settings → Keyboard Shortcuts (`com.apple.symbolichotkeys`, 108 entries here) has no play/pause, next/previous or volume entries. A small **per-user background agent** must own the five combinations. AGENTS.md rule 2 allows a resident process only when a backend truly needs one and its spec documents it. This spec is that documentation.
- **The "native action" on macOS is the media key event itself.** The built-in F7/F8/F9/F11/F12 keys produce `NSEventTypeSystemDefined` events (subtype 8, `NX_KEYTYPE_*` codes). macOS sends those to the volume HUD, the system volume step and the current *Now Playing* app (Music, Spotify, Safari/Chrome tabs…). When the agent posts the same events, it reuses the native behaviour (rule 1).
- **Registering global hot keys requires no permission.** Carbon's `RegisterEventHotKey` only gets notified for its own combinations. It doesn't read other keystrokes and needs neither Input Monitoring nor Accessibility.
- **Posting synthetic key events requires the Accessibility permission.** Since macOS 10.14, macOS drops `CGEventPost` events from processes that aren't trusted under Privacy & Security → Accessibility. The user grants it once.
- **System shortcut conflict on this machine:** shortcut **65, "Show Finder search window", is ⌘⌥Space and enabled** (`parameters = (65535, 49, 1572864)`). No system shortcut uses ⌘⌥ + arrows.
- **App-level conflicts exist and can't be disabled from system settings.** Common apps use ⌘⌥ + arrows inside their own windows. VS Code uses ⌥⌘←/→ for previous/next editor and ⌥⌘↑/↓ for add cursor above/below; Chrome uses ⌥⌘←/→ to switch tabs. A global hot key takes precedence over them in every app while installed.
- **Build:** the machine has no Rust toolchain. **Docker 29.9.3 works (`linux/aarch64`).** Xcode Command Line Tools provide the macOS SDK (`MacOSX27.2.sdk`, text-based stubs `tbd-version: 4`), plus `codesign`, `launchctl`, `plutil` and `defaults`. So the pinned Rust container can **cross-compile** the macOS binary (`aarch64-apple-darwin`) with `rust-lld`, the linker bundled with Rust, against the host SDK, bind-mounted read-only. The host needs no Rust, exactly as on Linux.

## User Stories

- Given the utility is installed on macOS, when I press ⌘⌥Space while any app is focused, then the Now Playing app (for example Spotify, Music or a YouTube tab) toggles play/pause, like pressing F8.
- Given my keyboard has Ctrl and Cmd swapped in macOS, when I press the physical Ctrl+Alt+Space, then it behaves exactly like ⌘⌥Space.
- Given music is playing, when I press ⌘⌥→ or ⌘⌥←, then it skips to the next or previous track, like F9/F7.
- Given any focused app, when I hold ⌘⌥↑, then the system volume keeps rising in the same steps, with the same volume HUD, as holding F12.
- Given a fresh clone on a Mac with Docker or Podman and no Rust, when I run `make install`, then it builds in the pinned container without `sudo`. Before changing anything it tells me which system shortcut it overrides and which app shortcuts will be shadowed. It asks me once for the Accessibility permission, and the five shortcuts work immediately and after a reboot.
- Given the utility is installed, when I run `make uninstall`, then the agent stops, the five combinations are freed, and every overridden system shortcut is re-enabled exactly as before.

## Functional Requirements

1. FR1 — ⌘⌥Space posts the native **Play/Pause** media key event (`NX_KEYTYPE_PLAY`), key down then key up.
2. FR2 — ⌘⌥↑ posts the native **Volume Up** media key event (`NX_KEYTYPE_SOUND_UP`).
3. FR3 — ⌘⌥↓ posts the native **Volume Down** media key event (`NX_KEYTYPE_SOUND_DOWN`).
4. FR4 — ⌘⌥← posts the native **Previous track** media key event. It uses the same `NX_KEYTYPE_*` code as the built-in F7 key on the reference machine (expected `NX_KEYTYPE_REWIND`, otherwise `NX_KEYTYPE_PREVIOUS`).
5. FR5 — ⌘⌥→ posts the native **Next track** media key event. It uses the same code as the built-in F9 key (expected `NX_KEYTYPE_FAST`, otherwise `NX_KEYTYPE_NEXT`).
6. FR6 — Existing media keys (F7–F12, a media keyboard, AirPods controls) keep working unchanged. The utility only adds the five combinations.
7. FR7 — macOS decides which player receives the media events (the Now Playing app). The utility adds no player-selection logic.
8. FR8 — Volume step, the volume HUD, and the "not adjustable" HUD on fixed-volume outputs all match the built-in keys. Holding ⌘⌥↑/↓ repeats at the user's keyboard key-repeat delay and rate, and stops on release.
9. FR9 — Bindings are defined on logical modifiers (⌘ = Command, ⌥ = Option), after macOS modifier remapping. A Ctrl ↔ Cmd swap in System Settings → Keyboard → Modifier Keys therefore makes the physical Ctrl+Alt+… keys trigger them. The utility never reads or changes modifier remapping.
10. FR10 — Before changing anything, `install` prints a notice listing:
    - every **enabled macOS system shortcut** (`com.apple.symbolichotkeys`) that uses one of the five combinations, with its id, name when known, and key; it then states that each will be overridden. Modifier flags are compared after masking out the function-key flag (`0x800000`) that macOS adds to arrow keys;
    - a fixed warning that **app shortcuts** using the same combinations (examples: VS Code ⌥⌘←/→/↑/↓, Chrome ⌥⌘←/→) won't reach those apps while the tool is installed.
11. FR11 — Conflicting system shortcuts are **always overridden**, the same rule as on KDE. Each one is disabled (`enabled = 0`), and its stored key value is kept unchanged so it can be restored. The change is applied to the running session with `activateSettings -u`. If the device test (Open Questions) shows that this isn't enough, install prints "log out once to finish" whenever it changed a system shortcut. The macOS backend has no reliable way to detect this at runtime. On the reference machine this overrides shortcut 65 ("Show Finder search window", ⌘⌥Space).
12. FR12 — Before any modification, install saves a backup of every action it touches to `~/.local/state/global-media-shortcuts/backup.json`. This is the same file and format as Phase 1: the agent's five bindings and each overridden system shortcut, with `before`/`after` key lists.
13. FR13 — `uninstall` restores every action in the backup that wasn't changed by hand. It re-enables the overridden system shortcuts, stops and unregisters the agent, and removes the LaunchAgent plist, the app bundle, the `~/.local/bin` link and the state directory. It clears the tool's Accessibility entry with `tccutil reset Accessibility io.github.fabiornobrega.global-media-shortcuts` (per user, no `sudo`). It prints what it restored and what it skipped.
14. FR14 — Install is idempotent. A second run doesn't duplicate bindings, overwrite the original backup, or replace an identical binary. This matters because macOS ties the Accessibility grant of ad-hoc signed code to that exact binary. When the binary **did** change (an update), install says so, clears the stale entry with `tccutil reset Accessibility <bundle id>`, replaces the bundle, and the one-time Accessibility onboarding (FR17b) runs again.
15. FR15 — The shortcuts persist across logout and reboot through a per-user **LaunchAgent** (`~/Library/LaunchAgents/io.github.fabiornobrega.global-media-shortcuts.plist`, `RunAtLoad`, restarted if it crashes, Aqua sessions only). No other process is installed.
16. FR16 — Platform detection accepts **macOS 13 (Ventura) or later** in addition to Linux/KDE Plasma 6. Anything else exits with "not supported yet" and makes no changes. The Makefile platform check and `platform.rs` agree.
17. FR17 — On macOS, `make install` compiles **inside the pinned Rust container**, cross-compiling to `aarch64-apple-darwin`. The engine order is the same as on Linux: podman → docker → host `cargo` → user-local rustup. The container gets the host's macOS SDK (`xcrun --show-sdk-path`) read-only, only for the build step. The SDK is never copied into an image layer, never pushed, and never downloaded from elsewhere. The container exports only the Mach-O binary to `dist/`. If Xcode Command Line Tools (the SDK source) are missing, install stops with the `xcode-select --install` hint. The tool always runs on the host, never in the container.
18. FR17a — On the host, the binary is packaged as a minimal background-only app bundle, `~/Applications/Global Media Shortcuts.app`. It has `LSUIElement = true`, bundle id `io.github.fabiornobrega.global-media-shortcuts`, and an ad-hoc signature with that identifier, made with `/usr/bin/codesign`, which ships with macOS. `~/.local/bin/global-media-shortcuts` is a symlink to the bundle's executable.
19. FR17b — Accessibility onboarding is explicit and happens once:
    - `install` prints what will happen and why;
    - the agent's first start shows the system prompt (`CGRequestPostEventAccess`);
    - `install` opens System Settings → Privacy & Security → Accessibility;
    - the shortcuts start working as soon as the user turns the switch on, without reinstalling;
    - install also mentions the macOS "Background Items Added" notification.

    The exact user-facing flow is in Plan.md → *User experience on macOS*.
20. FR18 — On macOS, `status` lists the five combinations and the media action each one triggers. A binding counts as `active` only if all of these hold: it's in the LaunchAgent, the agent is running, the agent registered that hot key, and the agent has Accessibility. Otherwise `status` prints the specific reason (not installed / agent not running / taken by another app / Accessibility not granted).
21. FR19 — A hidden `agent` subcommand runs the event loop. It registers the combinations passed to it, posts the media events, and writes its runtime state (registered combos, Accessibility granted, pid) to `~/.local/state/global-media-shortcuts/agent.json`. It never opens a network connection and never reads other keystrokes.
22. FR20 — `README.md` is updated. The changes:
    - macOS becomes ✅ in the platform matrix;
    - the shortcut table shows ⌘⌥ on Mac, with the Ctrl ↔ Cmd swap note;
    - Mac requirements (Docker or Podman, Xcode CLT for the SDK);
    - the Accessibility step and what it looks like;
    - the "Background Items Added" notification;
    - the overridden system shortcut and shadowed app shortcuts;
    - Mac troubleshooting.

    "Nothing keeps running in the background" and the privacy section are qualified per platform (KDE: no process; macOS: one small agent).
23. FR21 — `AGENTS.md` is updated. The changes:
    - the repo map (`src/macos/…`);
    - the macOS cross-build environment;
    - rule 2's documented macOS exception, plus the rule that the agent never uses event taps, `NSEvent` global monitors or IOHID input;
    - the macOS mapping of the five bindings;
    - verified macOS notes (symbolic hotkey format, media key event format, TCC behaviour, modifier remapping).
24. FR22 — `specs/Roadmap.md` lists this spec as Phase 4, with its status kept up to date.

## Non-Functional Requirements

- Rust, the same pinned image and version as Phase 1. **No new crates.** Carbon, CoreGraphics and AppKit/objc calls are hand-written `extern "C"` FFI in one module, so `unsafe` stays in one place. `zbus` becomes a Linux-only dependency.
- Reproducible build: pinned Rust image + committed `Cargo.lock` + build-only container. The build prints the SDK version it used, because a different SDK may produce a different binary.
- Idle cost of the agent: no polling, about 0% CPU and a few MB RSS while waiting for hot keys.
- No telemetry and no network at runtime. The only network access is the one-time image and crate download during the first `make install`.
- No key logging. Only `RegisterEventHotKey` is used for input. Never `CGEventTap`, `NSEvent addGlobalMonitor…`, IOHID or Input Monitoring. The agent posts only the five `NX_KEYTYPE_*` media events.
- No root, no `sudo`. Every write stays in `$HOME`: `~/Applications`, `~/Library/LaunchAgents`, `~/Library/Preferences/com.apple.symbolichotkeys.plist` (through `defaults`), `~/.local/bin` and `~/.local/state`.
- Testability: the planner and CLI stay backend-agnostic and keep their tests on `InMemoryRegistry`. These macOS parts are pure functions, compiled and unit-tested on every OS, including inside the Linux container:
  - key translation;
  - symbolic-hotkey parsing and conflict matching;
  - LaunchAgent plist rendering and parsing;
  - version checks.

  Only FFI and process-spawning code is `cfg(target_os = "macos")`. The container also cross-compiles it, so it's always type-checked.
- Phase 1 behaviour on Linux/KDE is unchanged (Ctrl+Alt there), and its tests keep passing.

## Out of Scope

- Intel Macs and universal binaries. The design is architecture-neutral, but only `aarch64-apple-darwin` is built and verified. Intel is a CI/Phase 5 concern.
- Developer ID signing, notarisation and prebuilt downloads (Phase 5).
- A stable signing identity (a local self-signed certificate or Apple Development) that would keep the Accessibility grant across updates (later; see Open Questions).
- Configurable key combinations, a Control-based variant, extra actions, a menu-bar UI.
- Disabling or rewriting app-level shortcuts (VS Code, Chrome…). They're only announced (FR10).
- Detecting third-party global hot key apps (Raycast, Alfred, BetterTouchTool…). These are reported only when the agent's exclusive registration fails (FR18).
- Suppressing native media-key side effects, such as Play launching Music.app when nothing is playing. That keeps parity with F8.
- macOS 12 and earlier.

## Open Questions

- Resolved (owner, 2026-12-14): a background agent with a one-time Accessibility grant is accepted for macOS. The onboarding flow in Plan.md → *User experience on macOS* is approved.
- Resolved (owner, 2026-12-14): on macOS the combinations are **⌘⌥**, not ⌃⌥. The owner's built-in keyboard swaps Ctrl ↔ Cmd, so the owner presses the physical **Ctrl+Alt** there, the same as on Linux (FR9). Corrected 2026-12-15: earlier drafts wrongly called this an external keyboard.
- Resolved (owner, 2026-12-14): system shortcuts that conflict are always overridden and listed during installation, the same rule as on KDE (FR10, FR11). On the reference machine that's 65, "Show Finder search window".
- Resolved (owner, 2026-12-14): the macOS build runs in the pinned container through cross-compilation against the host SDK, mounted read-only (FR17). Host cargo/rustup stays only as the fallback when no engine works.
- Resolved (SDK `CarbonEventsCore.h`): registering the same hot key in several processes is **not** an error. `eventHotKeyExistsErr` (-9878) is returned only when another process holds it with `kEventHotKeyExclusive`. The agent registers with `kEventHotKeyExclusive`, so exclusive holders are detected. Non-exclusive third-party holders can't be detected (both react), which is a documented limitation.
- Resolved (owner, 2026-12-14): **app-level shadowing is accepted** as the cost of ⌘⌥. VS Code (⌥⌘←/→ switch editor, ⌥⌘↑/↓ add cursor) and Chrome (⌥⌘←/→ switch tab) lose those combinations while the tool is installed. Install announces it (FR10), and the README documents it (FR20).
- Resolved by design (research 2026-12-14): **hold-to-repeat.**
  - The best evidence (Lanterna PR #227, tested on macOS 26 arm64) says `RegisterEventHotKey` delivers `kEventHotKeyPressed` once per physical press and never auto-repeats.
  - The opposite claim came only from an automated review bot (NotchDo PR #13). It cited a `kEventHotKeyNoRepeat` option that doesn't exist: the macOS 27.2 SDK defines only `kEventHotKeyNoOptions` and `kEventHotKeyExclusive`.
  - The agent's own repeat timer, between Pressed and Released, works in both cases because it ignores OS repeats. The manual hold test against F12 (Validation) stays.
- Resolved (research 2026-12-14): **Accessibility after rebuilds.**
  - Apple DTS (forums thread 795739) explains that macOS tracks code identity by its designated requirement. Ad-hoc signed code has none that is stable, so any changed binary counts as new and needs a fresh grant, even with the same bundle id.
  - Apple's "Resetting access to protected resources" says `tccutil reset <service> <bundle id>` acts on the current user by default, without `sudo`. It only accepts a bundle id, which the app bundle provides.
  - Decision: keep ad-hoc signing. Re-grant only on binary changes (FR14), and clear the stale entry with `tccutil`.
  - A stable local signing identity, so grants survive updates, is left for later.
  - ⚠️ Still to confirm on the device: `tccutil reset Accessibility <bundle id>` succeeds without `sudo` on macOS 27.2.
  - **Found on the device (2026-12-14, first install):**
    - The prompt appeared, and the grant was recorded (TCC log: `Modify kTCCServiceAccessibility`).
    - The running agent still reported "not granted": `CGPreflightPostEventAccess()` caches its answer for the life of the process.
    - A restart picked up the grant at once, and all five shortcuts showed `active`.
    - Fix: while not granted, the agent polls the live `AXIsProcessTrusted()` every 2 s and exits (code 75) on a grant, so launchd restarts it (FR17b: "works as soon as the switch is on").
    - The Login Items entry is labelled with the executable name ("global-media-shortcuts"), not the bundle name, despite `AssociatedBundleIdentifiers` (cosmetic; likely because the signature is ad-hoc).
- ⚠️ TODO: **Applying symbolic-hotkey changes live** (needs a test on this Mac).
  - Research found only community reports, and they disagree. A dotfiles post and a Sequoia user say `defaults write` + `/System/Library/PrivateFrameworks/SystemAdministration.framework/Resources/activateSettings -u` applies shortcut changes without logging out. Two Jamf admin threads report changes that only applied after logout, or not at all.
  - The private `CGSSetSymbolicHotKeyEnabled` (used by AltTab) acts immediately, but it isn't saved and has reported regressions, so it's rejected.
  - Plan: keep `defaults write` + `activateSettings -u`. The first install on this Mac verifies that ⌘⌥Space stops opening the Finder search window and that disabled shortcut 65 frees ⌘⌥Space for `RegisterEventHotKey`. If not, install prints "log out once to finish" (FR11). Only shortcut 65 is affected.
- Resolved (research 2026-12-14): **cross-linking.**
  - The objc2 project's cross-compiling guide uses `CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER=rust-lld` (the lld that ships with Rust) with `SDKROOT` pointing at a `MacOSX.sdk`. It notes that Command Line Tools are enough for macOS-only targets.
  - The container therefore needs no extra packages (no clang, no Alpine lld).
  - Linker signing of the arm64 output doesn't matter, because the host re-signs the bundle with `codesign --force` (FR17a).
  - The reported `ld64.lld` breakage concerns Swift 6.1 snapshots, not Rust's `rust-lld`.
  - Fallback, if the first build fails: `cargo-zigbuild`, pinned in the Containerfile. Its docs confirm framework linking with `SDKROOT`. Using it requires a spec amendment for the extra tool.
  - **Verified 2026-12-14 on the reference Mac:**
    - `make build` (Docker, `rust-lld`, `MacOSX27.2.sdk`) produced a 439 KB `Mach-O 64-bit executable arm64` linked to Carbon, CoreGraphics, CoreFoundation, AppKit, libobjc and libSystem, with `minos 13.0`.
    - `codesign --verify --strict` passes: `Identifier=io.github.fabiornobrega.global-media-shortcuts`, `Signature=adhoc`.
    - A rebuild produced a byte-identical bundle executable.
    - `nm -u` lists no `CGEventTapCreate`, `addGlobalMonitor…` or IOHID symbols.
