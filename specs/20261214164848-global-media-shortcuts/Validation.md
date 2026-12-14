# Validation: Global Media Shortcuts (Linux MVP)

## Table of Contents
- [Acceptance Criteria](#acceptance-criteria)
- [Test Cases](#test-cases)
- [Manual Verification](#manual-verification)
- [Definition of Done](#definition-of-done)
- [Rollback Plan](#rollback-plan)

## Acceptance Criteria

| Requirement | Acceptance Criterion |
| --- | --- |
| FR1 | Ctrl+Alt+Space toggles a playing browser tab and a desktop player (for example Elisa/Spotify) while another app is focused. |
| FR2 | Ctrl+Alt+↑ raises the volume and shows the Plasma volume OSD. |
| FR3 | Ctrl+Alt+↓ lowers the volume and shows the OSD. |
| FR4 | Ctrl+Alt+← goes to the previous track. |
| FR5 | Ctrl+Alt+→ goes to the next track. |
| FR6 | After install, `status` / System Settings → Shortcuts show the original keys still present next to the new ones. |
| FR7 | With two players open and one playing, Space and arrows affect the playing one. |
| FR8 | Holding Ctrl+Alt+↑ repeats at the same step and rate as a native volume key (compare with a USB media keyboard, or with Plasma's own increment). |
| FR9 | When a conflict exists (create one: bind Ctrl+Alt+Space to some KWin action), install prints its component, action and key before applying. |
| FR10 | After install, the conflicting action no longer has that key; the media action does. |
| FR11 | `backup.json` exists and contains the prior key lists of all touched actions. |
| FR12 | After uninstall, `kglobalshortcutsrc` entries for the touched actions match the pre-install state; the binary and state directory are gone. |
| FR13 | A second `make install` leaves the key lists and `backup.json` unchanged. |
| FR14 | All 5 shortcuts work after logout/login and after a reboot, with no `global-media-shortcuts` process running. |
| FR15 | Running with `XDG_CURRENT_DESKTOP=GNOME make install` exits non-zero with "not supported yet" and changes nothing. |
| FR16 | With podman present and no host cargo, install builds in the container, `file dist/global-media-shortcuts` reports a statically linked binary, `~/.cargo` isn't created, and `podman ps -a` shows no leftover container. |
| FR16a | With `PATH` hiding podman and docker, install falls back to cargo/rustup without sudo. |
| FR16b | `make uninstall` offers to remove the build image; nothing keeps running. |
| FR17 | `global-media-shortcuts status` lists the 5 bindings and whether each is active. |
| FR18 | Following only `README.md` on a clean clone, a new user installs, uses and uninstalls the tool; every command in it exists and works. |
| FR19 | `AGENTS.md` paths, modules and commands match the actual repository (every referenced file exists, every command runs). |
| FR20 | `specs/Roadmap.md` lists this spec folder as Phase 1 with P0, and its status is updated to Done when this spec is complete. |

## Test Cases

**Unit tests** (`cargo test`, in-module `#[cfg(test)]` tests using `InMemoryRegistry`):
- `shortcuts.rs`: each of the 5 combinations encodes and decodes round-trip to the kglobalaccel integer form.
- `planner.rs`:
  - clean state → 5 additions, 0 conflicts;
  - an existing native key (Volume Up) is preserved (FR6);
  - a conflict in another component → reported and removed (FR9, FR10);
  - an already-installed state → empty plan (FR13);
  - uninstall restores the backup; skips and warns when the current value was edited by hand.
- `backup.rs`: write-once semantics; JSON round-trip; honours `XDG_STATE_HOME` (temporary directory).
- `platform.rs`: KDE/Wayland detected; GNOME, X11-less and non-Linux values rejected (FR15).

**Integration tests:**
- ⚠️ TODO: `tests/kde_live.rs`, `#[ignore]` by default. Runs against the real session bus on the dev machine: reads the `kmix` and `mediacontrol` actions, sets and restores a key on a throwaway action. Run with `cargo test -- --ignored` in Desktop Mode only.

## Manual Verification

On the SteamOS Desktop Mode dev machine:

1. `cp ~/.config/kglobalshortcutsrc ~/kglobalshortcutsrc.before` (safety copy).
2. Optional conflict setup: System Settings → Shortcuts, bind Ctrl+Alt+Space to any KWin action.
3. `git clone … && cd … && make install`. Read the override notice (FR9) and check that the build ran in podman and exported a static binary (FR16).
4. Play a YouTube tab in a browser, focus a different app (Konsole), and press each of the 5 combinations (FR1–FR5). Hold Ctrl+Alt+↑ and ↓ for 2 seconds (FR8).
5. `global-media-shortcuts status` (FR17); check System Settings → Shortcuts → Audio Volume / Media Controller (FR6, FR10).
6. Run `make install` again and confirm nothing changed (FR13).
7. Reboot, enter Desktop Mode, repeat step 4, and check `pgrep -f global-media-shortcuts` is empty (FR14).
8. `make uninstall`, then `diff <(sort ~/kglobalshortcutsrc.before) <(sort ~/.config/kglobalshortcutsrc)` shows no differences for the touched actions (FR12).

## Definition of Done

- Requirements, Plan and Validation are up to date in this folder.
- `make test` passes; the planner, backup, shortcuts and platform modules have unit tests.
- The manual verification steps above pass on the SteamOS/KDE dev machine.
- The kglobalaccel D-Bus signatures are verified and noted in Plan.md (currently pending).
- `README.md`, `AGENTS.md` and `specs/Roadmap.md` exist and pass FR18–FR20.

## Rollback Plan

- `make uninstall` restores every touched action from `backup.json`.
- If the binary is broken: restore the safety copy `~/kglobalshortcutsrc.before` over `~/.config/kglobalshortcutsrc` and run `kquitapp6 kglobalaccel` (it restarts on demand), or log out and back in.
- Nothing is installed system-wide; deleting `~/.local/bin/global-media-shortcuts` and `~/.local/state/global-media-shortcuts/` removes all traces.
