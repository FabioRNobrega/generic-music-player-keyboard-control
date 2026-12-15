//! Detect OS, desktop and session; decide whether this build supports it.

/// Oldest supported macOS major version.
pub const MIN_MACOS: u32 = 13;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Platform {
    pub os: String,
    pub desktop: String,
    pub session: String,
    pub kde_version: Option<u32>,
    pub macos_version: Option<(u32, u32)>,
}

impl Platform {
    pub fn detect() -> Self {
        let var = |k: &str| std::env::var(k).unwrap_or_default();
        let os = std::env::consts::OS.to_string();
        let macos_version = if os == "macos" {
            std::process::Command::new("/usr/bin/sw_vers")
                .arg("-productVersion")
                .output()
                .ok()
                .and_then(|o| parse_version(&String::from_utf8_lossy(&o.stdout)))
        } else {
            None
        };
        Self {
            os,
            desktop: var("XDG_CURRENT_DESKTOP"),
            session: var("XDG_SESSION_TYPE"),
            kde_version: var("KDE_SESSION_VERSION").parse().ok(),
            macos_version,
        }
    }

    /// Ok if supported, otherwise a user-facing reason.
    pub fn check_supported(&self) -> Result<(), String> {
        match self.os.as_str() {
            "macos" => match self.macos_version {
                Some((major, _)) if major >= MIN_MACOS => Ok(()),
                Some((major, minor)) => Err(format!("macOS {major}.{minor} is not supported (macOS {MIN_MACOS} or later required).")),
                None => Err("Could not detect the macOS version (sw_vers).".into()),
            },
            "linux" => self.check_linux(),
            os => Err(format!("{os} is not supported yet (Linux/KDE Plasma 6 and macOS {MIN_MACOS}+ only for now).")),
        }
    }

    fn check_linux(&self) -> Result<(), String> {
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

/// "27.2.1" -> (27, 2); "13" -> (13, 0).
pub fn parse_version(s: &str) -> Option<(u32, u32)> {
    let mut it = s.trim().split('.');
    let major = it.next()?.parse().ok()?;
    let minor = it.next().map_or(Some(0), |m| m.parse().ok())?;
    Some((major, minor))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(os: &str, desk: &str, v: Option<u32>) -> Platform {
        Platform { os: os.into(), desktop: desk.into(), session: "wayland".into(), kde_version: v, macos_version: None }
    }

    fn mac(v: Option<(u32, u32)>) -> Platform {
        Platform { macos_version: v, ..p("macos", "", None) }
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
    }

    #[test]
    fn macos_version_gate() {
        assert!(mac(Some((27, 2))).check_supported().is_ok());
        assert!(mac(Some((13, 0))).check_supported().is_ok());
        assert!(mac(Some((12, 7))).check_supported().is_err());
        assert!(mac(None).check_supported().is_err());
    }

    #[test]
    fn parses_versions() {
        assert_eq!(parse_version("27.2.1\n"), Some((27, 2)));
        assert_eq!(parse_version("13"), Some((13, 0)));
        assert_eq!(parse_version("x.1"), None);
        assert_eq!(parse_version(""), None);
    }
}
