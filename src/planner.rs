//! Pure planning logic: what to change on install, what to restore on uninstall.

use crate::backup::Backup;
use crate::registry::{is_single, seq, ActionId, KeySeq, Result, ShortcutRegistry};
use crate::shortcuts::Binding;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub struct Conflict {
    pub combo: &'static str,
    pub owner: ActionId,
    pub target: ActionId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub action: ActionId,
    pub before: Vec<KeySeq>,
    pub after: Vec<KeySeq>,
}

#[derive(Debug, Default, PartialEq)]
pub struct InstallPlan {
    pub conflicts: Vec<Conflict>,
    pub changes: Vec<Change>,
}

pub fn plan_install(reg: &dyn ShortcutRegistry, bindings: &[Binding]) -> Result<InstallPlan> {
    let mut before: BTreeMap<ActionId, Vec<KeySeq>> = BTreeMap::new();
    let mut work: BTreeMap<ActionId, Vec<KeySeq>> = BTreeMap::new();
    let mut load = |a: &ActionId, work: &mut BTreeMap<ActionId, Vec<KeySeq>>| -> Result<()> {
        if !work.contains_key(a) {
            let k = reg.get_keys(a)?;
            before.insert(a.clone(), k.clone());
            work.insert(a.clone(), k);
        }
        Ok(())
    };
    let mut conflicts = Vec::new();

    for b in bindings {
        let key = b.key();
        let target = b.action_id();
        for owner in reg.actions_using(key)? {
            if owner == target {
                continue;
            }
            load(&owner, &mut work)?;
            let keys = work.get_mut(&owner).unwrap();
            let n = keys.len();
            // Drop any sequence that contains the combination (FR10).
            keys.retain(|s| !s.contains(&key));
            if keys.len() != n {
                conflicts.push(Conflict { combo: b.combo, owner: owner.clone(), target: target.clone() });
            }
        }
        load(&target, &mut work)?;
        let keys = work.get_mut(&target).unwrap();
        // Add alongside existing keys, never replacing them (FR6); no duplicates (FR13).
        if !keys.iter().any(|s| is_single(s, key)) {
            keys.push(seq(key));
        }
    }

    let changes = work
        .into_iter()
        .filter(|(a, after)| before.get(a) != Some(after))
        .map(|(a, after)| Change { before: before[&a].clone(), action: a, after })
        .collect();
    Ok(InstallPlan { conflicts, changes })
}

#[derive(Debug, PartialEq)]
pub enum Restore {
    /// Set the action back to these keys.
    Apply { action: ActionId, keys: Vec<KeySeq> },
    /// Edited by hand since install: left alone.
    Skip { action: ActionId, current: Vec<KeySeq> },
}

pub fn plan_uninstall(reg: &dyn ShortcutRegistry, backup: &Backup) -> Result<Vec<Restore>> {
    let mut out = Vec::new();
    for e in &backup.entries {
        let current = reg.get_keys(&e.action)?;
        if same_keys(&current, &e.after) {
            out.push(Restore::Apply { action: e.action.clone(), keys: e.before.clone() });
        } else if !same_keys(&current, &e.before) {
            out.push(Restore::Skip { action: e.action.clone(), current });
        }
    }
    Ok(out)
}

