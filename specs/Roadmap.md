# Roadmap: Global Media Shortcuts

## Goal

Anyone can clone the repository, run `make install`, and immediately use five global media shortcuts on Windows, macOS and Linux: Ctrl+Alt+Space/↑/↓/←/→, or Cmd+Option with the same keys on macOS. No dedicated media keys and no third-party remappers are needed. There is no telemetry and permissions are minimal.

## Current state

- **Phase 1 is done.** The Linux version for KDE Plasma 6 works on SteamOS Desktop Mode, confirmed by manual testing: all five shortcuts, held volume, and active-player control.
- On KDE, install, idempotent reinstall, and uninstall are verified on the dev machine; the original configuration was restored in that test.
- The Linux build uses a pinned Rust container (podman/docker) and produces a static binary (~1.4 MB). Nothing runs in the background after install.
- Published at github.com/FabioRNobrega/generic-music-player-keyboard-control (MIT).
- **Phase 4 is implemented.** The macOS version works on the MacBook Air M4 (macOS 27.2.1), confirmed by the owner on 2026-12-15. It runs a per-user LaunchAgent, registers Cmd+Option shortcuts and posts native media key events. Accessibility permission is required and may need to be granted again after an update.
  - The Apple Silicon binary is cross-compiled in the pinned container against the host SDK, mounted read-only; the reproducible executable is packaged in an ad-hoc signed app.
  - Unit tests pass (40), and the macOS code type-checks in the container. Live integration and parts of manual validation remain open below.

### Follow-ups carried from Phase 1

- Live D-Bus integration test against the real `kglobalaccel` (an `#[ignore]` test).
- Conflict override confirmed on a real desktop (currently unit-tested only).

### Follow-ups carried from Phase 4

- Live macOS integration test (`tests/macos_live.rs`, an `#[ignore]` test).
- Record results for the Validation steps that have no written result yet: uninstall restoring "Show Finder search window", `tccutil reset` without `sudo`, whether the ⌘⌥Space override applies without a logout, and the shortcuts after a reboot.
- Confirm on the device that the previous/next media event codes match F7/F9.
- The agent log reports that another process has also registered ⌘⌥Space. Find out which one.
- A stable signing identity, so updates keep the Accessibility permission.

## Phases

| Phase | Spec folder | Scope | Priority | Status |
|---|---|---|---|---|
| 1 | [20261214164848-global-media-shortcuts](20261214164848-global-media-shortcuts/) | Linux, KDE Plasma 6 MVP | P0 | ✅ Done (2026-12-14) |
| 2 | — | Other Linux desktops via the XDG GlobalShortcuts portal (GNOME, etc.) | P1 | Next |
| 3 | — | Windows 10/11 | P1 | Planned |
| 4 | [20261214202341-macos-global-media-shortcuts](20261214202341-macos-global-media-shortcuts/) | macOS 13+ (Apple Silicon; reference: MacBook Air M4, macOS 27.2.1), Cmd+Option shortcuts, cross-built in the pinned container | P2 | ✅ Implemented (2026-12-15); validation follow-ups open |
| 5 | — | CI builds for all OSes, plus prebuilt releases | P2 | Planned |
