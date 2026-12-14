//! The five fixed bindings and Qt key-code encoding used by kglobalaccel.

use crate::registry::ActionId;

const CTRL: i32 = 0x0400_0000;
const ALT: i32 = 0x0800_0000;
const SHIFT: i32 = 0x0200_0000;
const META: i32 = 0x1000_0000;
const MODS: i32 = CTRL | ALT | SHIFT | META;

const KEYS: &[(&str, i32)] = &[
    ("Space", 0x20),
    ("Left", 0x0100_0012),
    ("Up", 0x0100_0013),
    ("Right", 0x0100_0014),
    ("Down", 0x0100_0015),
    ("Volume Down", 0x0100_0070),
    ("Volume Mute", 0x0100_0071),
    ("Volume Up", 0x0100_0072),
    ("Media Play", 0x0100_0080),
    ("Media Stop", 0x0100_0081),
    ("Media Previous", 0x0100_0082),
    ("Media Next", 0x0100_0083),
];

pub struct Binding {
    pub combo: &'static str,
    pub component: &'static str,
    pub action: &'static str,
    pub label: &'static str,
}

impl Binding {
    pub fn action_id(&self) -> ActionId {
        ActionId::new(self.component, self.action)
    }
    pub fn key(&self) -> i32 {
        encode(self.combo).expect("built-in combo is valid")
    }
}

pub const BINDINGS: [Binding; 5] = [
    Binding { combo: "Ctrl+Alt+Space", component: "mediacontrol", action: "playpausemedia", label: "Play/Pause" },
    Binding { combo: "Ctrl+Alt+Up", component: "kmix", action: "increase_volume", label: "Volume up" },
    Binding { combo: "Ctrl+Alt+Down", component: "kmix", action: "decrease_volume", label: "Volume down" },
    Binding { combo: "Ctrl+Alt+Left", component: "mediacontrol", action: "previousmedia", label: "Previous track" },
    Binding { combo: "Ctrl+Alt+Right", component: "mediacontrol", action: "nextmedia", label: "Next track" },
];

/// "Ctrl+Alt+Up" -> Qt key combination int.
pub fn encode(combo: &str) -> Option<i32> {
    let mut code = 0;
    for part in combo.split('+') {
        code |= match part {
            "Ctrl" => CTRL,
            "Alt" => ALT,
            "Shift" => SHIFT,
            "Meta" => META,
            k => KEYS.iter().find(|(n, _)| *n == k)?.1,
        };
    }
    Some(code)
}

/// Qt key combination int -> human-readable text (best effort).
pub fn decode(code: i32) -> String {
    let mut parts = Vec::new();
    for (m, n) in [(CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift"), (META, "Meta")] {
        if code & m != 0 {
            parts.push(n.to_string());
        }
    }
    let key = code & !MODS;
    match KEYS.iter().find(|(_, c)| *c == key) {
        Some((n, _)) => parts.push((*n).to_string()),
        None => parts.push(format!("0x{key:x}")),
    }
    parts.join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_bindings_round_trip() {
        for b in &BINDINGS {
            assert_eq!(decode(b.key()), b.combo);
        }
    }

    #[test]
    fn known_values() {
        assert_eq!(encode("Ctrl+Alt+Space"), Some(0x0C00_0020));
        assert_eq!(encode("Ctrl+Alt+Up"), Some(0x0D00_0013));
        assert_eq!(encode("Ctrl+Alt+Nope"), None);
    }

    #[test]
    fn keys_are_unique() {
        let mut ks: Vec<i32> = BINDINGS.iter().map(|b| b.key()).collect();
        ks.sort();
        ks.dedup();
        assert_eq!(ks.len(), 5);
    }
}
