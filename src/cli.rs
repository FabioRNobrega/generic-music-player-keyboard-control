//! Command-line front end: install | uninstall | status.
//! Backend-agnostic: everything desktop-specific comes through `ShortcutRegistry`.

use crate::backup::{Backup, Store};
use crate::planner::{plan_install, plan_uninstall, Restore};
use crate::registry::{is_single, ActionId, Result, ShortcutRegistry};
use crate::shortcuts::{display, encode, Backend, Binding};

pub const USAGE: &str = "Usage: global-media-shortcuts <install|uninstall|status>";

fn owner_name(reg: &dyn ShortcutRegistry, a: &ActionId) -> String {
    match reg.describe(a) {
        Some(name) => format!("\"{name}\" ({a})"),
        None => a.to_string(),
    }
}

pub fn install(reg: &mut dyn ShortcutRegistry, store: &Store, bindings: &[Binding], backend: Backend) -> Result<()> {
    let plan = plan_install(reg, bindings)?;
    let show = |k: i32| display(k, backend);
    println!("Global Media Shortcuts will bind:");
    for b in bindings {
        println!("  {:<18} -> {:<15} ({})", show(b.key()), b.label, b.action_id());
    }
    if let Some(notice) = reg.install_notice() {
        println!("{notice}");
    }
    println!("\nNOTE: any other shortcut that uses these key combinations is always overridden.");
    if plan.conflicts.is_empty() {
        println!("No conflicting shortcuts found.");
    } else {
        println!("The following shortcuts will be overridden:");
        for c in &plan.conflicts {
            let key = encode(c.combo).map(show).unwrap_or_else(|| c.combo.to_string());
            println!("  {:<18} was {}  -> now {}", key, owner_name(reg, &c.owner), c.target);
        }
    }
    if plan.changes.is_empty() {
        println!("\nAlready installed; nothing to change.");
    } else {
        let mut backup = store.load()?.unwrap_or(Backup { version: 1, entries: vec![] });
        for c in &plan.changes {
            backup.record(&c.action, &c.before, &c.after);
        }
        store.save(&backup)?; // saved before touching anything (FR11)
        // Free conflicting keys first, then assign them to the media actions.
        let targets: Vec<_> = bindings.iter().map(|b| b.action_id()).collect();
        let (owners, media): (Vec<_>, Vec<_>) = plan.changes.iter().partition(|c| !targets.contains(&c.action));
        for c in owners.into_iter().chain(media) {
            reg.set_keys(&c.action, &c.after)?;
        }
        println!("\nInstalled. Backup: {}", store.path().display());
    }
    // Always commit: on macOS this (re)starts the agent, e.g. after an update.
    reg.commit()
}

pub fn uninstall(reg: &mut dyn ShortcutRegistry, store: &Store, bindings: &[Binding], backend: Backend) -> Result<()> {
    let Some(backup) = store.load()? else {
        println!("No backup found at {}; nothing to restore.", store.path().display());
        return Ok(());
    };
    // Restore media actions first (frees the keys), then the overridden owners.
    let targets: Vec<_> = bindings.iter().map(|b| b.action_id()).collect();
    let (mut media, owners): (Vec<_>, Vec<_>) = plan_uninstall(reg, &backup)?
        .into_iter()
        .partition(|r| matches!(r, Restore::Apply { action, .. } | Restore::Skip { action, .. } if targets.contains(action)));
    media.extend(owners);
    for r in media {
        match r {
            Restore::Apply { action, keys } => {
                reg.set_keys(&action, &keys)?;
                let shown: Vec<_> = keys.iter().filter(|s| s[0] != 0).map(|s| display(s[0], backend)).collect();
                println!("Restored {action}: [{}]", shown.join(", "));
            }
            Restore::Skip { action, .. } => {
                println!("Skipped {action}: changed by hand since install, left as is.");
            }
        }
    }
    reg.commit()?; // before the state directory goes away
    store.remove_all()?;
    println!("Uninstalled; state removed.");
    Ok(())
}

