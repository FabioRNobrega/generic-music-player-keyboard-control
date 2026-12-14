# Global Media Shortcuts

Control media playback and system volume from any keyboard, even one without media keys, using five global shortcuts:

| Shortcut | Action |
|---|---|
| Ctrl + Alt + Space | Play/Pause |
| Ctrl + Alt + ↑ | Volume up (hold to keep changing) |
| Ctrl + Alt + ↓ | Volume down (hold to keep changing) |
| Ctrl + Alt + ← | Previous track |
| Ctrl + Alt + → | Next track |

The shortcuts work in any app and with any player the desktop can control. That includes Spotify, VLC, Elisa and browser tabs such as YouTube. They act on the player that is currently playing.

## Who is this for?

- Your keyboard has **no media keys** (no play/pause, next track or volume keys), like many compact, 60% or laptop keyboards and the **Steam Deck** in Desktop Mode.
- You want **global keyboard shortcuts** to control Spotify, YouTube, VLC or any MPRIS player **without switching windows**.
- You'd rather not use a third-party key remapper, a background daemon or a tool that reads every keystroke.

Common searches this answers: *"media keys on a keyboard without media keys"*, *"global play/pause shortcut on Linux"*, *"change volume with the keyboard on KDE Plasma"*, *"Steam Deck Desktop Mode media keys"*, *"Ctrl+Alt+arrow to skip track"*.

## Supported platforms

| Platform | Status |
|---|---|
| Linux – KDE Plasma 6 (SteamOS Desktop Mode, Arch, Debian, Ubuntu…) | ✅ Supported |
| Linux – GNOME and other desktops | 🗓 Planned |
| Windows 10/11 | 🗓 Planned |
| macOS | 🗓 Planned |
| SteamOS Gaming Mode | ❌ Not planned |

On an unsupported system, `make install` stops with a message and changes nothing.

## Requirements

- KDE Plasma 6 desktop session.
- `make`.
- **Podman** (included in SteamOS) **or Docker**. These are used only to compile the tool in a pinned, reproducible environment. Nothing runs in a container afterwards.
  - Without either, the installer uses `cargo` if you already have it. If you don't, it installs a Rust toolchain into `~/.cargo`, without root.

You **don't** need Rust installed, and you never need `sudo`.

## Install

```sh
git clone <this repository>
cd generic-music-player-keyboard-control
make install
```

This builds a single self-contained binary and installs it to `~/.local/bin/global-media-shortcuts`. It then registers the shortcuts with KDE. They work immediately and survive reboots.

> **Heads-up:** if another shortcut already uses one of these five key combinations, it is **always overridden**. The installer prints each overridden shortcut before changing it. Uninstalling gives them back.

Your existing media keys (for example Volume Up on a media keyboard) keep working. The new combinations are added alongside them.

## Commands

Run `make` or `make help` to list all targets.

## Check

```sh
make status
```

## Uninstall

```sh
make uninstall      # restores every shortcut exactly as it was before installing
make clean          # optional: removes build output and the build image
```

If you changed one of the affected shortcuts by hand in System Settings after installing, uninstall leaves your change alone and tells you so.

## How it works

KDE already has built-in actions for volume and media control: the ones dedicated media keys trigger. This tool adds the five Ctrl+Alt combinations as extra keys on those actions, through KDE's shortcut service (`kglobalaccel`). As a result:

- volume steps, the on-screen display and hold-to-repeat behave exactly like real media keys;
- the desktop decides which player to control;
- **nothing keeps running in the background**: KDE stores the shortcuts itself.

A backup of everything changed is kept in `~/.local/state/global-media-shortcuts/backup.json` until you uninstall.

## Privacy

- No telemetry. No network access after installation. The network is used only to download the build image and libraries during the first `make install`.
- No key logging: the tool never reads your keyboard. It only tells KDE which combinations to listen for.
- No root, no group changes, nothing written outside your home folder.

## Troubleshooting

| Problem | Fix |
|---|---|
| `Desktop '…' is not supported yet` | Only KDE Plasma 6 is supported for now. On SteamOS, switch to Desktop Mode. |
| podman fails on first use | Run `podman system migrate`, or build without containers: `GMS_NO_CONTAINER=1 make install`. |
| Shortcut does nothing | Run `make status`. Check System Settings → Shortcuts → *Audio Volume* / *Media Controller*. |
| `global-media-shortcuts: command not found` | You don't need it on your `PATH`; use `make status`. Or add `~/.local/bin` to your `PATH`. |

## Development

See [AGENTS.md](AGENTS.md) for the code layout and conventions, and [specs/Roadmap.md](specs/Roadmap.md) for the plan. Run the tests with `make test`; they run in the same pinned container.

## License

MIT.
