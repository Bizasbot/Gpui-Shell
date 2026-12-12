//! Finding and sharing the app's own installer.
//!
//! `Copy installer` (command palette) locates a built installer next to the
//! running app or in the app's data folder, copies the file itself to the
//! system clipboard (so a paste into Explorer writes the installer), and
//! falls back to copying the path as text so the user can still find it.
//!
//! Installer discovery, in order:
//! - beside the running executable (a portable layout),
//! - `target/installer` for a development build (the Inno Setup output dir),
//! - `<data dir>/gentle-shell-gpui/installers` (the shareable folder the
//!   packaging step and a future release flow copy the installer into).

use std::path::{Path, PathBuf};

use crate::shared::data_dir;

pub const INSTALLER_DIR_NAME: &str = "installers";

/// Name patterns to match, most specific first, for this platform.
fn patterns() -> Option<Vec<String>> {
    match std::env::consts::OS {
        "windows" => Some(vec![
            "gentle-shell-gpui-*-setup.exe".to_string(),
            "gentle-shell-gpui-*.exe".to_string(),
        ]),
        "macos" => Some(vec!["gentle-shell-gpui-*.dmg".to_string()]),
        "linux" => {
            let arch = if cfg!(target_arch = "x86_64") {
                "x86_64"
            } else {
                "aarch64"
            };
            Some(vec![
                format!("gentle-shell-gpui-*-{arch}*.appimage"),
                format!("gentle-shell-gpui-*-{arch}*.deb"),
                "gentle-shell-gpui-*-{arch}*.tar.*".to_string(),
            ])
        }
        _ => None,
    }
}

/// Case-insensitive glob match with a single `*` wildcard between literal
/// bookends; enough for the installer names this shares.
fn match_name_ok(file_name: &str, pattern: &str) -> bool {
    let file_name = file_name.to_lowercase();
    let pattern = pattern.to_lowercase();
    match pattern.split_once('*') {
        None => file_name == pattern,
        Some((head, tail)) => {
            file_name.starts_with(head)
                && file_name.ends_with(tail)
                && file_name.len() >= head.len() + tail.len()
        }
    }
}

/// The best installer file for this platform in one directory.
fn best_in(dir: &Path, patterns: &[String]) -> Option<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    for pattern in patterns {
        if let Some(hit) = files.iter().find(|p| {
            p.file_name()
                .is_some_and(|name| match_name_ok(&name.to_string_lossy(), pattern))
        }) {
            return Some(hit.clone());
        }
    }
    None
}

/// Locate the installer to share, in the discovery order documented above.
pub fn find() -> Option<PathBuf> {
    let patterns = patterns()?;
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    if let Some(hit) = best_in(&exe_dir, &patterns) {
        return Some(hit);
    }
    // A development build lives in `target/<profile>/`; the Inno Setup output
    // directory defaults to `target/installer` beside it.
    let target = exe_dir.join("target").join("installer");
    if let Some(hit) = best_in(&target, &patterns) {
        return Some(hit);
    }
    best_in(&data_dir::app()?.join(INSTALLER_DIR_NAME), &patterns)
}

/// Copy a file to the system clipboard so a paste in Explorer puts the
/// installer itself there. Windows only: PowerShell's `Set-Clipboard`. Other
/// platforms return an error and the caller falls back to the path as text.
#[cfg(windows)]
pub fn copy_file(file: &Path) -> Result<(), String> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    use std::os::windows::process::CommandExt as _;
    let quoted = format!("'{}'", file.to_string_lossy().replace('\'', "''"));
    let script = format!("Set-Clipboard -LiteralPath {quoted}");
    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("PowerShell could not run: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "Set-Clipboard failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

#[cfg(not(windows))]
pub fn copy_file(file: &Path) -> Result<(), String> {
    let _ = file;
    Err("Copying a file to the clipboard is not wired up on this platform yet.".to_string())
}

/// The success message once the file reached the clipboard.
pub fn copied_message(file: &Path) -> String {
    format!(
        "Installer copied to the clipboard: {}",
        file.file_name().unwrap_or_default().to_string_lossy()
    )
}
