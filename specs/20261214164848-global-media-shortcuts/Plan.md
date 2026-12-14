# Plan: Global Media Shortcuts (Linux MVP)

## Table of Contents
- [Summary](#summary)
- [Technical Approach](#technical-approach)
- [Component Breakdown](#component-breakdown)
- [Dependencies](#dependencies)
- [External / Vendor Documentation Evidence](#external--vendor-documentation-evidence)
- [Flow](#flow)
- [Risk Assessment](#risk-assessment)

## Summary

A small Rust CLI, `global-media-shortcuts`, called by `make install`/`make uninstall`, adds Ctrl+Alt+{Space,↑,↓,←,→} as extra keys on KDE's **native** media and volume actions through the `org.kde.kglobalaccel` D-Bus service. It backs up everything it touches and restores it on uninstall. The repository is greenfield, so this spec sets the initial conventions.

## Technical Approach

**Why bind to native actions rather than run a daemon.** On KDE Wayland, `kglobalaccel` is the supported way to own a global shortcut. Binding extra keys to the existing `kmix` and `mediacontrol` actions gives:
- the exact native volume step, OSD, held-key auto-repeat and active-player choice (FR7, FR8), for free;
- persistence through `~/.config/kglobalshortcutsrc` with no daemon (FR14) and zero idle cost;
- no input-device access (no key logging, no root).

A future GNOME/portal backend may need a small daemon. The backend trait below allows that without changing the CLI.

**Modules and responsibilities (`src/`):**
- `main.rs` / `cli.rs`: parse the `install | uninstall | status [--yes]` subcommands and print messages. No business logic.
- `platform.rs`: `detect() -> Platform { os, desktop, session }` (FR15).
- `shortcuts.rs`: the fixed table of 5 `Binding { key: "Ctrl+Alt+Up", component: "kmix", action: "increase_volume" }` entries, plus a key-code conversion helper (Qt key + modifiers ↔ `i32` used by kglobalaccel).
- `registry.rs`: the `trait ShortcutRegistry { list_actions(), get_keys(action), set_keys(action, keys) }` abstraction that high-level code depends on.
- `kde.rs`: `KdeRegistry` implements the trait with `zbus` (blocking) calls to `org.kde.kglobalaccel` (`/kglobalaccel` `allActionsForComponent`, `shortcutKeys` / `setForeignShortcutKeys`, `/component/<name>` `shortcutNames`). All the provider-specific code lives here.
- `planner.rs`: pure functions. `plan_install(&dyn ShortcutRegistry) -> InstallPlan { conflicts, changes }` and `plan_uninstall(backup, current) -> RestorePlan`. Covers FR6, FR9, FR10, FR13 and the "skip if changed by hand" rule.
- `backup.rs`: reads and writes `~/.local/state/global-media-shortcuts/backup.json` (XDG_STATE_HOME aware), and is write-once on first install (FR11, FR13).
- `fake.rs` (cfg(test)): `InMemoryRegistry` used by the unit tests.

**Installer (`Makefile`)**, which stays thin. Docker or Podman is used **only to compile**; the tool runs on the host:
- `install`: `scripts/build.sh` picks `podman` → `docker` → host `cargo` → rustup fallback (FR16, FR16a). With a container engine it runs `<engine> build -f Containerfile --output type=local,dest=dist .` (or `run --rm -v .:/src` and `cargo build --release --target x86_64-unknown-linux-musl`). This exports `dist/global-media-shortcuts`, a static binary. Then: copy to `~/.local/bin` → `global-media-shortcuts install`, which prints the conflicts and then applies them (FR9, FR10).
- `uninstall`: `global-media-shortcuts uninstall` → remove the binary and the state directory (FR12).
- `test`: `cargo test`. `status`: proxies to the binary.

**Dependencies to add:** `zbus` (pure-Rust D-Bus, no libdbus build dependency, which matters on read-only SteamOS), `serde` + `serde_json` (backup file). XDG paths are resolved by hand in `backup.rs`, so no `dirs` crate is needed. No async runtime beyond what zbus's blocking API pulls in. No CLI-parsing crate; the hand-rolled parser has 3 subcommands.

## Component Breakdown

**Existing files to modify:** none (empty repository).

**New files to create:**
- `Cargo.toml`: crate metadata, the 4 dependencies, release profile (`opt-level="z"`, `lto`, `strip`).
- `Makefile`: `install`, `uninstall`, `status`, `test`, `build` targets with OS/desktop guard.
- `Containerfile`: a multi-stage build from a pinned `rust:<version>-alpine` image (musl target), with a final `scratch` stage holding only the binary, for `--output` export.
- `.dockerignore`: excludes `target/`, `dist/` and `.git`.
- `scripts/build.sh`: chooses the engine and runs the build, with the `cargo`/rustup fallback (FR16a); prints which path it took.
- `rust-toolchain.toml`: pins the same Rust version for the fallback path.
- `src/main.rs`, `src/cli.rs`, `src/platform.rs`, `src/shortcuts.rs`, `src/registry.rs`, `src/kde.rs`, `src/planner.rs`, `src/backup.rs`.
- `README.md`: end-user documentation (FR18).
- `AGENTS.md`: agent/contributor guide (FR19); written alongside the code, then checked with `/init-agent`.
- `specs/Roadmap.md`: phases table (FR20). Proposed phases:

  | Phase | Scope | Priority |
  | --- | --- | --- |
  | 1 | Linux KDE Plasma 6 MVP (this spec) | P0 |
  | 2 | Other Linux desktops through the XDG GlobalShortcuts portal (GNOME, etc.) | P1 |
  | 3 | Windows 10/11 | P1 |
  | 4 | macOS | P2 |
  | 5 | CI builds for all OSes plus prebuilt releases | P2 |

## Dependencies

- KDE Plasma 6 session with the `org.kde.kglobalaccel` service on the user session bus (present on the target machine).
- The `kmix` and `mediacontrol` kglobalaccel components (present: provided by plasma-pa and Plasma's media controller).
- `podman` or `docker` on the host (podman ships with SteamOS); network during the first build only (image and crates.io).

## External / Vendor Documentation Evidence

- The KDE kglobalaccel D-Bus interface was verified empirically on the target machine (Plasma 6.7.3): the components `kmix` (`increase_volume`, `decrease_volume`, …) and `mediacontrol` (`playpausemedia`, `nextmedia`, `previousmedia`, …) are exposed over D-Bus. The method signatures were verified by introspecting the live service during implementation: `shortcutKeys(as)->a(ai)`, `setForeignShortcutKeys(as,a(ai))`, `getGlobalShortcutsByKey(i)->a(ssssssaiai)`. Qt key ints are ORed with modifier masks. KDE reorders stored sequences, so comparisons are order-insensitive. Details are in AGENTS.md.
- Microsoft docs: not applicable to this Linux slice.

## Flow

```mermaid
sequenceDiagram
    participant U as User
    participant M as Makefile
    participant R as build.sh + container
    participant B as global-media-shortcuts
    participant P as planner
    participant K as KdeRegistry (zbus)
    participant G as kglobalaccel (KDE)
    U->>M: make install
    M->>M: detect Linux + KDE
    M->>R: build
    R->>R: podman/docker build (pinned rust image, musl)
    R-->>M: dist/global-media-shortcuts (static)
    M->>B: copy to ~/.local/bin, run install on host
    B->>K: read current shortcuts
    K->>G: D-Bus allActions / shortcutKeys
    B->>P: plan_install
    P-->>B: conflicts + changes
    B->>U: print overridden shortcuts
    B->>B: write backup.json (first time only)
    B->>K: set_keys (remove from conflicts, add to media actions)
    K->>G: setForeignShortcutKeys
    G-->>U: Ctrl+Alt+Up → native volume up + OSD
```

## Risk Assessment

| Risk | Evidence | Mitigation |
| --- | --- | --- |
| The kglobalaccel D-Bus key encoding (Qt `QKeySequence`/`QKeyCombination` ints) changes between Plasma 5 and 6 | Plasma 6 changed key types | Encode keys only in `shortcuts.rs`; unit-test it; verify on 6.7.3; refuse to run on Plasma < 6 |
| KWin or Plasma defaults use some Ctrl+Alt+arrow combinations | Common KDE defaults; none found in the current user config | The FR9 listing plus backup/restore |
| Setting foreign shortcuts doesn't persist after reboot | kglobalaccel writes kglobalshortcutsrc on change | Manual reboot check in Validation |
| Container engine missing or rootless podman not set up | Debian/Ubuntu may lack both engines; podman needs subuid | Fall back to host cargo/rustup (FR16a); clear error with fix hints |
| `dist/` binary owned by a container uid | Rootful docker volume mounts | Prefer the `--output` export; otherwise `--user $(id -u):$(id -g)` |
| Uninstall overwrites later manual edits | — | Restore only if the current value still equals what install set |
