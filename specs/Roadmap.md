# Roadmap: Global Media Shortcuts

## Goal

Anyone can clone the repository, run `make install`, and immediately use five global media shortcuts (Ctrl+Alt+Space/↑/↓/←/→) on Windows, macOS and Linux. No dedicated media keys and no third-party remappers are needed. There is no telemetry and permissions are minimal.

## Current state

- Phase 1 (Linux, KDE Plasma 6) is implemented and verified on SteamOS Desktop Mode: install, idempotent reinstall, and uninstall that restores the original config byte-for-byte.
- The build is reproducible in a pinned Rust container (podman/docker) and produces a static binary.
- Known gaps:
  - no live D-Bus integration test yet;
  - conflict override verified only in unit tests;
  - hand-tested shortcut behaviour (playback, held volume, reboot) is pending your manual run.

## Phases

| Phase | Spec folder | Scope | Priority | Status |
|---|---|---|---|---|
| 1 | [20261214164848-global-media-shortcuts](20261214164848-global-media-shortcuts/) | Linux, KDE Plasma 6 MVP | P0 | Implemented; manual verification pending |
| 2 | — | Other Linux desktops via the XDG GlobalShortcuts portal (GNOME, etc.) | P1 | Planned |
| 3 | — | Windows 10/11 | P1 | Planned |
| 4 | — | macOS (built on a Mac or CI runner) | P2 | Planned |
| 5 | — | CI builds for all OSes, plus prebuilt releases | P2 | Planned |
