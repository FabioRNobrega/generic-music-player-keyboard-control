# Validation: Global Media Shortcuts (macOS)

## Table of Contents

- [Acceptance Criteria](#acceptance-criteria)
- [Test Cases](#test-cases)
- [Manual Verification](#manual-verification)
- [Definition of Done](#definition-of-done)
- [Rollback Plan](#rollback-plan)

## Acceptance Criteria

| Requirement | Acceptance Criterion |
| --- | --- |
| FR1 | ⌘⌥Space toggles a playing Spotify/Music app and a YouTube tab in Safari or Chrome, while another app (Terminal) is focused. |
| FR2 | ⌘⌥↑ raises the volume and shows the native volume HUD, the same as F12. |
| FR3 | ⌘⌥↓ lowers the volume and shows the native HUD, the same as F11. |
| FR4 | ⌘⌥← goes to the previous track, the same as F7. The posted code matches what F7 emits (checked once during implementation). |
| FR5 | ⌘⌥→ goes to the next track, the same as F9. |
| FR6 | After install, F7–F12 and a media keyboard (if available) still work. |
| FR7 | With Music paused and a YouTube tab playing, ⌘⌥Space pauses the tab (the Now Playing app). |
| FR8 | Holding ⌘⌥↑ for 2 s raises the volume in the same steps and at about the same rate as holding F12, and stops on release. A fixed-volume output shows the "not adjustable" HUD. ⌘⌥↑ never opens Sound settings. |
| FR9 | On the built-in keyboard (Ctrl ↔ Cmd swapped here), the physical Ctrl+Alt+Space/arrows trigger all five actions. On a keyboard without the swap, ⌘⌥ does. The `modifiermapping` defaults are byte-identical before and after install. |
| FR10 | On the reference machine, install prints, before changing anything: system shortcut 65 ("Show Finder search window", Cmd+Option+Space) will be overridden. It also prints the app-shortcut warning naming VS Code and Chrome. |
| FR11 | After install, `defaults read com.apple.symbolichotkeys AppleSymbolicHotKeys` shows 65 with `enabled = 0` and its `value` unchanged. ⌘⌥Space no longer opens the Finder search window, either immediately or, if install printed "log out once to finish", after one logout. Record which case happened in AGENTS.md. |
| FR12 | `~/.local/state/global-media-shortcuts/backup.json` contains `symbolichotkeys/65` (before = [Meta+Alt+Space], after = []) and the five `media/*` actions (before = []). |
| FR13 | After uninstall: 65 is `enabled = 1` with an identical `value`. `launchctl print gui/$UID/io.github.fabiornobrega.global-media-shortcuts` fails (not loaded). The LaunchAgent plist, the bundle, the `~/.local/bin` link and the state directory are all gone. "Global Media Shortcuts" no longer appears in Privacy & Security → Accessibility (`tccutil reset` ran without `sudo`). |
| FR14 | A second `make install` leaves `backup.json`, the LaunchAgent plist and the bundle executable (same inode and mtime) unchanged, and Accessibility stays granted. After a source change, `make install` prints the update notice, resets the Accessibility entry, and asks once more. The shortcuts work again after the grant. |
| FR15 | After logout/login and after a reboot, all five shortcuts work. `pgrep -lf "global-media-shortcuts agent"` shows exactly one process. |
| FR16 | On macOS 13+ the platform check passes. Unit tests reject macOS 12 and an unknown version. On Linux, the Phase 1 behaviour is unchanged (`XDG_CURRENT_DESKTOP=GNOME` is still rejected). |
| FR17 | On this Mac (Docker, no Rust), `make install` builds in the container from the pinned image, and `file dist/global-media-shortcuts` reports a Mach-O 64-bit arm64 executable. `~/.cargo` isn't created, and `docker ps -a` shows no leftover container. `docker history` and `docker image inspect` of the build images contain no SDK files. With `xcrun --show-sdk-path` failing, install stops with the `xcode-select --install` hint. With `GMS_NO_CONTAINER=1`, the host cargo/rustup fallback produces a working bundle. |
| FR17a | `codesign -dv "$HOME/Applications/Global Media Shortcuts.app"` shows `Identifier=io.github.fabiornobrega.global-media-shortcuts` and `Signature=adhoc`. There's no Dock icon. System Settings lists it by name under Accessibility and Login Items. |
| FR17b | On the first install, the terminal prints the onboarding text, the system Accessibility dialog appears, and the Accessibility pane opens. After the switch is turned on, the shortcuts work without reinstalling. The "Background Items Added" notification names the app. |
| FR18 | `global-media-shortcuts status` lists the five bindings as `active`. With Accessibility revoked it shows "Accessibility not granted" and exits non-zero. With the agent booted out it shows "agent not running". |
| FR19 | `agent.json` reports five registered combos and `post_event_access: true`. `lsof -i -a -p <pid>` shows no sockets. `nm -u` on the binary lacks `CGEventTapCreate` and `addGlobalMonitorForEventsMatchingMask`. |
| FR20 | Following only `README.md` on a clean clone on a Mac, a new user installs, grants Accessibility, uses and uninstalls the tool. Every command in it exists and works. |
| FR21 | `AGENTS.md` paths, modules and commands match the repository. The macOS exception to rule 2 and the macOS notes are present. |
| FR22 | `specs/Roadmap.md` links this folder as Phase 4, with a status that matches reality. |

## Test Cases

**Unit tests** (`make test`: in the container, `cargo test --locked` + `cargo check --target aarch64-apple-darwin`; the pure modules run on every host):

- `shortcuts.rs`:
  - `bindings(Kde)` is unchanged from Phase 1;
  - `bindings(Mac)` maps `Meta+Alt+{Space,Up,Down,Left,Right}` to `media/{play,sound_up,sound_down,previous,next}`;
  - keys are unique per backend;
  - `display(…, Mac)` renders `Cmd+Option+Space`.
- `macos/keys.rs`:
  - every Mac binding round-trips Qt ↔ (virtual key, Carbon modifiers) ↔ symbolic flags;
  - ⌘⌥Space ↔ `(0x31, 0x0900, 1572864)`;
  - arrows ignore the `0x800000` function flag;
  - ⌃⌥Space (`786432`) does **not** match ⌘⌥Space;
  - the `media/*` → `NX_KEYTYPE` table matches the header values.
- `macos/symbolic.rs` (fixture: JSON captured from the reference machine, trimmed):
  - 65 enabled → a conflict for ⌘⌥Space, named "Show Finder search window";
  - 65 disabled → no conflict, `get_keys` is `[]`;
  - 64 (⌘Space) and 61 (⌃⌥Space) never match;
  - an unknown key code doesn't panic;
  - the rendered `-dict-add` XML flips only `enabled` and keeps `value` byte-identical.
- `macos/launchd.rs`:
  - the rendered plist contains the label, bundle executable, `agent` and the five bindings, `RunAtLoad`, `KeepAlive.SuccessfulExit=false`, `LimitLoadToSessionType=Aqua`, `ProcessType=Interactive` and `AssociatedBundleIdentifiers`;
  - parsing the JSON form returns the same bindings;
  - an absent plist gives empty bindings.
- `platform.rs`: `parse_version("27.2.1") == (27, 2)`; 13.0 accepted, 12.7 rejected; an unparsable or missing version is rejected; the Linux cases are unchanged.
- `planner.rs` with `InMemoryRegistry` seeded in the Mac shape (`symbolichotkeys/65` = [Meta+Alt+Space], empty `media/*`):
  - 1 conflict + 6 changes;
  - a second plan is empty;
  - uninstall restores 65 and empties `media/*`;
  - rebinding 65 by hand after install yields `Skip`. Re-enabling it by hand already matches `before`, so it is left alone.
- `cli.rs`:
  - install and uninstall each call `commit()` exactly once;
  - uninstall calls it before the state directory is removed;
  - `status` treats a `health()` message as not active;
  - the backend `install_notice()` is printed before any change.

**Integration tests:**

- ⚠️ TODO: `tests/macos_live.rs`, `#[ignore]`, macOS only (needs the host fallback toolchain or a later CI runner). It reads the real `com.apple.symbolichotkeys` through `MacRegistry` and checks that 64 and 65 parse. It toggles a harmless, already-disabled id off→on→off and restores it, then renders a LaunchAgent plist into a temporary directory and lints it with `plutil -lint` (no `bootstrap`).

## Manual Verification

On the reference MacBook Air M4 (macOS 27.2.1), using the built-in keyboard (Ctrl ↔ Cmd swapped) and, if available, a keyboard without the swap:

1. Make safety copies: `defaults export com.apple.symbolichotkeys ~/symbolichotkeys.before.plist`, `defaults -currentHost export -g ~/globaldomain.before.plist` (modifier mappings), and `ls ~/Library/LaunchAgents > ~/launchagents.before.txt`.
2. Run `make install` with Docker running. Check that it uses the container and prints the SDK name (FR17). Read the notice for 65 and the app-shortcut warning (FR10). Follow the Accessibility onboarding (FR17b).
3. Note the "Background Items Added" notification. Check Login Items and Privacy & Security → Accessibility for "Global Media Shortcuts" (FR17a).
4. Play a YouTube tab in Safari. Focus Terminal and press each of the five combinations on the built-in keyboard (physical Ctrl+Alt) and on a keyboard without the swap (⌘⌥) (FR1–FR5, FR9). Hold ⌘⌥↑ and ⌘⌥↓ for 2 s each, then compare with holding F12/F11 (FR8). Confirm Sound settings never opens.
5. Pause YouTube and play Music, then press ⌘⌥Space and check that Music reacts (FR7). Press F8 and check that it still works (FR6).
6. Press ⌘⌥Space in Finder. The Finder search window doesn't open, and media toggles (FR11).
7. In VS Code, press ⌥⌘→. The track skips instead of switching editors, as announced at install (accepted trade-off, FR10).
8. Run `global-media-shortcuts status` (FR18). Revoke Accessibility and run `status` again; it shows the reason. Re-grant it.
9. Run `make install` again and confirm that nothing changed and no re-grant was needed (FR14). Then change a log string in `src/`, run `make install`, and confirm the update notice, the `tccutil` reset (no `sudo`) and the single re-grant (FR14).
10. Reboot and log in. Repeat step 4, then run `pgrep -lf global-media-shortcuts` (FR15).
11. Run `make uninstall`. Compare `defaults export com.apple.symbolichotkeys -` with `~/symbolichotkeys.before.plist` (normalise both with `plutil -convert xml1` if needed) and `ls ~/Library/LaunchAgents` with `~/launchagents.before.txt` (FR13). Check that the modifier mappings are unchanged (FR9).
12. Confirm that the Accessibility row is gone after uninstall (FR13). If `tccutil` needed `sudo`, record that in AGENTS.md and switch to the manual hint.

## Definition of Done

- Requirements, Plan and Validation are up to date, and every ⚠️ TODO open question is resolved or carried into the Roadmap follow-ups.
- `make test` passes on the Mac in the container: pure tests + the macOS-target `cargo check`. The new pure macOS modules and the changed `platform`/`shortcuts`/`cli` behaviour have unit tests.
- The manual verification above passes on the reference Mac.
- Phase 1 still works: Linux `make test` passes and KDE behaviour is unchanged (re-check on the SteamOS machine when available).
- README, AGENTS.md and Roadmap pass FR20–FR22. AGENTS.md records the verified macOS facts: the symbolic hotkey format, the media event format, the F7/F9 codes, repeat behaviour, TCC behaviour, modifier remapping and the cross-link setup.

## Rollback Plan

- `make uninstall` re-enables every overridden system shortcut from `backup.json`, boots out the agent, and removes the plist, the bundle, the link and the state.
- If the binary is broken, do it by hand:
  1. `launchctl bootout gui/$(id -u)/io.github.fabiornobrega.global-media-shortcuts`.
  2. `rm ~/Library/LaunchAgents/io.github.fabiornobrega.global-media-shortcuts.plist`.
  3. `defaults import com.apple.symbolichotkeys ~/symbolichotkeys.before.plist`, then `/System/Library/PrivateFrameworks/SystemAdministration.framework/Resources/activateSettings -u`, or log out and back in.
  4. Delete `~/Applications/Global Media Shortcuts.app`, `~/.local/bin/global-media-shortcuts` and `~/.local/state/global-media-shortcuts/`.
  5. Remove the Accessibility row in System Settings.
- Build images: `make clean` removes `dist/`, `target/` and both build image tags. Nothing is installed system-wide.
