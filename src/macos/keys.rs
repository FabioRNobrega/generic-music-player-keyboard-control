//! Pure translation between the canonical (Qt) key codes and macOS key data:
//! virtual key codes, Carbon hot-key modifiers, `com.apple.symbolichotkeys`
//! modifier flags, and the `NX_KEYTYPE_*` media key codes.
//! Values come from the macOS SDK headers (see AGENTS.md).

use crate::shortcuts::{encode, ALT, CTRL, META, MODS, SHIFT};

// HIToolbox/Events.h: kVK_* virtual key codes.
const VKEYS: &[(&str, u32)] = &[("Space", 0x31), ("Left", 0x7B), ("Right", 0x7C), ("Down", 0x7D), ("Up", 0x7E)];

// HIToolbox/Events.h: Carbon modifier masks (cmdKeyBit 8, shiftKeyBit 9, optionKeyBit 11, controlKeyBit 12).
pub const CARBON_CMD: u32 = 1 << 8;
pub const CARBON_SHIFT: u32 = 1 << 9;
pub const CARBON_OPTION: u32 = 1 << 11;
pub const CARBON_CONTROL: u32 = 1 << 12;

// NSEventModifierFlags as stored in com.apple.symbolichotkeys.
pub const NS_SHIFT: i64 = 0x2_0000;
pub const NS_CONTROL: i64 = 0x4_0000;
pub const NS_OPTION: i64 = 0x8_0000;
pub const NS_COMMAND: i64 = 0x10_0000;
/// Added by macOS to arrow keys ("function" flag); ignored when matching.
#[allow(dead_code)] // reference value from the SDK, used in tests
pub const NS_FUNCTION: i64 = 0x80_0000;
const NS_MODS: i64 = NS_SHIFT | NS_CONTROL | NS_OPTION | NS_COMMAND;

// IOKit/hidsystem/ev_keymap.h
pub const NX_KEYTYPE_SOUND_UP: i32 = 0;
pub const NX_KEYTYPE_SOUND_DOWN: i32 = 1;
pub const NX_KEYTYPE_PLAY: i32 = 16;
#[allow(dead_code)] // reference value from the SDK, used in tests
pub const NX_KEYTYPE_NEXT: i32 = 17;
#[allow(dead_code)] // reference value from the SDK, used in tests
pub const NX_KEYTYPE_PREVIOUS: i32 = 18;
pub const NX_KEYTYPE_FAST: i32 = 19;
pub const NX_KEYTYPE_REWIND: i32 = 20;

/// The agent's actions and the media key each one posts.
/// Previous/next use the codes Apple keyboards emit on F7/F9 (REWIND/FAST).
pub const MEDIA: &[(&str, i32)] = &[
    ("play", NX_KEYTYPE_PLAY),
    ("sound_up", NX_KEYTYPE_SOUND_UP),
    ("sound_down", NX_KEYTYPE_SOUND_DOWN),
    ("previous", NX_KEYTYPE_REWIND),
    ("next", NX_KEYTYPE_FAST),
];

/// `media/<name>` -> NX_KEYTYPE code.
pub fn nx_code(name: &str) -> Option<i32> {
    MEDIA.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

/// Volume keys repeat while held, like the hardware keys.
pub fn repeats(nx: i32) -> bool {
    nx == NX_KEYTYPE_SOUND_UP || nx == NX_KEYTYPE_SOUND_DOWN
}

fn vkey(code: i32) -> Option<u32> {
    let key = code & !MODS;
    VKEYS.iter().find(|(n, _)| encode(n) == Some(key)).map(|(_, v)| *v)
}

/// Qt code -> (virtual key, Carbon modifiers) for `RegisterEventHotKey`.
/// On macOS, Meta is Command and Ctrl is the Control key.
pub fn to_carbon(code: i32) -> Option<(u32, u32)> {
    let mut mods = 0;
    for (q, c) in [(META, CARBON_CMD), (SHIFT, CARBON_SHIFT), (ALT, CARBON_OPTION), (CTRL, CARBON_CONTROL)] {
        if code & q != 0 {
            mods |= c;
        }
    }
    Some((vkey(code)?, mods))
}

/// Symbolic-hotkey `(virtual key, modifier flags)` -> Qt code, for the keys we know.
pub fn from_symbolic(vk: i64, flags: i64) -> Option<i32> {
    let (name, _) = VKEYS.iter().find(|(_, v)| i64::from(*v) == vk)?;
    let mut code = encode(name)?;
    let flags = flags & NS_MODS; // drops NS_FUNCTION and any other non-modifier bits
    for (n, q) in [(NS_COMMAND, META), (NS_SHIFT, SHIFT), (NS_OPTION, ALT), (NS_CONTROL, CTRL)] {
        if flags & n != 0 {
            code |= q;
        }
    }
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shortcuts::MAC_BINDINGS;

    fn k(c: &str) -> i32 {
        encode(c).unwrap()
    }

    #[test]
    fn command_option_space_matches_carbon_and_symbolic_forms() {
        assert_eq!(to_carbon(k("Meta+Alt+Space")), Some((0x31, 0x0900)));
        assert_eq!(from_symbolic(49, 1_572_864), Some(k("Meta+Alt+Space")));
    }

    #[test]
    fn every_mac_binding_round_trips() {
        for b in &MAC_BINDINGS {
            let (vk, carbon) = to_carbon(b.key()).unwrap();
            assert_eq!(carbon, CARBON_CMD | CARBON_OPTION);
            let flags = NS_COMMAND | NS_OPTION | NS_FUNCTION; // arrows carry the function flag
            assert_eq!(from_symbolic(i64::from(vk), flags), Some(b.key()));
            assert!(nx_code(b.action).is_some());
        }
    }

    #[test]
    fn control_option_is_not_command_option() {
        assert_eq!(from_symbolic(49, 786_432), Some(k("Ctrl+Alt+Space")));
        assert_ne!(from_symbolic(49, 786_432), Some(k("Meta+Alt+Space")));
    }

    #[test]
    fn unknown_keys_are_ignored() {
        assert_eq!(from_symbolic(0x00, NS_COMMAND), None);
        assert_eq!(to_carbon(k("Ctrl+Alt+Media Play")), None);
    }

    #[test]
    fn media_codes_match_sdk_header_values() {
        assert_eq!(nx_code("play"), Some(16));
        assert_eq!(nx_code("sound_up"), Some(0));
        assert_eq!(nx_code("sound_down"), Some(1));
        assert_eq!(nx_code("previous"), Some(20));
        assert_eq!(nx_code("next"), Some(19));
        assert_eq!((NX_KEYTYPE_NEXT, NX_KEYTYPE_PREVIOUS), (17, 18));
        assert!(repeats(0) && repeats(1) && !repeats(16));
    }
}
