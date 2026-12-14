//! Detect OS, desktop and session; decide whether this build supports it.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Platform {
    pub os: String,
    pub desktop: String,
    pub session: String,
    pub kde_version: Option<u32>,
}

impl Platform {
    pub fn detect() -> Self {
        let var = |k: &str| std::env::var(k).unwrap_or_default();
        Self {
            os: std::env::consts::OS.to_string(),
            desktop: var("XDG_CURRENT_DESKTOP"),
            session: var("XDG_SESSION_TYPE"),
            kde_version: var("KDE_SESSION_VERSION").parse().ok(),
        }
    }

    /// Ok if supported, otherwise a user-facing reason.
    pub fn check_supported(&self) -> Result<(), String> {
        if self.os != "linux" {
            return Err(format!("{} is not supported yet (Linux/KDE Plasma 6 only for now).", self.os));
        }
        let is_kde = self.desktop.split(':').any(|d| d.eq_ignore_ascii_case("KDE"));
        if !is_kde {
            let d = if self.desktop.is_empty() { "unknown desktop" } else { &self.desktop };
            return Err(format!("{d} is not supported yet (KDE Plasma 6 only for now)."));
        }
        match self.kde_version {
            Some(v) if v >= 6 => Ok(()),
            Some(v) => Err(format!("KDE Plasma {v} is not supported (Plasma 6 required).")),
            None => Err("Could not detect the KDE Plasma version (KDE_SESSION_VERSION). Run from a Plasma desktop session.".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(os: &str, desk: &str, v: Option<u32>) -> Platform {
        Platform { os: os.into(), desktop: desk.into(), session: "wayland".into(), kde_version: v }
    }

    #[test]
    fn kde6_linux_supported() {
        assert!(p("linux", "KDE", Some(6)).check_supported().is_ok());
    }

    #[test]
    fn rejects_others() {
        assert!(p("linux", "GNOME", None).check_supported().is_err());
        assert!(p("linux", "", None).check_supported().is_err());
        assert!(p("linux", "KDE", Some(5)).check_supported().is_err());
        assert!(p("linux", "KDE", None).check_supported().is_err());
        assert!(p("windows", "", None).check_supported().is_err());
        assert!(p("macos", "", None).check_supported().is_err());
    }
}
