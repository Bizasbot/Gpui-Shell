//! Which build of the app is running: its version, the commit it was compiled
//! from and when. The label and tooltip the Dashboard's version badge shows.
//!
//! The commit, the dirty mark and the build date come from environment
//! variables read when the crate is compiled (`GENTLE_SHELL_COMMIT`,
//! `GENTLE_SHELL_DIRTY`, `GENTLE_SHELL_BUILT_AT`); a build that sets none of
//! them is still honest: it shows the version alone.

/// What identifies one build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildInfo {
    pub version: String,
    /// Short hash of the commit it was compiled from.
    pub commit: Option<String>,
    /// The tree had uncommitted changes when it was compiled.
    pub dirty: bool,
    /// ISO 8601 UTC instant (`2026-05-14T09:30:00Z`) it was compiled at.
    pub built_at: Option<String>,
}

impl BuildInfo {
    /// This binary's own build, from what the compiler saw.
    pub fn current() -> Self {
        Self::from_parts(
            env!("CARGO_PKG_VERSION"),
            option_env!("GENTLE_SHELL_COMMIT"),
            option_env!("GENTLE_SHELL_DIRTY"),
            option_env!("GENTLE_SHELL_BUILT_AT"),
        )
    }

    /// Cleans up the raw values: blank ones are absent, the dirty mark is
    /// any of `1`, `true` or `yes`.
    pub fn from_parts(
        version: &str,
        commit: Option<&str>,
        dirty: Option<&str>,
        built_at: Option<&str>,
    ) -> Self {
        let clean = |value: Option<&str>| {
            value
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_string)
        };
        Self {
            version: version.trim().to_string(),
            commit: clean(commit),
            dirty: matches!(
                dirty.map(|d| d.trim().to_ascii_lowercase()).as_deref(),
                Some("1" | "true" | "yes")
            ),
            built_at: clean(built_at),
        }
    }

    /// `v0.1.30 · 2ed03eb` (a `*` marks a build with uncommitted changes);
    /// just `v0.1.30` when the commit is unknown.
    pub fn label(&self) -> String {
        match &self.commit {
            Some(commit) => format!(
                "v{} · {commit}{}",
                self.version,
                if self.dirty { "*" } else { "" }
            ),
            None => format!("v{}", self.version),
        }
    }

    /// The badge's main text: the version of the Gentle Shell the terminal
    /// really runs (`v5.2.1`, what its own banner shows), or this app's when
    /// no session has reported one yet.
    pub fn headline(&self, shell: Option<&str>) -> String {
        match clean_version(shell) {
            Some(shell) => format!("v{shell}"),
            None => format!("app v{}", self.version),
        }
    }

    /// The quiet text beside the headline: this app's own version, only when
    /// the headline is the shell's.
    pub fn aside(&self, shell: Option<&str>) -> Option<String> {
        clean_version(shell).map(|_| format!("app {}", self.version))
    }

    /// The badge's tooltip: the shell, the app, the commit and when it was
    /// compiled.
    pub fn tooltip(&self, shell: Option<&str>) -> String {
        let mut parts = vec![match clean_version(shell) {
            Some(shell) => format!("Gentle Shell v{shell}"),
            None => "Gentle Shell: versión aún sin leer".to_string(),
        }];
        parts.push(format!("app v{}", self.version));
        match &self.commit {
            Some(commit) => parts.push(format!(
                "commit {commit}{}",
                if self.dirty {
                    " (con cambios sin commitear)"
                } else {
                    ""
                }
            )),
            None => parts.push("commit desconocido".to_string()),
        }
        match self.built_at.as_deref().and_then(build_date) {
            Some(date) => parts.push(format!("compilada el {date}")),
            None => parts.push("fecha de compilación desconocida".to_string()),
        }
        parts.join(" · ")
    }

    /// The line under the hero: `● sesión activa · v0.1.30`, or the quiet
    /// `○ sin sesión · v0.1.30` while no agent is shown.
    pub fn session_line(&self, active: bool) -> String {
        let dot = if active { "●" } else { "○" };
        let state = if active {
            "sesión activa"
        } else {
            "sin sesión"
        };
        format!("{dot} {state} · v{}", self.version)
    }
}

/// A reported version without blanks or a leading `v`; none when empty.
fn clean_version(version: Option<&str>) -> Option<&str> {
    let v = version?.trim().trim_start_matches(['v', 'V']);
    (!v.is_empty()).then_some(v)
}