/// Key lists are compared as sets: KDE may reorder sequences when storing them.
pub fn same_keys(a: &[KeySeq], b: &[KeySeq]) -> bool {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    a.sort();
    b.sort();
    a == b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::fake::InMemoryRegistry;
    use crate::shortcuts::{encode, KDE_BINDINGS as BINDINGS, MAC_BINDINGS};

    const VOL_UP: i32 = 0x0100_0072; // Qt::Key_VolumeUp
    const PLAY: i32 = 0x0100_0080; // Qt::Key_MediaTogglePlayPause

    fn k(c: &str) -> i32 {
        encode(c).unwrap()
    }

    fn native() -> InMemoryRegistry {
        InMemoryRegistry::default()
            .with("kmix", "increase_volume", &[VOL_UP])
            .with("kmix", "decrease_volume", &[])
            .with("mediacontrol", "playpausemedia", &[PLAY])
            .with("mediacontrol", "previousmedia", &[])
            .with("mediacontrol", "nextmedia", &[])
    }

    fn apply(reg: &mut InMemoryRegistry, plan: &InstallPlan) -> Backup {
        let mut b = Backup::default();
        for c in &plan.changes {
            reg.set_keys(&c.action, &c.after).unwrap();
            b.record(&c.action, &c.before, &c.after);
        }
        b
    }

    #[test]
    fn clean_install_adds_five_keys_no_conflicts() {
        let reg = native();
        let plan = plan_install(&reg, &BINDINGS).unwrap();
        assert!(plan.conflicts.is_empty());
        assert_eq!(plan.changes.len(), 5);
    }

    #[test]
    fn native_keys_are_preserved() {
        let mut reg = native();
        let plan = plan_install(&reg, &BINDINGS).unwrap();
        apply(&mut reg, &plan);
        let up = reg.get_keys(&ActionId::new("kmix", "increase_volume")).unwrap();
        assert_eq!(up, vec![seq(VOL_UP), seq(k("Ctrl+Alt+Up"))]);
    }

    #[test]
    fn conflict_is_reported_and_removed() {
        let mut reg = native().with("kwin", "some_action", &[k("Ctrl+Alt+Space"), 0x41]);
        let plan = plan_install(&reg, &BINDINGS).unwrap();
        assert_eq!(plan.conflicts.len(), 1);
        assert_eq!(plan.conflicts[0].owner, ActionId::new("kwin", "some_action"));
        assert_eq!(plan.conflicts[0].combo, "Ctrl+Alt+Space");
        apply(&mut reg, &plan);
        assert_eq!(reg.get_keys(&ActionId::new("kwin", "some_action")).unwrap(), vec![seq(0x41)]);
    }

    #[test]
    fn second_install_is_noop() {
        let mut reg = native();
        let plan = plan_install(&reg, &BINDINGS).unwrap();
        apply(&mut reg, &plan);
        assert_eq!(plan_install(&reg, &BINDINGS).unwrap(), InstallPlan::default());
    }

    #[test]
    fn uninstall_restores_everything() {
        let original = native().with("kwin", "x", &[k("Ctrl+Alt+Left")]);
        let mut reg = original.clone();
        let plan = plan_install(&reg, &BINDINGS).unwrap();
        let backup = apply(&mut reg, &plan);
        for r in plan_uninstall(&reg, &backup).unwrap() {
            match r {
                Restore::Apply { action, keys } => reg.set_keys(&action, &keys).unwrap(),
                Restore::Skip { .. } => panic!("unexpected skip"),
            }
        }
        assert_eq!(reg.actions, original.actions);
    }

    #[test]
    fn uninstall_ignores_reordering_by_the_desktop() {
        let mut reg = native();
        let plan = plan_install(&reg, &BINDINGS).unwrap();
        let backup = apply(&mut reg, &plan);
        let a = ActionId::new("kmix", "increase_volume");
        let mut keys = reg.get_keys(&a).unwrap();
        keys.reverse(); // KDE stores the newest key first
        reg.set_keys(&a, &keys).unwrap();
        let r = plan_uninstall(&reg, &backup).unwrap();
        assert!(r.contains(&Restore::Apply { action: a, keys: vec![seq(VOL_UP)] }));
        assert!(!r.iter().any(|x| matches!(x, Restore::Skip { .. })));
    }

    #[test]
    fn uninstall_skips_hand_edited_actions() {
        let mut reg = native();
        let plan = plan_install(&reg, &BINDINGS).unwrap();
        let backup = apply(&mut reg, &plan);
        let a = ActionId::new("kmix", "increase_volume");
        reg.set_keys(&a, &[seq(0x99)]).unwrap();
        let r = plan_uninstall(&reg, &backup).unwrap();
        assert!(r.contains(&Restore::Skip { action: a, current: vec![seq(0x99)] }));
        assert_eq!(r.iter().filter(|x| matches!(x, Restore::Apply { .. })).count(), 4);
    }

    // macOS shape: a system shortcut (symbolichotkeys/65, Cmd+Option+Space)
    // and the agent's media/* actions, empty before install.
    fn mac() -> InMemoryRegistry {
        InMemoryRegistry::default().with("symbolichotkeys", "65", &[k("Meta+Alt+Space")])
    }

    #[test]
    fn mac_install_overrides_system_shortcut() {
        let mut reg = mac();
        let plan = plan_install(&reg, &MAC_BINDINGS).unwrap();
        assert_eq!(plan.conflicts.len(), 1);
        assert_eq!(plan.conflicts[0].owner, ActionId::new("symbolichotkeys", "65"));
        assert_eq!(plan.changes.len(), 6);
        apply(&mut reg, &plan);
        assert!(reg.get_keys(&ActionId::new("symbolichotkeys", "65")).unwrap().is_empty());
        assert_eq!(plan_install(&reg, &MAC_BINDINGS).unwrap(), InstallPlan::default());
    }

    #[test]
    fn mac_uninstall_restores_system_shortcut_and_empties_agent() {
        let original = mac();
        let mut reg = original.clone();
        let plan = plan_install(&reg, &MAC_BINDINGS).unwrap();
        let backup = apply(&mut reg, &plan);
        for r in plan_uninstall(&reg, &backup).unwrap() {
            match r {
                Restore::Apply { action, keys } => reg.set_keys(&action, &keys).unwrap(),
                Restore::Skip { .. } => panic!("unexpected skip"),
            }
        }
        assert_eq!(reg.get_keys(&ActionId::new("symbolichotkeys", "65")).unwrap(), vec![seq(k("Meta+Alt+Space"))]);
        assert!(MAC_BINDINGS.iter().all(|b| reg.get_keys(&b.action_id()).unwrap().is_empty()));
    }

    #[test]
    fn mac_hand_reenabled_system_shortcut_is_skipped() {
        let mut reg = mac();
        let plan = plan_install(&reg, &MAC_BINDINGS).unwrap();
        let backup = apply(&mut reg, &plan);
        let a = ActionId::new("symbolichotkeys", "65");
        reg.set_keys(&a, &[seq(0x41)]).unwrap(); // user rebound it by hand
        let r = plan_uninstall(&reg, &backup).unwrap();
        assert!(r.contains(&Restore::Skip { action: a, current: vec![seq(0x41)] }));
    }
}
