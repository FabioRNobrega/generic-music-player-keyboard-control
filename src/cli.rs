//! Command-line front end: install | uninstall | status.

use crate::backup::{Backup, Store};
use crate::planner::{plan_install, plan_uninstall, Restore};
use crate::registry::{is_single, Result, ShortcutRegistry};
use crate::shortcuts::{decode, BINDINGS};

pub const USAGE: &str = "Usage: global-media-shortcuts <install|uninstall|status>";

pub fn install(reg: &mut dyn ShortcutRegistry, store: &Store) -> Result<()> {
    let plan = plan_install(reg, &BINDINGS)?;

    println!("Global Media Shortcuts will bind:");
    for b in &BINDINGS {
        println!("  {:<16} -> {:<15} ({})", b.combo, b.label, b.action_id());
    }
    println!("\nNOTE: any other shortcut that uses these key combinations is always overridden.");
    if plan.conflicts.is_empty() {
        println!("No conflicting shortcuts found.");
    } else {
        println!("The following shortcuts will be overridden:");
        for c in &plan.conflicts {
            println!("  {:<16} was {}  -> now {}", c.combo, c.owner, c.target);
        }
    }

    if plan.changes.is_empty() {
        println!("\nAlready installed; nothing to change.");
        return Ok(());
    }

    let mut backup = store.load()?.unwrap_or(Backup { version: 1, entries: vec![] });
    for c in &plan.changes {
        backup.record(&c.action, &c.before, &c.after);
    }
    store.save(&backup)?; // saved before touching anything (FR11)

    // Free conflicting keys first, then assign them to the media actions.
    let targets: Vec<_> = BINDINGS.iter().map(|b| b.action_id()).collect();
    let (owners, media): (Vec<_>, Vec<_>) = plan.changes.iter().partition(|c| !targets.contains(&c.action));
    for c in owners.into_iter().chain(media) {
        reg.set_keys(&c.action, &c.after)?;
    }
    println!("\nInstalled. Backup: {}", store.path().display());
    Ok(())
}

pub fn uninstall(reg: &mut dyn ShortcutRegistry, store: &Store) -> Result<()> {
    let Some(backup) = store.load()? else {
        println!("No backup found at {}; nothing to restore.", store.path().display());
        return Ok(());
    };
    // Restore media actions first (frees the keys), then the overridden owners.
    let targets: Vec<_> = BINDINGS.iter().map(|b| b.action_id()).collect();
    let (mut media, owners): (Vec<_>, Vec<_>) = plan_uninstall(reg, &backup)?
        .into_iter()
        .partition(|r| matches!(r, Restore::Apply { action, .. } | Restore::Skip { action, .. } if targets.contains(action)));
    media.extend(owners);
    for r in media {
        match r {
            Restore::Apply { action, keys } => {
                reg.set_keys(&action, &keys)?;
                let shown: Vec<_> = keys.iter().filter(|s| s[0] != 0).map(|s| decode(s[0])).collect();
                println!("Restored {action}: [{}]", shown.join(", "));
            }
            Restore::Skip { action, .. } => {
                println!("Skipped {action}: changed by hand since install, left as is.");
            }
        }
    }
    store.remove_all()?;
    println!("Uninstalled; state removed.");
    Ok(())
}

pub fn status(reg: &dyn ShortcutRegistry) -> Result<bool> {
    let mut all = true;
    for b in &BINDINGS {
        let active = reg.get_keys(&b.action_id())?.iter().any(|s| is_single(s, b.key()));
        all &= active;
        println!("  {:<16} {:<15} {:<32} {}", b.combo, b.label, b.action_id().to_string(), if active { "active" } else { "NOT active" });
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::fake::InMemoryRegistry;

    #[test]
    fn install_twice_then_uninstall_restores() {
        let dir = std::env::temp_dir().join(format!("gms-cli-{}", std::process::id()));
        let store = Store::new(&dir);
        let original = InMemoryRegistry::default().with("kwin", "x", &[crate::shortcuts::encode("Ctrl+Alt+Down").unwrap()]);
        let mut reg = original.clone();
        install(&mut reg, &store).unwrap();
        assert!(status(&reg).unwrap());
        let first = store.load().unwrap();
        install(&mut reg, &store).unwrap();
        assert_eq!(store.load().unwrap(), first);
        uninstall(&mut reg, &store).unwrap();
        // Media actions end with empty key lists; original entries are back.
        for (a, k) in &original.actions {
            assert_eq!(&reg.actions[a], k);
        }
        assert!(reg.actions.iter().filter(|(a, _)| !original.actions.contains_key(*a)).all(|(_, k)| k.is_empty()));
        assert!(!dir.exists());
    }
}
