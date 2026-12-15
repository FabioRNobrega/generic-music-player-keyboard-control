//! macOS backend. All macOS-specific code lives under `src/macos/`.
//!
//! - `keys`, `symbolic`, `launchd`: pure logic, compiled and tested on every OS.
//! - `ffi`, `agent`, `MacRegistry`: macOS only.
//!
//! Actions:
//! - `media/<name>`: the agent's bindings, stored in the LaunchAgent plist.
//! - `symbolichotkeys/<id>`: macOS system shortcuts; "no keys" means disabled.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

pub mod keys;
pub mod launchd;
pub mod symbolic;

#[cfg(target_os = "macos")]
pub mod agent;
#[cfg(target_os = "macos")]
mod ffi;
#[cfg(target_os = "macos")]
pub use registry::MacRegistry;

#[cfg(target_os = "macos")]
mod registry {
    use super::launchd::{self, AgentBinding, AgentState, BUNDLE_ID, MEDIA};
    use super::{ffi, symbolic};
    use crate::backup::state_dir;
    use crate::registry::{is_single, seq, ActionId, KeySeq, Result, ShortcutRegistry};
    use std::collections::BTreeMap;
    use std::io::Write;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    const SYMBOLIC: &str = "symbolichotkeys";
    const SYMBOLIC_DOMAIN: &str = "com.apple.symbolichotkeys";
    const ACTIVATE_SETTINGS: &str = "/System/Library/PrivateFrameworks/SystemAdministration.framework/Resources/activateSettings";
    const ACCESSIBILITY_PANE: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";
    const APP: &str = "Applications/Global Media Shortcuts.app";

    pub struct MacRegistry {
        home: PathBuf,
        media: BTreeMap<String, Vec<KeySeq>>,
        symbolic: BTreeMap<u32, symbolic::Entry>,
        symbolic_changed: bool,
        agent_running: bool,
        agent: Option<AgentState>,
    }

