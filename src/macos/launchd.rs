//! Pure handling of the LaunchAgent plist (the single source of truth for the
//! agent's bindings) and of the agent's runtime state file `agent.json`.

use super::symbolic::xml_escape;
use crate::registry::{ActionId, Result};
use crate::shortcuts::{decode, encode};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const BUNDLE_ID: &str = "io.github.fabiornobrega.global-media-shortcuts";
/// Component of the agent's actions (`media/play`, …).
pub const MEDIA: &str = "media";

/// One agent binding as passed on its command line: `media/play=Meta+Alt+Space`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentBinding {
    pub action: ActionId,
    pub key: i32,
}

impl AgentBinding {
    pub fn to_arg(&self) -> String {
        format!("{}={}", self.action, decode(self.key))
    }
    pub fn from_arg(arg: &str) -> Option<Self> {
        let (action, combo) = arg.split_once('=')?;
        let (component, name) = action.split_once('/')?;
        Some(Self { action: ActionId::new(component, name), key: encode(combo)? })
    }
}

/// The LaunchAgent plist (XML) that runs `<exe> agent <bindings…>` at login.
pub fn render_plist(exe: &str, log: &str, bindings: &[AgentBinding]) -> String {
    let mut args = format!("        <string>{}</string>\n        <string>agent</string>\n", xml_escape(exe));
    for b in bindings {
        args.push_str(&format!("        <string>{}</string>\n", xml_escape(&b.to_arg())));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{id}</string>
    <key>ProgramArguments</key>
    <array>
{args}    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <dict>
        <key>SuccessfulExit</key>
        <false/>
    </dict>
    <key>LimitLoadToSessionType</key>
    <string>Aqua</string>
    <key>ProcessType</key>
    <string>Interactive</string>
    <key>AssociatedBundleIdentifiers</key>
    <array>
        <string>{id}</string>
    </array>
    <key>StandardErrorPath</key>
    <string>{log}</string>
</dict>
</plist>
"#,
        id = BUNDLE_ID,
        log = xml_escape(log),
    )
}

/// Bindings from the `plutil -convert json` form of the plist.
pub fn parse_bindings(plist_json: &str) -> Result<Vec<AgentBinding>> {
    let v: Value = serde_json::from_str(plist_json)?;
    let args: Vec<&str> = v
        .get("ProgramArguments")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    Ok(args.iter().skip_while(|a| **a != "agent").skip(1).filter_map(|a| AgentBinding::from_arg(a)).collect())
}

/// What the running agent reports about itself (`agent.json`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AgentState {
    pub pid: u32,
    /// Accessibility ("post events") permission granted.
    pub post_event_access: bool,
    pub hotkeys: Vec<HotKeyState>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HotKeyState {
    pub key: i32,
    /// `RegisterEventHotKey` result: 0 = registered, -9878 = held exclusively by another app.
    pub status: i32,
}

impl AgentState {
    /// Problem with `key` as seen by the agent, if any.
    pub fn problem(&self, key: i32) -> Option<String> {
        match self.hotkeys.iter().find(|h| h.key == key) {
            None => Some("not registered by the agent".into()),
            Some(h) if h.status == -9878 => Some("taken by another app".into()),
            Some(h) if h.status != 0 => Some(format!("hot key registration failed ({})", h.status)),
            Some(_) if !self.post_event_access => Some("Accessibility not granted".into()),
            Some(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shortcuts::MAC_BINDINGS;

    fn all() -> Vec<AgentBinding> {
        MAC_BINDINGS.iter().map(|b| AgentBinding { action: b.action_id(), key: b.key() }).collect()
    }

    #[test]
    fn plist_has_required_keys_and_bindings() {
        let exe = "/Users/me/Applications/Global Media Shortcuts.app/Contents/MacOS/global-media-shortcuts";
        let p = render_plist(exe, "/Users/me/Library/Logs/global-media-shortcuts.log", &all());
        for needle in [
            "<string>io.github.fabiornobrega.global-media-shortcuts</string>",
            "<string>/Users/me/Applications/Global Media Shortcuts.app/Contents/MacOS/global-media-shortcuts</string>",
            "<string>agent</string>",
            "<string>media/play=Meta+Alt+Space</string>",
            "<string>media/next=Meta+Alt+Right</string>",
            "<key>RunAtLoad</key>\n    <true/>",
            "<key>SuccessfulExit</key>\n        <false/>",
            "<string>Aqua</string>",
            "<string>Interactive</string>",
            "<key>AssociatedBundleIdentifiers</key>",
        ] {
            assert!(p.contains(needle), "missing {needle}");
        }
    }

    #[test]
    fn bindings_round_trip_through_plist_json() {
        let json = serde_json::json!({
            "Label": BUNDLE_ID,
            "ProgramArguments": std::iter::once("/x/gms".to_string())
                .chain(std::iter::once("agent".to_string()))
                .chain(all().iter().map(AgentBinding::to_arg))
                .collect::<Vec<_>>(),
        })
        .to_string();
        assert_eq!(parse_bindings(&json).unwrap(), all());
        assert!(parse_bindings("{}").unwrap().is_empty());
    }

    #[test]
    fn agent_state_reports_the_first_problem() {
        let k = MAC_BINDINGS[0].key();
        let mut s = AgentState { pid: 1, post_event_access: false, hotkeys: vec![HotKeyState { key: k, status: 0 }] };
        assert_eq!(s.problem(k).as_deref(), Some("Accessibility not granted"));
        s.post_event_access = true;
        assert_eq!(s.problem(k), None);
        s.hotkeys[0].status = -9878;
        assert_eq!(s.problem(k).as_deref(), Some("taken by another app"));
        assert_eq!(s.problem(MAC_BINDINGS[1].key()).as_deref(), Some("not registered by the agent"));
    }
}
