//! Pure handling of macOS system shortcuts (`com.apple.symbolichotkeys`,
//! `AppleSymbolicHotKeys`): parse the `plutil -convert json` form, match
//! conflicts, and render the value `defaults write … -dict-add <id>` takes.

use super::keys::from_symbolic;
use crate::registry::Result;
use serde_json::Value;
use std::collections::BTreeMap;

/// One system shortcut.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub enabled: bool,
    /// The canonical key it is set to, if it is one of the keys we know.
    pub key: Option<i32>,
    /// The stored `value` dictionary, kept as is so it can be written back.
    pub value: Value,
}

/// Names of the system shortcuts that matter for the five combinations
/// (and their neighbours), as shown in System Settings.
const NAMES: &[(u32, &str)] = &[
    (32, "Mission Control"),
    (33, "Application windows"),
    (36, "Show Desktop"),
    (60, "Select the previous input source"),
    (61, "Select next source in Input menu"),
    (64, "Show Spotlight search"),
    (65, "Show Finder search window"),
    (79, "Move left a space"),
    (81, "Move right a space"),
];

pub fn name(id: u32) -> Option<&'static str> {
    NAMES.iter().find(|(i, _)| *i == id).map(|(_, n)| *n)
}

/// Parse `{"AppleSymbolicHotKeys": {"65": {"enabled": true, "value": {...}}}}`.
pub fn parse(json: &str) -> Result<BTreeMap<u32, Entry>> {
    let root: Value = serde_json::from_str(json)?;
    let mut out = BTreeMap::new();
    let Some(map) = root.get("AppleSymbolicHotKeys").and_then(Value::as_object) else {
        return Ok(out);
    };
    for (id, e) in map {
        let Ok(id) = id.parse::<u32>() else { continue };
        let enabled = e.get("enabled").and_then(as_bool).unwrap_or(false);
        let value = e.get("value").cloned().unwrap_or(Value::Null);
        let key = value
            .get("parameters")
            .and_then(Value::as_array)
            .filter(|p| p.len() == 3)
            .and_then(|p| from_symbolic(p[1].as_i64()?, p[2].as_i64()?));
        out.insert(id, Entry { enabled, key, value });
    }
    Ok(out)
}

/// plutil writes booleans as JSON booleans, but accept 0/1 too.
fn as_bool(v: &Value) -> Option<bool> {
    v.as_bool().or_else(|| v.as_i64().map(|i| i != 0))
}

/// Enabled entries set to `key`.
pub fn using(entries: &BTreeMap<u32, Entry>, key: i32) -> Vec<u32> {
    entries.iter().filter(|(_, e)| e.enabled && e.key == Some(key)).map(|(id, _)| *id).collect()
}

/// XML plist fragment for `defaults write com.apple.symbolichotkeys
/// AppleSymbolicHotKeys -dict-add <id> <this>`: same `value`, new `enabled`.
pub fn render_entry(enabled: bool, value: &Value) -> String {
    let mut s = String::from("<dict><key>enabled</key>");
    s.push_str(if enabled { "<true/>" } else { "<false/>" });
    if !value.is_null() {
        s.push_str("<key>value</key>");
        render_value(value, &mut s);
    }
    s.push_str("</dict>");
    s
}

fn render_value(v: &Value, s: &mut String) {
    match v {
        Value::Bool(b) => s.push_str(if *b { "<true/>" } else { "<false/>" }),
        Value::Number(n) if n.is_i64() || n.is_u64() => s.push_str(&format!("<integer>{n}</integer>")),
        Value::Number(n) => s.push_str(&format!("<real>{n}</real>")),
        Value::String(t) => s.push_str(&format!("<string>{}</string>", xml_escape(t))),
        Value::Array(a) => {
            s.push_str("<array>");
            a.iter().for_each(|x| render_value(x, s));
            s.push_str("</array>");
        }
        Value::Object(o) => {
            s.push_str("<dict>");
            for (k, x) in o {
                s.push_str(&format!("<key>{}</key>", xml_escape(k)));
                render_value(x, s);
            }
            s.push_str("</dict>");
        }
        Value::Null => {}
    }
}

pub fn xml_escape(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shortcuts::encode;

    // Trimmed from the reference machine (macOS 27.2.1).
    const FIXTURE: &str = r#"{"AppleSymbolicHotKeys":{
        "32":{"enabled":false,"value":{"type":"standard","parameters":[65535,126,9437184]}},
        "60":{"enabled":true,"value":{"type":"standard","parameters":[32,49,262144]}},
        "61":{"enabled":true,"value":{"type":"standard","parameters":[32,49,786432]}},
        "64":{"enabled":true,"value":{"type":"standard","parameters":[32,49,1048576]}},
        "65":{"enabled":true,"value":{"type":"standard","parameters":[65535,49,1572864]}},
        "98":{"enabled":false,"value":{"type":"standard","parameters":[65535,7,1179648]}},
        "164":{"enabled":false}
    }}"#;

    fn k(c: &str) -> i32 {
        encode(c).unwrap()
    }

    #[test]
    fn finder_search_window_conflicts_with_command_option_space() {
        let e = parse(FIXTURE).unwrap();
        assert_eq!(using(&e, k("Meta+Alt+Space")), vec![65]);
        assert_eq!(name(65), Some("Show Finder search window"));
    }

    #[test]
    fn other_space_shortcuts_never_match() {
        let e = parse(FIXTURE).unwrap();
        assert_eq!(e[&64].key, Some(k("Meta+Space")));
        assert_eq!(e[&61].key, Some(k("Ctrl+Alt+Space")));
        for c in ["Meta+Alt+Up", "Meta+Alt+Down", "Meta+Alt+Left", "Meta+Alt+Right"] {
            assert!(using(&e, k(c)).is_empty(), "{c}");
        }
    }

    #[test]
    fn disabled_entries_are_not_conflicts() {
        let mut e = parse(FIXTURE).unwrap();
        e.get_mut(&65).unwrap().enabled = false;
        assert!(using(&e, k("Meta+Alt+Space")).is_empty());
    }

    #[test]
    fn unknown_keys_and_missing_values_parse() {
        let e = parse(FIXTURE).unwrap();
        assert_eq!(e[&98].key, None);
        assert_eq!(e[&164].value, Value::Null);
        assert!(parse("{}").unwrap().is_empty());
    }

    #[test]
    fn render_flips_only_enabled() {
        let e = parse(FIXTURE).unwrap();
        let xml = render_entry(false, &e[&65].value);
        assert_eq!(
            xml,
            "<dict><key>enabled</key><false/><key>value</key><dict><key>parameters</key><array>\
             <integer>65535</integer><integer>49</integer><integer>1572864</integer></array>\
             <key>type</key><string>standard</string></dict></dict>"
        );
        assert!(render_entry(true, &e[&65].value).starts_with("<dict><key>enabled</key><true/>"));
    }
}
