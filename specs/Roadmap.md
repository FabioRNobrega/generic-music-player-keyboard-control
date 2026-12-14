# Roadmap: Global Media Shortcuts

## Goal

Anyone can clone the repository, run `make install`, and immediately use five global media shortcuts (Ctrl+Alt+Space/↑/↓/←/→) on Windows, macOS and Linux. No dedicated media keys and no third-party remappers are needed. There is no telemetry and permissions are minimal.

## Current state

- **Phase 1 is done.** The Linux version for KDE Plasma 6 works on SteamOS Desktop Mode, confirmed by manual testing: all five shortcuts, held volume, and active-player control.
- Install, idempotent reinstall, and uninstall (which restores the original KDE config byte-for-byte) are verified on the dev machine.
- The build is reproducible in a pinned Rust container (podman/docker) and produces one static binary (~1.4 MB). Nothing runs in the background after install.
- Published at github.com/FabioRNobrega/generic-music-player-keyboard-control (MIT).

### Follow-ups carried from Phase 1

- Live D-Bus integration test against the real `kglobalaccel` (an `#[ignore]` test).
- Conflict override confirmed on a real desktop (currently unit-tested only).

## Phases

| Phase | Spec folder | Scope | Priority | Status |
|---|---|---|---|---|
| 1 | [20261214164848-global-media-shortcuts](20261214164848-global-media-shortcuts/) | Linux, KDE Plasma 6 MVP | P0 | ✅ Done (2026-12-14) |
| 2 | — | Other Linux desktops via the XDG GlobalShortcuts portal (GNOME, etc.) | P1 | Next |
| 3 | — | Windows 10/11 | P1 | Planned |
| 4 | — | macOS (built on a Mac or CI runner) | P2 | Planned |
| 5 | — | CI builds for all OSes, plus prebuilt releases | P2 | Planned |