pub fn status(reg: &dyn ShortcutRegistry, bindings: &[Binding], backend: Backend) -> Result<bool> {
    let mut all = true;
    for b in bindings {
        let key = b.key();
        let bound = reg.get_keys(&b.action_id())?.iter().any(|s| is_single(s, key));
        let state = match (bound, reg.health(key)) {
            (false, _) => "NOT active".to_string(),
            (true, Some(why)) => format!("NOT active ({why})"),
            (true, None) => "active".to_string(),
        };
        all &= state == "active";
        println!("  {:<18} {:<15} {:<32} {}", display(key, backend), b.label, b.action_id().to_string(), state);
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::fake::InMemoryRegistry;
    use crate::registry::seq;
    use crate::shortcuts::{KDE_BINDINGS, MAC_BINDINGS};

    fn tmp(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("gms-cli-{tag}-{}", std::process::id()))
    }

    #[test]
    fn install_twice_then_uninstall_restores() {
        let dir = tmp("kde");
        let store = Store::new(&dir);
        let original = InMemoryRegistry::default().with("kwin", "x", &[encode("Ctrl+Alt+Down").unwrap()]);
        let mut reg = original.clone();
        install(&mut reg, &store, &KDE_BINDINGS, Backend::Kde).unwrap();
        assert!(status(&reg, &KDE_BINDINGS, Backend::Kde).unwrap());
        let first = store.load().unwrap();
        install(&mut reg, &store, &KDE_BINDINGS, Backend::Kde).unwrap();
        assert_eq!(store.load().unwrap(), first);
        uninstall(&mut reg, &store, &KDE_BINDINGS, Backend::Kde).unwrap();
        // Media actions end with empty key lists; original entries are back.
        for (a, k) in &original.actions {
            assert_eq!(&reg.actions[a], k);
        }
        assert!(reg.actions.iter().filter(|(a, _)| !original.actions.contains_key(*a)).all(|(_, k)| k.is_empty()));
        assert!(!dir.exists());
    }

    #[test]
    fn commit_is_called_once_per_command_and_before_state_removal() {
        let dir = tmp("commit");
        let store = Store::new(&dir);
        let mut reg = InMemoryRegistry::default();
        install(&mut reg, &store, &MAC_BINDINGS, Backend::Mac).unwrap();
        assert_eq!(reg.commits.len(), 1);
        uninstall(&mut reg, &store, &MAC_BINDINGS, Backend::Mac).unwrap();
        assert_eq!(reg.commits.len(), 2);
        assert!(!dir.exists());
    }

    #[test]
    fn uninstall_commits_while_backup_still_exists() {
        // A registry whose commit checks that the state directory is still there.
        struct Probe<'a> {
            inner: InMemoryRegistry,
            store: &'a Store,
            saw_backup: bool,
        }
        impl ShortcutRegistry for Probe<'_> {
            fn get_keys(&self, a: &ActionId) -> Result<Vec<crate::registry::KeySeq>> {
                self.inner.get_keys(a)
            }
            fn set_keys(&mut self, a: &ActionId, k: &[crate::registry::KeySeq]) -> Result<()> {
                self.inner.set_keys(a, k)
            }
            fn actions_using(&self, key: i32) -> Result<Vec<ActionId>> {
                self.inner.actions_using(key)
            }
            fn commit(&mut self) -> Result<()> {
                self.saw_backup = self.store.path().exists();
                Ok(())
            }
        }
        let dir = tmp("probe");
        let store = Store::new(&dir);
        let mut p = Probe { inner: InMemoryRegistry::default(), store: &store, saw_backup: false };
        install(&mut p, &store, &MAC_BINDINGS, Backend::Mac).unwrap();
        p.saw_backup = false;
        uninstall(&mut p, &store, &MAC_BINDINGS, Backend::Mac).unwrap();
        assert!(p.saw_backup);
        assert!(!dir.exists());
    }

    #[test]
    fn status_counts_unhealthy_bindings_as_not_active() {
        let mut reg = InMemoryRegistry::default();
        for b in &MAC_BINDINGS {
            reg.actions.insert(b.action_id(), vec![seq(b.key())]);
        }
        assert!(status(&reg, &MAC_BINDINGS, Backend::Mac).unwrap());
        reg.unhealthy.insert(MAC_BINDINGS[0].key(), "Accessibility not granted".into());
        assert!(!status(&reg, &MAC_BINDINGS, Backend::Mac).unwrap());
    }
}