    /// Run a command; stdout on success, an error with stderr otherwise.
    fn run(cmd: &str, args: &[&str], input: Option<&[u8]>) -> Result<String> {
        let mut child = Command::new(cmd)
            .args(args)
            .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{cmd}: {e}"))?;
        if let (Some(data), Some(mut stdin)) = (input, child.stdin.take()) {
            stdin.write_all(data)?;
        }
        let out = child.wait_with_output()?;
        if !out.status.success() {
            return Err(format!("{cmd} {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()).into());
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn plist_to_json(xml: &[u8]) -> Result<String> {
        run("/usr/bin/plutil", &["-convert", "json", "-o", "-", "-"], Some(xml))
    }

    impl MacRegistry {
        pub fn connect() -> Result<Self> {
            let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?);
            let mut reg = Self {
                home,
                media: BTreeMap::new(),
                symbolic: BTreeMap::new(),
                symbolic_changed: false,
                agent_running: false,
                agent: None,
            };
            if let Ok(xml) = std::fs::read(reg.plist()) {
                for b in launchd::parse_bindings(&plist_to_json(&xml)?)? {
                    reg.media.entry(b.action.action).or_default().push(seq(b.key));
                }
            }
            // `defaults export` goes through cfprefsd, so it sees unflushed changes.
            if let Ok(xml) = run("/usr/bin/defaults", &["export", SYMBOLIC_DOMAIN, "-"], None) {
                reg.symbolic = symbolic::parse(&plist_to_json(xml.as_bytes())?)?;
            }
            reg.agent_running = run("/bin/launchctl", &["print", &reg.service()], None)
                .map(|out| out.contains("state = running"))
                .unwrap_or(false);
            reg.agent = reg.read_agent_state();
            Ok(reg)
        }

        fn exe(&self) -> PathBuf {
            self.home.join(APP).join("Contents/MacOS/global-media-shortcuts")
        }
        fn plist(&self) -> PathBuf {
            self.home.join("Library/LaunchAgents").join(format!("{BUNDLE_ID}.plist"))
        }
        fn log(&self) -> PathBuf {
            self.home.join("Library/Logs/global-media-shortcuts.log")
        }
        fn agent_file() -> PathBuf {
            state_dir().join("agent.json")
        }
        fn domain() -> String {
            format!("gui/{}", ffi::uid())
        }
        fn service(&self) -> String {
            format!("{}/{BUNDLE_ID}", Self::domain())
        }
        fn read_agent_state(&self) -> Option<AgentState> {
            serde_json::from_str(&std::fs::read_to_string(Self::agent_file()).ok()?).ok()
        }

        fn symbolic_id(action: &ActionId) -> Result<u32> {
            Ok(action.action.parse().map_err(|_| format!("bad system shortcut id {action}"))?)
        }

        fn agent_bindings(&self) -> Vec<AgentBinding> {
            self.media
                .iter()
                .flat_map(|(name, keys)| {
                    keys.iter().filter(|s| s[0] != 0).map(move |s| AgentBinding { action: ActionId::new(MEDIA, name), key: s[0] })
                })
                .collect()
        }

        fn bootout(&self) {
            let _ = run("/bin/launchctl", &["bootout", &self.service()], None);
        }

        fn start_agent(&mut self, bindings: &[AgentBinding]) -> Result<()> {
            if !self.exe().exists() {
                return Err(format!("{} not found; run `make install`.", self.exe().display()).into());
            }
            let plist = launchd::render_plist(&self.exe().to_string_lossy(), &self.log().to_string_lossy(), bindings);
            if std::fs::read_to_string(self.plist()).ok().as_deref() != Some(plist.as_str()) {
                std::fs::create_dir_all(self.plist().parent().unwrap())?;
                std::fs::write(self.plist(), &plist)?;
            }
            let _ = std::fs::remove_file(Self::agent_file());
            // Restart, so an updated binary or changed bindings take effect.
            self.bootout();
            let plist_path = self.plist().to_string_lossy().into_owned();
            let mut last = Ok(String::new());
            for _ in 0..10 {
                last = run("/bin/launchctl", &["bootstrap", &Self::domain(), &plist_path], None);
                if last.is_ok() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(300)); // previous instance still exiting
            }
            last?;
            let deadline = Instant::now() + Duration::from_secs(3);
            while Instant::now() < deadline && self.read_agent_state().is_none() {
                std::thread::sleep(Duration::from_millis(100));
            }
            self.agent = self.read_agent_state();
            match &self.agent {
                None => println!("\nThe background agent did not report yet. Check with: make status (log: {})", self.log().display()),
                Some(s) if !s.post_event_access => {
                    println!("{ONBOARDING}");
                    let _ = run("/usr/bin/open", &[ACCESSIBILITY_PANE], None);
                }
                Some(s) => println!("\nBackground agent running (pid {}). The shortcuts are active.", s.pid),
            }
            Ok(())
        }

        fn stop_agent(&mut self) -> Result<()> {
            self.bootout();
            for f in [self.plist(), Self::agent_file()] {
                match std::fs::remove_file(&f) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                    _ => {}
                }
            }
            println!("Stopped the background agent and removed its LaunchAgent.");
            if run("/usr/bin/tccutil", &["reset", "Accessibility", BUNDLE_ID], None).is_ok() {
                println!("Removed \"Global Media Shortcuts\" from Privacy & Security -> Accessibility.");
            } else {
                println!("Remove \"Global Media Shortcuts\" from System Settings -> Privacy & Security -> Accessibility by hand.");
            }
            Ok(())
        }
    }

    const ONBOARDING: &str = "
One more step: allow \"Global Media Shortcuts\" in Accessibility.
macOS requires this so the tool can send the media keys (play/pause, volume, next/previous).
It does not let the tool read what you type.
  1. In the macOS dialog, click \"Open System Settings\" (it is opened for you now).
  2. Turn on \"Global Media Shortcuts\" (macOS asks for your password or Touch ID).
The shortcuts work as soon as it is on. Check with: make status";

    impl ShortcutRegistry for MacRegistry {
        fn get_keys(&self, action: &ActionId) -> Result<Vec<KeySeq>> {
            Ok(match action.component.as_str() {
                MEDIA => self.media.get(&action.action).cloned().unwrap_or_default(),
                SYMBOLIC => match self.symbolic.get(&Self::symbolic_id(action)?) {
                    Some(symbolic::Entry { enabled: true, key: Some(k), .. }) => vec![seq(*k)],
                    _ => vec![],
                },
                _ => vec![],
            })
        }

        fn set_keys(&mut self, action: &ActionId, keys: &[KeySeq]) -> Result<()> {
            match action.component.as_str() {
                MEDIA => {
                    self.media.insert(action.action.clone(), keys.to_vec());
                    Ok(())
                }
                SYMBOLIC => {
                    let id = Self::symbolic_id(action)?;
                    let entry = self.symbolic.get_mut(&id).ok_or_else(|| format!("unknown system shortcut {action}"))?;
                    let enabled = match (keys, entry.key) {
                        ([], _) => false,
                        ([s], Some(k)) if is_single(s, k) => true,
                        _ => return Err(format!("cannot rebind system shortcut {action}; only enable/disable is supported").into()),
                    };
                    let xml = symbolic::render_entry(enabled, &entry.value);
                    run("/usr/bin/defaults", &["write", SYMBOLIC_DOMAIN, "AppleSymbolicHotKeys", "-dict-add", &id.to_string(), &xml], None)?;
                    entry.enabled = enabled;
                    self.symbolic_changed = true;
                    Ok(())
                }
                _ => Err(format!("unknown action {action}").into()),
            }
        }

        fn actions_using(&self, key: i32) -> Result<Vec<ActionId>> {
            let media = self.media.iter().filter(|(_, ks)| ks.iter().any(|s| s.contains(&key))).map(|(n, _)| ActionId::new(MEDIA, n));
            let system = symbolic::using(&self.symbolic, key).into_iter().map(|id| ActionId::new(SYMBOLIC, &id.to_string()));
            Ok(media.chain(system).collect())
        }

        fn commit(&mut self) -> Result<()> {
            if self.symbolic_changed {
                if run(ACTIVATE_SETTINGS, &["-u"], None).is_err() {
                    println!("Could not reload keyboard shortcuts; log out and back in once to apply the change.");
                } else {
                    println!("System shortcut changes applied. If one still reacts, log out and back in once.");
                }
                self.symbolic_changed = false;
            }
            let bindings = self.agent_bindings();
            if bindings.is_empty() {
                self.stop_agent()
            } else {
                self.start_agent(&bindings)
            }
        }

        fn health(&self, key: i32) -> Option<String> {
            if !self.agent_running {
                return Some("agent not running".into());
            }
            match &self.agent {
                None => Some("agent has not reported its state".into()),
                Some(s) => s.problem(key),
            }
        }

        fn install_notice(&self) -> Option<String> {
            Some(
                "  (If you swapped Control and Command, press Ctrl+Alt on that keyboard.)\n\
                 App shortcuts using these keys (e.g. VS Code ⌥⌘←/→/↑/↓, Chrome ⌥⌘←/→) will not reach those apps while installed."
                    .into(),
            )
        }

        fn describe(&self, action: &ActionId) -> Option<String> {
            if action.component != SYMBOLIC {
                return None;
            }
            symbolic::name(action.action.parse().ok()?).map(str::to_string)
        }
    }
}
