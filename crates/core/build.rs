//! Tells the crate which build it is: the short commit hash, whether the tree
//! had uncommitted changes and when it was compiled, as the
//! `GENTLE_SHELL_COMMIT`, `GENTLE_SHELL_DIRTY` and `GENTLE_SHELL_BUILT_AT`
//! variables `src/build_info.rs` reads for the Dashboard's version badge.
//!
//! Best effort: without git (a source tarball, no `git` on the PATH) the
//! commit and the dirty mark are simply left out and the badge shows the
//! version alone. A value already set in the environment (a CI that knows
//! better) is kept as it is. This script never fails the build.

use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const COMMIT: &str = "GENTLE_SHELL_COMMIT";
const DIRTY: &str = "GENTLE_SHELL_DIRTY";
const BUILT_AT: &str = "GENTLE_SHELL_BUILT_AT";

fn main() {
    for name in [COMMIT, DIRTY, BUILT_AT] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    watch_git();
    println!("cargo:rerun-if-changed=src");

    let preset = |name: &str| std::env::var(name).ok().filter(|v| !v.trim().is_empty());

    if let Some(commit) = preset(COMMIT).or_else(commit) {
        println!("cargo:rustc-env={COMMIT}={}", commit.trim());
    }
    if let Some(dirty) = preset(DIRTY).or_else(dirty) {
        println!("cargo:rustc-env={DIRTY}={}", dirty.trim());
    }
    if let Some(built_at) = preset(BUILT_AT).or_else(built_at) {
        println!("cargo:rustc-env={BUILT_AT}={}", built_at.trim());
    }
}

/// Runs git in this crate's folder; `None` when it is missing, fails or
/// prints nothing.
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8(out.stdout).ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// Re-runs the script when the checked-out commit moves (`HEAD`, the branch
/// it points at). The index is not watched: git rewrites it on every
/// `status`, which would rebuild the crate for nothing. Silent without git.
fn watch_git() {
    let Some(head) = git(&["rev-parse", "--git-path", "HEAD"]) else {
        return;
    };
    println!("cargo:rerun-if-changed={head}");
    if let Some(reference) = std::fs::read_to_string(&head)
        .ok()
        .and_then(|text| text.trim().strip_prefix("ref: ").map(str::to_string))
        && let Some(path) = git(&["rev-parse", "--git-path", &reference])
    {
        println!("cargo:rerun-if-changed={path}");
    }
}

fn commit() -> Option<String> {
    git(&["rev-parse", "--short=7", "HEAD"])
}

/// `1` when tracked files have uncommitted changes, `0` when clean; `None`
/// when git cannot say. Untracked files do not count.
fn dirty() -> Option<String> {
    git(&["rev-parse", "--git-dir"])?;
    let out = Command::new("git")
        .args(["status", "--porcelain", "--untracked-files=no"])
        .output()
        .ok()?;
    out.status.success().then(|| {
        if out.stdout.iter().all(u8::is_ascii_whitespace) {
            "0"
        } else {
            "1"
        }
        .to_string()
    })
}

/// Now, as `2026-05-14T09:30:00Z` (UTC); `SOURCE_DATE_EPOCH` makes it
/// reproducible.
fn built_at() -> Option<String> {
    let secs = std::env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .ok()
                .map(|d| d.as_secs())
        })?;
    Some(iso_utc(secs))
}

/// Unix seconds as an ISO 8601 UTC instant (days since the epoch turned into
/// a civil date, Howard Hinnant's algorithm).
fn iso_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rest = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}