/// `2026-05-14T09:30:00Z` → `14/05/2026 09:30 UTC`; none when it is not an
/// ISO instant with a plausible date and time.
pub fn build_date(iso: &str) -> Option<String> {
    let (date, time) = iso.trim().split_once(['T', ' '])?;
    let mut d = date.split('-');
    let (year, month, day) = (d.next()?, d.next()?, d.next()?);
    if d.next().is_some() || year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return None;
    }
    let (y, mo, da): (u32, u32, u32) = (year.parse().ok()?, month.parse().ok()?, day.parse().ok()?);
    if y == 0 || !(1..=12).contains(&mo) || !(1..=31).contains(&da) {
        return None;
    }
    let mut t = time.trim_end_matches('Z').split(':');
    let (hh, mm) = (t.next()?, t.next()?);
    let (h, m): (u32, u32) = (hh.parse().ok()?, mm.parse().ok()?);
    if hh.len() != 2 || mm.len() < 2 || h > 23 || m > 59 {
        return None;
    }
    Some(format!("{day}/{month}/{year} {hh}:{:02} UTC", m))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(commit: Option<&str>, dirty: Option<&str>, at: Option<&str>) -> BuildInfo {
        BuildInfo::from_parts("0.1.30", commit, dirty, at)
    }

    #[test]
    fn label_names_the_commit_and_marks_a_dirty_tree() {
        assert_eq!(
            info(Some("2ed03eb"), None, None).label(),
            "v0.1.30 · 2ed03eb"
        );
        assert_eq!(
            info(Some("2ed03eb"), Some("1"), None).label(),
            "v0.1.30 · 2ed03eb*"
        );
        assert_eq!(
            info(Some("2ed03eb"), Some("false"), None).label(),
            "v0.1.30 · 2ed03eb"
        );
    }

    #[test]
    fn a_build_without_commit_shows_only_the_version() {
        assert_eq!(info(None, Some("1"), None).label(), "v0.1.30");
        assert_eq!(info(Some("  "), None, None).label(), "v0.1.30");
    }

    #[test]
    fn tooltip_is_spanish_and_says_what_it_does_not_know() {
        let full = info(Some("2ed03eb"), Some("yes"), Some("2026-05-14T09:30:00Z"));
        assert_eq!(
            full.tooltip(Some("5.2.1")),
            "Gentle Shell v5.2.1 · app v0.1.30 · commit 2ed03eb (con cambios sin commitear) · compilada el 14/05/2026 09:30 UTC"
        );
        assert_eq!(
            info(None, None, None).tooltip(None),
            "Gentle Shell: versión aún sin leer · app v0.1.30 · commit desconocido · fecha de compilación desconocida"
        );
    }

    #[test]
    fn the_headline_is_the_shells_version_not_the_apps() {
        let build = info(Some("2ed03eb"), None, None);
        assert_eq!(build.headline(Some("5.2.1")), "v5.2.1");
        assert_eq!(build.headline(Some(" v5.2.1 ")), "v5.2.1");
        assert_eq!(build.aside(Some("5.2.1")).as_deref(), Some("app 0.1.30"));
    }

    #[test]
    fn without_a_shell_version_the_headline_names_the_app() {
        let build = info(None, None, None);
        assert_eq!(build.headline(None), "app v0.1.30");
        assert_eq!(build.headline(Some("  ")), "app v0.1.30");
        assert_eq!(build.aside(None), None);
    }

    #[test]
    fn build_dates_are_read_or_refused() {
        assert_eq!(
            build_date("2026-05-14T09:30:00Z").as_deref(),
            Some("14/05/2026 09:30 UTC")
        );
        assert_eq!(
            build_date("2026-05-14 23:59").as_deref(),
            Some("14/05/2026 23:59 UTC")
        );
        for bad in [
            "",
            "ayer",
            "2026-13-01T10:00:00Z",
            "2026-05-14",
            "2026-05-14T25:00:00Z",
            "26-05-14T10:00Z",
        ] {
            assert_eq!(build_date(bad), None, "{bad}");
        }
    }

    #[test]
    fn session_line_carries_the_plain_version() {
        let build = info(Some("2ed03eb"), None, None);
        assert_eq!(build.session_line(true), "● sesión activa · v0.1.30");
        assert_eq!(build.session_line(false), "○ sin sesión · v0.1.30");
    }
}
