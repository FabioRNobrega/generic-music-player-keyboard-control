//! The five fixed bindings per backend and the canonical (Qt) key-code
//! encoding shared by every backend and by `backup.json`.

use crate::registry::ActionId;

pub const CTRL: i32 = 0x0400_0000;
pub const ALT: i32 = 0x0800_0000;
pub const SHIFT: i32 = 0x0200_0000;
pub const META: i32 = 0x1000_0000;
pub const MODS: i32 = CTRL | ALT | SHIFT | META;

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

/// Which desktop backend a binding table targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Kde,
    Mac,
}

/// The backend this binary was built for.
pub fn current_backend() -> Backend {
    if cfg!(target_os = "macos") {
        Backend::Mac
    } else {
        Backend::Kde
    }
}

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

/// KDE: Ctrl+Alt on the native kglobalaccel actions.
pub const KDE_BINDINGS: [Binding; 5] = [
    Binding { combo: "Ctrl+Alt+Space", component: "mediacontrol", action: "playpausemedia", label: "Play/Pause" },
    Binding { combo: "Ctrl+Alt+Up", component: "kmix", action: "increase_volume", label: "Volume up" },
    Binding { combo: "Ctrl+Alt+Down", component: "kmix", action: "decrease_volume", label: "Volume down" },
    Binding { combo: "Ctrl+Alt+Left", component: "mediacontrol", action: "previousmedia", label: "Previous track" },
    Binding { combo: "Ctrl+Alt+Right", component: "mediacontrol", action: "nextmedia", label: "Next track" },
];

/// macOS: Command+Option ("Meta+Alt") on the agent's media-key actions.
pub const MAC_BINDINGS: [Binding; 5] = [
    Binding { combo: "Meta+Alt+Space", component: "media", action: "play", label: "Play/Pause" },
    Binding { combo: "Meta+Alt+Up", component: "media", action: "sound_up", label: "Volume up" },
    Binding { combo: "Meta+Alt+Down", component: "media", action: "sound_down", label: "Volume down" },
    Binding { combo: "Meta+Alt+Left", component: "media", action: "previous", label: "Previous track" },
    Binding { combo: "Meta+Alt+Right", component: "media", action: "next", label: "Next track" },
];

pub fn bindings(backend: Backend) -> &'static [Binding; 5] {
    match backend {
        Backend::Kde => &KDE_BINDINGS,
        Backend::Mac => &MAC_BINDINGS,
    }
}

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

/// Qt key combination int -> canonical text in Qt order (Meta+Ctrl+Alt+Shift), e.g. "Meta+Alt+Space".
pub fn decode(code: i32) -> String {
    let mut parts = Vec::new();
    for (m, n) in [(META, "Meta"), (CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift")] {
        if code & m != 0 {
            parts.push(n.to_string());
        }
    }
    parts.push(key_name(code));
    parts.join("+")
}

/// Human-readable text in the platform's own vocabulary:
/// KDE "Ctrl+Alt+Up", macOS "Cmd+Option+Up".
pub fn display(code: i32, backend: Backend) -> String {
    match backend {
        Backend::Kde => decode(code),
        Backend::Mac => {
            let mut parts: Vec<String> = [(META, "Cmd"), (ALT, "Option"), (CTRL, "Ctrl"), (SHIFT, "Shift")]
                .iter()
                .filter(|(m, _)| code & m != 0)
                .map(|(_, n)| n.to_string())
                .collect();
            parts.push(key_name(code));
            parts.join("+")
        }
    }
}

fn key_name(code: i32) -> String {
    let key = code & !MODS;
    match KEYS.iter().find(|(_, c)| *c == key) {
        Some((n, _)) => (*n).to_string(),
        None => format!("0x{key:x}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_bindings_round_trip() {
        for b in KDE_BINDINGS.iter().chain(MAC_BINDINGS.iter()) {
            assert_eq!(decode(b.key()), b.combo);
        }
    }

    #[test]
    fn known_values() {
        assert_eq!(encode("Ctrl+Alt+Space"), Some(0x0C00_0020));
        assert_eq!(encode("Ctrl+Alt+Up"), Some(0x0D00_0013));
        assert_eq!(encode("Meta+Alt+Space"), Some(0x1800_0020));
        assert_eq!(encode("Ctrl+Alt+Nope"), None);
    }

    #[test]
    fn keys_are_unique_per_backend() {
        for b in [Backend::Kde, Backend::Mac] {
            let mut ks: Vec<i32> = bindings(b).iter().map(|b| b.key()).collect();
            ks.sort();
            ks.dedup();
            assert_eq!(ks.len(), 5);
        }
    }

    #[test]
    fn kde_table_is_unchanged_from_phase_1() {
        let t: Vec<_> = KDE_BINDINGS.iter().map(|b| (b.combo, b.action_id().to_string())).collect();
        assert_eq!(
            t,
            vec![
                ("Ctrl+Alt+Space", "mediacontrol/playpausemedia".to_string()),
                ("Ctrl+Alt+Up", "kmix/increase_volume".to_string()),
                ("Ctrl+Alt+Down", "kmix/decrease_volume".to_string()),
                ("Ctrl+Alt+Left", "mediacontrol/previousmedia".to_string()),
                ("Ctrl+Alt+Right", "mediacontrol/nextmedia".to_string()),
            ]
        );
    }

    #[test]
    fn mac_table_uses_command_option_and_media_actions() {
        let actions: Vec<_> = MAC_BINDINGS.iter().map(|b| b.action_id().to_string()).collect();
        assert_eq!(actions, ["media/play", "media/sound_up", "media/sound_down", "media/previous", "media/next"]);
        assert!(MAC_BINDINGS.iter().all(|b| b.key() & MODS == META | ALT));
    }

    #[test]
    fn display_uses_platform_names() {
        let k = encode("Meta+Alt+Space").unwrap();
        assert_eq!(display(k, Backend::Mac), "Cmd+Option+Space");
        assert_eq!(display(encode("Ctrl+Alt+Up").unwrap(), Backend::Kde), "Ctrl+Alt+Up");
    }
}
