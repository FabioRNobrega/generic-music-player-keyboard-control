# AGENTS.md

Guide for coding agents and contributors working on **Global Media Shortcuts**: a Rust utility that gives any keyboard five global media shortcuts (Ctrl+Alt+Space/↑/↓/←/→).

## Current state

- Phase 1, the Linux MVP for KDE Plasma 6, is implemented. See [specs/Roadmap.md](specs/Roadmap.md).
- Primary dev/test machine: SteamOS Desktop Mode, KDE Plasma 6 on Wayland.

## Commands

| Command | What it does |
|---|---|
| `make` / `make help` | List the targets (default goal) |
| `make install` | Platform check → build in a container (`scripts/build.sh`) → copy to `~/.local/bin` → `global-media-shortcuts install` |
| `make uninstall` | Restore shortcuts from the backup, remove the binary and state |
| `make status` | Show whether the 5 bindings are active |
| `make test` | `cargo test --locked` inside the pinned Rust container |
| `make build` | Build `dist/global-media-shortcuts` only |
| `make clean` | Remove `dist/`, `target/` and the build image |

Build environment: `docker.io/library/rust:1.100.1-alpine3.25`, target `x86_64-unknown-linux-musl`, producing a static binary. The engine order is podman → docker → host cargo → user-local rustup. Set `GMS_NO_CONTAINER=1` to skip containers. Keep the Rust version in `scripts/build.sh` and `rust-toolchain.toml` the same.

## Repo map

```
Makefile               thin orchestration; per-user install (PREFIX=~/.local)
Containerfile          build-only multi-stage image; `export` stage holds just the binary
scripts/build.sh       engine selection + build/test
src/main.rs            entry: parse subcommand, platform check, wire KdeRegistry + Store
src/cli.rs             install / uninstall / status flows and user messages
src/platform.rs        OS / desktop / KDE version detection and support check
src/shortcuts.rs       the 5 fixed bindings + Qt key-code encode/decode
src/registry.rs        ShortcutRegistry trait, ActionId, KeySeq; InMemoryRegistry fake (tests)
src/planner.rs         pure logic: plan_install (conflicts, additions), plan_uninstall
src/backup.rs          backup.json store under $XDG_STATE_HOME/global-media-shortcuts/
src/kde.rs             KdeRegistry: zbus calls to org.kde.kglobalaccel (all KDE-specific code)
specs/                 SDD specs: <YYYYMMDDHHMMSS>-<slug>/{Requirements,Plan,Validation}.md
```

## Critical rules

1. **Bind to native desktop actions; don't reimplement media or volume control.** On KDE these are `kmix/increase_volume`, `kmix/decrease_volume`, `mediacontrol/{playpausemedia,previousmedia,nextmedia}`. This is what gives native step size, OSD, auto-repeat and player choice.
2. **Never read input devices** (`/dev/input`, uinput, keyloggers) and **never run a resident daemon** unless a future backend truly needs one, documented in its spec.
3. **No network at runtime, no telemetry.**
4. **Per-user only**: no `sudo`, no writes outside `$HOME`.
5. **Add keys alongside existing ones**, never replace an action's keys. Conflicting owners lose only the conflicting combination.
6. **Back up before modifying**. The backup keeps the *original* `before` forever (write-once per action); `after` tracks the latest install.
7. **Compare key lists order-insensitively** (`planner::same_keys`): KDE reorders sequences when storing them.
8. Desktop-specific code lives only in a backend that implements `ShortcutRegistry` (for example `kde.rs`). The planner and CLI must stay backend-agnostic and testable with `InMemoryRegistry`.
9. Keep dependencies minimal (currently `zbus`, `serde`, `serde_json`). Justify any new crate in the spec.

## kglobalaccel notes (verified on Plasma 6.7.3)

- Service `org.kde.kglobalaccel`, path `/kglobalaccel`, interface `org.kde.KGlobalAccel`.
- Action id: `[componentUnique, actionUnique, "", ""]`.
- `shortcutKeys(as) -> a(ai)` and `setForeignShortcutKeys(as, a(ai))`. Each sequence is 4 ints padded with 0.
- `getGlobalShortcutsByKey(i) -> a(ssssssaiai)`: (action, actionFriendly, component, componentFriendly, context, contextFriendly, keys, defaultKeys).
- Key ints are Qt: `Ctrl=0x04000000`, `Alt=0x08000000`, `Shift=0x02000000`, `Meta=0x10000000`, ORed with the key code.
- Changes are written to `~/.config/kglobalshortcutsrc` a few seconds later.

## Tests

- Unit tests are in-module `#[cfg(test)]`, run with `make test`. Every behaviour change in `planner`, `backup`, `shortcuts` or `platform` needs a test.
- Live D-Bus integration test: not yet written (see the Phase 1 Validation TODO).

## Spec workflow

New work starts as a spec folder `specs/<14-digit timestamp>-<slug>/` with `Requirements.md`, `Plan.md` and `Validation.md`. FR labels tie the three together. Add each new spec to `specs/Roadmap.md`.
