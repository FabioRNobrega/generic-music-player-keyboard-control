# Requirements: Global Media Shortcuts (Linux MVP)

## Table of Contents
- [Problem Statement](#problem-statement)
- [User Stories](#user-stories)
- [Functional Requirements](#functional-requirements)
- [Non-Functional Requirements](#non-functional-requirements)
- [Out of Scope](#out-of-scope)
- [Open Questions](#open-questions)

## Problem Statement

Many keyboards, including the Steam Deck's built-in and most compact keyboards, have no dedicated media keys. On Linux desktops, users can't control playback or system volume without switching to the player window or the panel. The repository is empty today (greenfield). This spec covers the **first slice: a Linux MVP targeting KDE Plasma 6 on Wayland in SteamOS Desktop Mode**, which is also the development and test machine (SteamOS "holo", Plasma 6.7.3). Windows, macOS and other Linux desktops follow in later specs.

Discovery findings on the target machine:
- The session is Wayland. Apps can't read other apps' keystrokes, so the shortcuts must be registered through the desktop's shortcut service (KDE `kglobalaccel`, over D-Bus). This approach was chosen in discovery.
- KDE already has *native* actions for every needed behaviour. They are the same actions that dedicated media keys trigger:
  - `kmix` component: `increase_volume`, `decrease_volume`
  - `mediacontrol` component: `playpausemedia`, `nextmedia`, `previousmedia`
- The system partition is read-only (SteamOS), and `/dev/uinput` and `/dev/input` aren't accessible to the user. Everything must install per user.
- Rust (`cargo`) isn't installed on the machine; `podman` (built into SteamOS) and `docker` are available.

## User Stories

- Given the utility is installed on KDE Desktop Mode, when I press Ctrl+Alt+Space while any app is focused, then the currently playing media player toggles play/pause.
- Given music is playing in a browser tab, when I press Ctrl+Alt+→ or Ctrl+Alt+←, then it skips to the next or previous track.
- Given any focused app, when I hold Ctrl+Alt+↑, then the system volume keeps rising in the same steps, with the same on-screen display, as a native volume key.
- Given a fresh clone, when I run `make install`, then I'm told upfront which existing shortcuts will be overridden, and the five shortcuts work immediately and after a reboot.
- Given the utility is installed, when I run `make uninstall`, then the five bindings are removed and any shortcuts it overrode are restored exactly.

## Functional Requirements

1. FR1 — Ctrl+Alt+Space triggers KDE's native `mediacontrol/playpausemedia` action.
2. FR2 — Ctrl+Alt+↑ triggers KDE's native `kmix/increase_volume` action.
3. FR3 — Ctrl+Alt+↓ triggers KDE's native `kmix/decrease_volume` action.
4. FR4 — Ctrl+Alt+← triggers KDE's native `mediacontrol/previousmedia` action.
5. FR5 — Ctrl+Alt+→ triggers KDE's native `mediacontrol/nextmedia` action.
6. FR6 — The new shortcuts are added **alongside** each action's existing keys (for example the hardware media keys), never replacing them.
7. FR7 — Media actions apply to whichever MPRIS player the desktop considers active (the one currently playing). The utility adds no player-selection logic of its own.
8. FR8 — Volume step size, OSD and auto-repeat while a key is held all match the native media keys, because the native action is reused. The utility adds no step or rate settings of its own.
9. FR9 — Before changing anything, `make install` prints every other global shortcut that currently uses one of the five key combinations (component, action, key), then states that they will be overridden.
10. FR10 — Conflicting shortcuts are always overridden: the combination is removed from the conflicting action and assigned to the media action.
11. FR11 — Before any modification, install saves a backup of every action it touches (media actions and conflicting actions, with their full key lists) to `~/.local/state/global-media-shortcuts/backup.json`.
12. FR12 — `make uninstall` restores every action in the backup to the exact key list it had, removes the installed binary and state, and prints what it restored.
13. FR13 — Install is idempotent. Running it twice doesn't duplicate keys or overwrite the original backup.
14. FR14 — Shortcuts persist across logout and reboot without a background daemon, because KDE stores them in `~/.config/kglobalshortcutsrc`.
15. FR15 — `make install` detects the OS and desktop (`uname`, `XDG_CURRENT_DESKTOP`, `XDG_SESSION_TYPE`). On anything other than Linux with KDE Plasma it exits with a clear "not supported yet" message and makes no changes.
16. FR16 — `make install` compiles the Rust code **inside a container** from a pinned Rust image (fixed version tag plus a committed `Cargo.lock`), using `podman` if present, otherwise `docker`. The container only builds; it exports a static binary (`x86_64-unknown-linux-musl`, no system library dependencies) to the host, and `make install` copies it to `~/.local/bin/global-media-shortcuts`. The tool always runs on the host, never in the container.
17. FR16a — If no container engine is found, `make install` falls back to a host `cargo` if one exists, otherwise announces and installs a user-local rustup toolchain (`~/.cargo`, minimal profile, no root).
18. FR16b — The build container and its image layers are disposable: after export, no container is left running, and `make uninstall` offers to remove the build image.
19. FR17 — The binary exposes `install`, `uninstall` and `status` subcommands. `status` lists the five combinations, the action each one is bound to, and whether it's active.
20. FR18 — The repository root has a `README.md` for end users. It covers:
    - what the tool does and the 5 shortcuts;
    - supported platforms (status matrix: Linux/KDE ✅, others planned);
    - requirements (podman or docker; fallback);
    - `make install` / `make uninstall` / `status`;
    - the override notice;
    - privacy (no daemon, no key reading, no network at runtime, no telemetry);
    - troubleshooting;
    - license.
21. FR19 — The repository root has an `AGENTS.md` for coding agents and contributors. It covers:
    - project purpose;
    - repo map (`src/` modules and their responsibilities);
    - build/test commands (`make install|uninstall|status|test`, container build);
    - conventions: `ShortcutRegistry` backend trait, pure planner, no runtime network, no input-device reading, per-user installs only;
    - the spec workflow (`specs/<timestamp>-<slug>/`).
22. FR20 — `specs/Roadmap.md` exists with:
    - the product goal;
    - current state;
    - a Phases table (phase, spec folder, scope, priority, status).

    It lists this spec as Phase 1 (Linux/KDE MVP, P0), with planned phases for other Linux desktops (GNOME/portal), Windows and macOS, plus prebuilt releases/CI.

## Non-Functional Requirements

- Written in Rust (stable). Small dependency set (a D-Bus crate such as `zbus`, `serde`/`serde_json`), each one justified in Plan.md.
- No resident process on KDE, so zero idle CPU and memory.
- No telemetry and no network activity at runtime. The only network access is the one-time image or crate download during `make install`.
- Reproducible builds: the Rust image version and `Cargo.lock` are pinned, so host OS updates can't change the build.
- No key logging. The utility never reads input devices, and only registers combinations through `kglobalaccel`.
- No root, no `sudo`, no group changes, and no writes outside `$HOME`.
- Testability: kglobalaccel access sits behind a `ShortcutRegistry` trait, so install/uninstall/conflict logic can be unit-tested with an in-memory fake.
- Single-responsibility modules: platform detection, desktop backend, conflict planning, backup store and CLI are separate modules.

## Out of Scope

- Windows, macOS, GNOME, other Wayland or X11 desktops (later specs; the backend trait makes room for them).
- SteamOS Gaming Mode (gamescope).
- GUI, custom key combinations, extra shortcuts, per-app integrations.
- Prebuilt binary distribution (see Open Questions).
- Any player-selection logic beyond what the desktop does.

## Open Questions

- Resolved: the user doesn't need Rust on the host. It lives in a pinned build container (FR16); a host rustup install is only the last-resort fallback.
- ⚠️ TODO: Rootless podman on SteamOS may need `podman system migrate` or subuid setup on first use. Verify during implementation.
- ⚠️ TODO: Windows/macOS can't run their native build in a Linux container (macOS especially). Later specs should reuse the pinned image for Windows cross-compilation and use CI runners for macOS.
- ⚠️ TODO: If a user later changes a touched shortcut by hand in System Settings, uninstall restoring the backup could clobber that change. Proposed: restore only when the current value still matches what install set; otherwise warn and skip.
