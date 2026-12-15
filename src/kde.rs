#![cfg(target_os = "linux")]
//! KDE Plasma 6 backend: talks to `org.kde.kglobalaccel` on the session bus.
//! All KDE/D-Bus-specific code lives here.

use crate::registry::{ActionId, KeySeq, Result, ShortcutRegistry};
use zbus::blocking::{Connection, Proxy};

type ShortcutInfo = (String, String, String, String, String, String, Vec<i32>, Vec<i32>);

pub struct KdeRegistry {
    proxy: Proxy<'static>,
}

impl KdeRegistry {
    pub fn connect() -> Result<Self> {
        let conn = Connection::session()?;
        let proxy = Proxy::new(&conn, "org.kde.kglobalaccel", "/kglobalaccel", "org.kde.KGlobalAccel")?;
        Ok(Self { proxy })
    }

    fn id(a: &ActionId) -> Vec<&str> {
        // kglobalaccel action id: [componentUnique, actionUnique, componentFriendly, actionFriendly]
        vec![a.component.as_str(), a.action.as_str(), "", ""]
    }
}

impl ShortcutRegistry for KdeRegistry {
    fn get_keys(&self, action: &ActionId) -> Result<Vec<KeySeq>> {
        let keys: Vec<(Vec<i32>,)> = self.proxy.call("shortcutKeys", &(Self::id(action),))?;
        Ok(keys.into_iter().map(|(s,)| s).collect())
    }

    fn set_keys(&mut self, action: &ActionId, keys: &[KeySeq]) -> Result<()> {
        let keys: Vec<(Vec<i32>,)> = keys.iter().map(|s| (s.clone(),)).collect();
        self.proxy.call::<_, _, ()>("setForeignShortcutKeys", &(Self::id(action), keys))?;
        Ok(())
    }

    fn actions_using(&self, key: i32) -> Result<Vec<ActionId>> {
        let infos: Vec<ShortcutInfo> = self.proxy.call("getGlobalShortcutsByKey", &(key,))?;
        Ok(infos.into_iter().map(|i| ActionId { component: i.2, action: i.0 }).collect())
    }
}
