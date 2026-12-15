# Global Media Shortcuts

Control media playback and system volume from any keyboard, even one without media keys, using five global shortcuts:

| Linux (KDE) | macOS | Action |
|---|---|---|
| Ctrl + Alt + Space | ⌘ Cmd + ⌥ Option + Space | Play/Pause |
| Ctrl + Alt + ↑ | ⌘ + ⌥ + ↑ | Volume up (hold to keep changing) |
| Ctrl + Alt + ↓ | ⌘ + ⌥ + ↓ | Volume down (hold to keep changing) |
| Ctrl + Alt + ← | ⌘ + ⌥ + ← | Previous track |
| Ctrl + Alt + → | ⌘ + ⌥ + → | Next track |

> **Mac with Control and Command swapped?** If you swapped them in System Settings → Keyboard → Keyboard Shortcuts → Modifier Keys (common with PC keyboards), press the physical **Ctrl + Alt** keys on that keyboard, the same as on Linux.

The shortcuts work globally with players the desktop can control, including supported music apps and browser tabs. The operating system chooses which player receives the media key.

## Who is this for?

- Your keyboard has **no media keys** (no play/pause, next track or volume keys), like many compact, 60% or laptop keyboards, PC keyboards on a Mac, and the **Steam Deck** in Desktop Mode.
- You want **global keyboard shortcuts** to control Spotify, YouTube, Apple Music, VLC or any other player **without switching windows**.
- You'd rather not use a third-party key remapper or a tool that reads every keystroke.

Common searches this answers: *"media keys on a keyboard without media keys"*, *"global play/pause shortcut on Linux"*, *"change volume with the keyboard on KDE Plasma"*, *"Steam Deck Desktop Mode media keys"*, *"Ctrl+Alt+arrow to skip track"*, *"media keys for a PC keyboard on Mac"*, *"global play/pause shortcut on macOS"*.

## Supported platforms

| Platform | Status |
|---|---|
| Linux – KDE Plasma 6 (SteamOS Desktop Mode, Arch, Debian, Ubuntu…) | ✅ Supported |
| macOS 13 Ventura or later (Apple Silicon) | ✅ Supported |
| Linux – GNOME and other desktops | 🗓 Planned |
| Windows 10/11 | 🗓 Planned |
| SteamOS Gaming Mode | ❌ Not planned |

On Linux, `make install` checks for a KDE session before building. On macOS, the installed program checks the OS version before registering shortcuts.

## Requirements

- `make`.
- **Podman** (included in SteamOS) **or Docker**. These are used only to compile the tool in a pinned, reproducible environment. Nothing runs in a container afterwards.
  - Without either, the installer uses `cargo` if you already have it. If you don't, it installs a Rust toolchain into `~/.cargo`, without root.
- **Linux:** a KDE Plasma 6 desktop session.
- **macOS:** the Xcode Command Line Tools (`xcode-select --install`). The build uses their macOS SDK, read-only.

You **don't** need Rust installed, and you never need `sudo`.

## Install

```sh
git clone https://github.com/FabioRNobrega/generic-music-player-keyboard-control.git
cd generic-music-player-keyboard-control
make install
```

This builds the tool and installs it for your user only. On macOS, grant Accessibility permission as described below before using the shortcuts. The agent is configured to start at login; the reboot check on the reference Mac remains open.

- **Linux:** a single self-contained binary in `~/.local/bin/global-media-shortcuts`, which registers the shortcuts with KDE.
- **macOS:** a small background app, `~/Applications/Global Media Shortcuts.app` (no Dock or menu-bar icon), linked from `~/.local/bin/global-media-shortcuts`, started at login.

> **Heads-up:** the installer reports conflicting system shortcuts before changing them. On KDE it removes only the conflicting combination; on macOS it disables the conflicting system shortcut while preserving its stored key. Uninstall attempts to restore the original setting unless you changed it afterwards. On macOS this conflict is usually **"Show Finder search window"** (⌘⌥Space); whether the change takes effect without logging out remains to be verified.

Your existing media keys (for example F7–F12 on a Mac or Volume Up on a media keyboard) keep working. The new combinations are added alongside them.

### macOS: one-time permission

The first `make install` on a Mac ends with a short **"One more step"** message:

