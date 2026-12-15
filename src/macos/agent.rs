//! The background agent (`global-media-shortcuts agent <bindings…>`), started
//! by launchd at login. It registers the hot keys with Carbon (which needs no
//! permission and sees only those combinations) and, on press, posts the
//! native media key event. It never reads other input and never uses the network.

use super::ffi::{self, EventHandlerCallRef, EventHotKeyID, EventRef, OSStatus, TimerRef};
use super::keys;
use super::launchd::{AgentBinding, AgentState, HotKeyState};
use crate::backup::state_dir;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::process::ExitCode;

/// Hot-key signature: "GMSk".
const SIGNATURE: u32 = u32::from_be_bytes(*b"GMSk");
/// Safety cap for held volume keys in case a key-release event is lost
/// (e.g. while Secure Keyboard Entry is on): full range is 16 steps.
const MAX_REPEATS: u32 = 64;
/// While Accessibility is not granted yet, re-check this often (seconds).
const ACCESS_RECHECK: f64 = 2.0;
/// Exit code used to ask launchd (KeepAlive SuccessfulExit=false) for a restart.
const EXIT_RESTART: i32 = 75;

struct Hot {
    nx: i32,
}

struct Held {
    timer: TimerRef,
    nx: i32,
    repeats: u32,
}

struct Agent {
    hot: Vec<Hot>,
    held: BTreeMap<u32, Held>,
    state: AgentState,
    #[allow(dead_code)] // kept alive for the life of the agent
    access_timer: TimerRef,
}

thread_local! {
    static AGENT: RefCell<Option<Agent>> = const { RefCell::new(None) };
}

fn tap(nx: i32) {
    ffi::post_media_key(nx, true);
    ffi::post_media_key(nx, false);
}

fn write_state(state: &AgentState) {
    let dir = state_dir();
    let tmp = dir.join("agent.json.tmp");
    let ok = std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::write(&tmp, serde_json::to_string_pretty(state).unwrap_or_default()))
        .and_then(|_| std::fs::rename(&tmp, dir.join("agent.json")));
    if let Err(e) = ok {
        eprintln!("global-media-shortcuts agent: cannot write state: {e}");
    }
}

impl Agent {
    /// Runs every few seconds until Accessibility is granted. macOS caches the
    /// "denied" answer of CGPreflightPostEventAccess (and of event posting) for
    /// the life of the process, so on a new grant the agent exits and launchd
    /// restarts it at once with the permission in effect.
    fn refresh_access(&mut self) {
        if !self.state.post_event_access && ffi::accessibility_trusted() {
            eprintln!("global-media-shortcuts agent: Accessibility granted; restarting to apply it");
            std::process::exit(EXIT_RESTART);
        }
    }

    fn pressed(&mut self, id: u32) {
        let Some(nx) = self.hot.get(id as usize).map(|h| h.nx) else { return };
        if self.held.contains_key(&id) {
            return; // OS-delivered repeat (if any): our own timer drives repeats
        }
        tap(nx);
        let timer = if keys::repeats(nx) {
            let (delay, interval) = ffi::key_repeat();
            ffi::add_timer(delay, interval, on_repeat)
        } else {
            std::ptr::null_mut()
        };
        self.held.insert(id, Held { timer, nx, repeats: 0 });
    }

    fn released(&mut self, id: u32) {
        if let Some(h) = self.held.remove(&id) {
            ffi::remove_timer(h.timer);
        }
    }

    fn repeat(&mut self, timer: TimerRef) {
        let Some((&id, h)) = self.held.iter_mut().find(|(_, h)| h.timer == timer) else { return };
        h.repeats += 1;
        if h.repeats > MAX_REPEATS {
            ffi::remove_timer(h.timer);
            self.held.remove(&id);
            return;
        }
        tap(h.nx);
    }
}

fn with_agent(f: impl FnOnce(&mut Agent)) {
    AGENT.with(|a| {
        if let Some(agent) = a.borrow_mut().as_mut() {
            f(agent)
        }
    });
}

extern "C" fn on_hotkey(_call: EventHandlerCallRef, event: EventRef, _user: *mut c_void) -> OSStatus {
    match ffi::hotkey_event(event) {
        Some((id, kind)) if id.signature == SIGNATURE => {
            with_agent(|a| match kind {
                ffi::kEventHotKeyPressed => a.pressed(id.id),
                ffi::kEventHotKeyReleased => a.released(id.id),
                _ => {}
            });
            ffi::noErr
        }
        _ => ffi::eventNotHandledErr,
    }
}

extern "C" fn on_repeat(timer: TimerRef, _info: *mut c_void) {
    with_agent(|a| a.repeat(timer));
}

extern "C" fn on_access_check(_timer: TimerRef, _info: *mut c_void) {
    with_agent(|a| a.refresh_access());
}

/// Entry point of `global-media-shortcuts agent media/<name>=<combo>…`.
pub fn main(args: &[String]) -> ExitCode {
    let bindings: Vec<AgentBinding> = args.iter().filter_map(|a| AgentBinding::from_arg(a)).collect();
    if bindings.is_empty() || bindings.len() != args.len() {
        eprintln!("global-media-shortcuts agent: invalid bindings {args:?}");
        return ExitCode::from(2);
    }

    let st = ffi::install_hotkey_handler(on_hotkey);
    if st != ffi::noErr {
        eprintln!("global-media-shortcuts agent: InstallEventHandler failed ({st})");
        return ExitCode::FAILURE;
    }

    let mut hot = Vec::new();
    let mut state = AgentState { pid: std::process::id(), post_event_access: false, hotkeys: Vec::new() };
    for (i, b) in bindings.iter().enumerate() {
        let (Some(nx), Some((vk, mods))) = (keys::nx_code(&b.action.action), keys::to_carbon(b.key)) else {
            eprintln!("global-media-shortcuts agent: unsupported binding {}", b.to_arg());
            return ExitCode::from(2);
        };
        let id = EventHotKeyID { signature: SIGNATURE, id: i as u32 };
        let mut status = ffi::register_hotkey(vk, mods, id, true);
        if status == ffi::eventHotKeyExistsErr {
            // Someone else registered it (non-exclusively): share it rather than fail.
            eprintln!("global-media-shortcuts agent: {} is also registered by another app; both will react", b.to_arg());
            status = ffi::register_hotkey(vk, mods, id, false);
        }
        if status != ffi::noErr {
            eprintln!("global-media-shortcuts agent: RegisterEventHotKey {} failed ({status})", b.to_arg());
        }
        hot.push(Hot { nx });
        state.hotkeys.push(HotKeyState { key: b.key, status });
    }

    // Shows the system Accessibility prompt the first time.
    state.post_event_access = ffi::request_post_access() || ffi::post_access() || ffi::accessibility_trusted();
    write_state(&state);
    let access_timer =
        if state.post_event_access { std::ptr::null_mut() } else { ffi::add_timer(ACCESS_RECHECK, ACCESS_RECHECK, on_access_check) };

    AGENT.with(|a| *a.borrow_mut() = Some(Agent { hot, held: BTreeMap::new(), state, access_timer }));
    ffi::run_event_loop();
    ExitCode::SUCCESS
}
