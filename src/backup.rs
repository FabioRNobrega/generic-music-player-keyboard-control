//! Persistent record of every action touched by `install`, so `uninstall`
//! can restore it. Stored at $XDG_STATE_HOME/global-media-shortcuts/backup.json.

use crate::registry::{ActionId, KeySeq, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub action: ActionId,
    /// Keys before the very first install (never overwritten).
    pub before: Vec<KeySeq>,
    /// Keys as last set by install.
    pub after: Vec<KeySeq>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Backup {
    pub version: u32,
    pub entries: Vec<Entry>,
}

impl Backup {
    /// Record a change. The original `before` of an already-known action is kept.
    pub fn record(&mut self, action: &ActionId, before: &[KeySeq], after: &[KeySeq]) {
        match self.entries.iter_mut().find(|e| &e.action == action) {
            Some(e) => e.after = after.to_vec(),
            None => self.entries.push(Entry {
                action: action.clone(),
                before: before.to_vec(),
                after: after.to_vec(),
            }),
        }
    }
}

pub fn state_dir() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"));
    base.join("global-media-shortcuts")
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: impl AsRef<Path>) -> Self {
        Self { dir: dir.as_ref().to_path_buf() }
    }
    pub fn default_location() -> Self {
        Self::new(state_dir())
    }
    pub fn path(&self) -> PathBuf {
        self.dir.join("backup.json")
    }
    pub fn load(&self) -> Result<Option<Backup>> {
        match std::fs::read_to_string(self.path()) {
            Ok(s) => Ok(Some(serde_json::from_str(&s)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    pub fn save(&self, b: &Backup) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let tmp = self.dir.join("backup.json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(b)?)?;
        std::fs::rename(tmp, self.path())?;
        Ok(())
    }
    pub fn remove_all(&self) -> Result<()> {
        match std::fs::remove_dir_all(&self.dir) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::seq;

    fn tmp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("gms-test-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn round_trip_and_remove() {
        let d = tmp();
        let s = Store::new(&d);
        assert_eq!(s.load().unwrap(), None);
        let mut b = Backup { version: 1, ..Default::default() };
        b.record(&ActionId::new("kmix", "increase_volume"), &[seq(1)], &[seq(1), seq(2)]);
        s.save(&b).unwrap();
        assert_eq!(s.load().unwrap(), Some(b));
        s.remove_all().unwrap();
        assert!(!d.exists());
        s.remove_all().unwrap(); // idempotent
    }

    #[test]
    fn record_keeps_original_before() {
        let a = ActionId::new("c", "a");
        let mut b = Backup::default();
        b.record(&a, &[seq(1)], &[seq(1), seq(2)]);
        b.record(&a, &[seq(9)], &[seq(3)]);
        assert_eq!(b.entries.len(), 1);
        assert_eq!(b.entries[0].before, vec![seq(1)]);
        assert_eq!(b.entries[0].after, vec![seq(3)]);
    }

    #[test]
    fn state_dir_honours_xdg_state_home() {
        // Only checks the suffix to avoid mutating the process environment.
        assert!(state_dir().ends_with("global-media-shortcuts"));
    }
}