1. macOS shows the notification **"Background Items Added"** for "Global Media Shortcuts". This is the small agent that listens for the five shortcuts.
2. macOS asks whether **"Global Media Shortcuts" may control this computer using accessibility features**. Click **Open System Settings** (the installer also opens it for you).
3. In **Privacy & Security → Accessibility**, turn on **Global Media Shortcuts** and confirm with Touch ID or your password.

The shortcuts work as soon as the switch is on. macOS requires this permission to let an app send the media keys. It does **not** let the tool read what you type.

Reinstalling an identical build keeps the permission. If the app executable changes, the installer attempts to clear the old Accessibility entry and macOS asks for permission again. If clearing it fails, remove the old entry in System Settings.

**App shortcuts on macOS:** some apps use ⌘⌥ + arrows inside their own windows, for example VS Code (switch editor, add cursor) and Chrome (switch tab). While this tool is installed, those combinations control media instead.

## Commands

Run `make` or `make help` to list all targets.

## Check

```sh
make status
```

Each shortcut shows `active`, or `NOT active` with the reason (for example `Accessibility not granted` on macOS).

## Uninstall

```sh
make uninstall      # restores backed-up shortcuts unless changed since installation
make clean          # optional: removes build output and the build images
```

If you changed one of the affected shortcuts by hand in System Settings after installing, uninstall leaves your change alone and tells you so. On macOS, uninstall also stops and removes the agent and attempts to remove the Accessibility entry; if that fails, remove it in System Settings.

## How it works

**Linux (KDE).** KDE already has built-in actions for volume and media control: the ones dedicated media keys trigger. This tool adds the five Ctrl+Alt combinations as extra keys on those actions, through KDE's shortcut service (`kglobalaccel`). **Nothing keeps running in the background**: KDE stores the shortcuts itself.

**macOS.** macOS has no setting that binds a key to the media actions, so a tiny agent (started at login by `launchd`) registers the five ⌘⌥ combinations with the system hot-key service. When you press one, it sends the same media key event as the F7–F12 keys.

On both systems:

- volume changes use native media events and the system's on-screen display; held volume shortcuts repeat (on macOS the agent uses the system repeat settings);
- the system decides which player to control.

A backup of changed shortcuts is kept in `${XDG_STATE_HOME:-~/.local/state}/global-media-shortcuts/backup.json` until you uninstall.

## Privacy

- No telemetry. No network access after installation. The network is used only to download the build image and libraries during the first `make install`.
- No key logging: the tool never reads your keyboard. It only tells the system which five combinations to listen for. On macOS, the agent is only notified of those five combinations and never sees other keystrokes.
- No root, no group changes, nothing written outside your home folder.
- Background process: none on Linux; on macOS one small agent responds to the five shortcuts and checks Accessibility periodically until permission is granted.

## Troubleshooting

| Problem | Fix |
|---|---|
| `Desktop '…' is not supported yet` | Only KDE Plasma 6 and macOS are supported for now. On SteamOS, switch to Desktop Mode. |
| podman fails on first use | Run `podman system migrate`, or build without containers: `GMS_NO_CONTAINER=1 make install`. |
| Shortcut does nothing | Run `make status`. KDE: check System Settings → Shortcuts → *Audio Volume* / *Media Controller*. macOS: check that *Global Media Shortcuts* is on in Privacy & Security → Accessibility. |
| macOS: `the macOS SDK was not found` | Install the Xcode Command Line Tools: `xcode-select --install`. |
| macOS: `Accessibility not granted` | Open System Settings → Privacy & Security → Accessibility and turn on *Global Media Shortcuts*. If it is on but still not working, turn it off and on again. |
| macOS: ⌘⌥Space still opens the Finder search window | Log out and back in once. |
| `global-media-shortcuts: command not found` | You don't need it on your `PATH`; use `make status`. Or add `~/.local/bin` to your `PATH`. |

## Development

See [AGENTS.md](AGENTS.md) for the code layout and conventions, and [specs/Roadmap.md](specs/Roadmap.md) for the plan and outstanding validation. `make test` runs unit tests in the pinned container; on macOS it also type-checks the Apple Silicon target. `make build` builds into `dist/` without installing. Set `GMS_NO_CONTAINER=1` to use the host toolchain instead. The macOS container build mounts the host SDK read-only and does not put it in the image.

## License

MIT.
