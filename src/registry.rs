//! Abstraction over the desktop's global-shortcut service.
//! High-level code (planner, CLI) depends only on this trait.

use serde::{Deserialize, Serialize};
use std::error::Error;

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// One key sequence as stored by the shortcut service: up to 4 key
/// combinations, padded with zeros (KDE's `(ai)` encoding).
pub type KeySeq = Vec<i32>;

/// A desktop action identified by its component and action names.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ActionId {
    pub component: String,
    pub action: String,
}

impl ActionId {
    pub fn new(component: &str, action: &str) -> Self {
        Self { component: component.into(), action: action.into() }
    }
}

impl std::fmt::Display for ActionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.component, self.action)
    }
}

pub trait ShortcutRegistry {
    /// Current key sequences bound to an action (empty if none).
    fn get_keys(&self, action: &ActionId) -> Result<Vec<KeySeq>>;
    /// Replace the key sequences bound to an action.
    fn set_keys(&mut self, action: &ActionId, keys: &[KeySeq]) -> Result<()>;
    /// Every action currently using `key` (a single combination).
    fn actions_using(&self, key: i32) -> Result<Vec<ActionId>>;
}

/// Normalise a sequence to the 4-slot zero-padded form.
pub fn seq(key: i32) -> KeySeq {
    vec![key, 0, 0, 0]
}

/// True if `s` is exactly the single combination `key`.
pub fn is_single(s: &KeySeq, key: i32) -> bool {
    s.first() == Some(&key) && s.iter().skip(1).all(|k| *k == 0)
}

#[cfg(test)]
pub mod fake {
    use super::*;
    use std::collections::BTreeMap;

    /// In-memory registry for unit tests.
    #[derive(Default, Clone, Debug)]
    pub struct InMemoryRegistry {
        pub actions: BTreeMap<ActionId, Vec<KeySeq>>,
    }

    impl InMemoryRegistry {
        pub fn with(mut self, c: &str, a: &str, keys: &[i32]) -> Self {
            self.actions.insert(ActionId::new(c, a), keys.iter().map(|k| seq(*k)).collect());
            self
        }
    }

    impl ShortcutRegistry for InMemoryRegistry {
        fn get_keys(&self, action: &ActionId) -> Result<Vec<KeySeq>> {
            Ok(self.actions.get(action).cloned().unwrap_or_default())
        }
        fn set_keys(&mut self, action: &ActionId, keys: &[KeySeq]) -> Result<()> {
            self.actions.insert(action.clone(), keys.to_vec());
            Ok(())
        }
        fn actions_using(&self, key: i32) -> Result<Vec<ActionId>> {
            Ok(self
                .actions
                .iter()
                .filter(|(_, ks)| ks.iter().any(|s| s.contains(&key)))
                .map(|(a, _)| a.clone())
                .collect())
        }
    }
}
