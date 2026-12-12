//! Update checks and one-click updates.
//!
//! - Checking asks GitHub for the latest release, about once a day. Nothing about the user is sent.
//! - Updates are never announced with a popup: the menus simply show an "Update to vX.Y.Z" item.
//! - Downloads use the system's own `curl` (built into Windows 10+, macOS and most Linux systems), so
//!   Wristless needs no networking code of its own, and every download is checked against the
//!   SHA-256 fingerprint GitHub publishes for it before anything is run.

use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

const LATEST: &str = "https://api.github.com/repos/Urepthor/wristless/releases/latest";

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    /// e.g. "0.3.0"
    pub version: String,
    /// The release page on GitHub ("What's new").
    pub page: String,
    /// The file to download for this installation, if it can update itself.
    pub asset: Option<Asset>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Asset {
    pub url: String,
    pub size: u64,
    /// "sha256:…" as published by GitHub.
    pub digest: Option<String>,
}

/// What the menus show.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Status {
    #[default]
    Unknown,
    UpToDate,
    Available(Release),
    Installing(Release),
    Failed(Release, String),
}

/// How this copy of Wristless was installed, which decides how it can update itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// Windows, installed with Wristless-Setup.exe: run the new installer silently.
    WindowsInstaller,
    /// A single self-contained file we can swap for the new one: the Windows portable exe or an AppImage.
    SelfReplace,
    /// macOS app or Linux package: open the download page.
    Manual,
}

pub fn current_version() -> String {
    // Lets the update flow be tried out without publishing a release.
    std::env::var("WRISTLESS_PRETEND_VERSION").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string())
}

/// "0.10.1" > "0.9.3". Missing or non-numeric parts count as 0.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let parse = |v: &str| -> Vec<u64> { v.trim().trim_start_matches('v').split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    let (a, b) = (parse(candidate), parse(current));
    (0..a.len().max(b.len()))
        .map(|i| (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0)))
        .find(|(x, y)| x != y)
        .is_some_and(|(x, y)| x > y)
}

pub fn kind() -> Kind {
    let Ok(exe) = std::env::current_exe() else { return Kind::Manual };
    if cfg!(windows) {
        let installed = dirs::data_local_dir().is_some_and(|d| exe.starts_with(d.join("Programs").join("Wristless")));
        if installed { Kind::WindowsInstaller } else { Kind::SelfReplace }
    } else if std::env::var_os("APPIMAGE").is_some() {
        Kind::SelfReplace
    } else {
        Kind::Manual
    }
}

/// The files to download, best first. On an ARM PC that's the ARM build, even when this copy is the
/// x64 build running under emulation; the x64 build is the fallback (ARM PCs can run it too).
fn asset_names(kind: Kind, arm: bool) -> &'static [&'static str] {
    match kind {
        Kind::WindowsInstaller if arm => &["Wristless-Setup-arm64.exe", "Wristless-Setup.exe"],
        Kind::WindowsInstaller => &["Wristless-Setup.exe"],
        Kind::SelfReplace if cfg!(windows) && arm => &["Wristless-Portable-arm64.exe", "Wristless-Portable.exe"],
        Kind::SelfReplace if cfg!(windows) => &["Wristless-Portable.exe"],
        Kind::SelfReplace => &["Wristless-x86_64.AppImage"],
        Kind::Manual => &[],
    }
}

/// Whether this is a Windows PC with an ARM processor.
#[cfg(windows)]
fn arm_pc() -> bool {
    use windows_sys::Win32::System::SystemInformation::IMAGE_FILE_MACHINE_ARM64;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};
    let (mut process, mut native) = (0, 0);
    // SAFETY: plain out-parameters; the pseudo-handle of this process needs no closing.
    unsafe { IsWow64Process2(GetCurrentProcess(), &mut process, &mut native) != 0 && native == IMAGE_FILE_MACHINE_ARM64 }
}

#[cfg(not(windows))]
fn arm_pc() -> bool {
    false
}

fn curl() -> Command {
    let mut cmd = Command::new("curl");
    cmd.args(["--fail", "--silent", "--show-error", "--location", "--proto", "=https", "--retry", "2"]);
    cmd.args(["--user-agent", &format!("Wristless/{}", env!("CARGO_PKG_VERSION"))]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashing up
    }
    cmd
}

/// Ask GitHub for the latest release. Blocking: call from a background thread.
pub fn check() -> Result<Status, String> {
    let out = curl()
        .args(["--max-time", "20", "--header", "Accept: application/vnd.github+json", LATEST])
        .output()
        .map_err(|e| format!("couldn't run curl: {e}"))?;
    if !out.status.success() {
        return Err(format!("couldn't reach GitHub ({})", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("unexpected answer from GitHub: {e}"))?;
    let release = parse_release(&json, asset_names(kind(), arm_pc()))?;
    Ok(if is_newer(&release.version, &current_version()) { Status::Available(release) } else { Status::UpToDate })
}

fn parse_release(json: &serde_json::Value, names: &[&str]) -> Result<Release, String> {
    let tag = json["tag_name"].as_str().ok_or("no version in GitHub's answer")?;
    let page = json["html_url"].as_str().unwrap_or("https://github.com/Urepthor/wristless/releases/latest").to_string();
    let assets = json["assets"].as_array();
    let asset = names.iter().find_map(|&name| {
        assets?.iter().find(|a| a["name"] == name).map(|a| Asset {
            url: a["browser_download_url"].as_str().unwrap_or_default().to_string(),
            size: a["size"].as_u64().unwrap_or(0),
            digest: a["digest"].as_str().map(str::to_string),
        })
    });
    Ok(Release { version: tag.trim_start_matches('v').to_string(), page, asset })
}

fn download(asset: &Asset, to: &Path) -> Result<(), String> {
    let _ = std::fs::remove_file(to);
    let out =
        curl().args(["--max-time", "900", "--output"]).arg(to).arg(&asset.url).output().map_err(|e| format!("couldn't run curl: {e}"))?;
    if !out.status.success() {
        return Err(format!("download failed ({})", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let data = std::fs::read(to).map_err(|e| format!("couldn't read the download: {e}"))?;
    if asset.size > 0 && data.len() as u64 != asset.size {
        let _ = std::fs::remove_file(to);
        return Err("the download is incomplete".into());
    }
    if let Some(expected) = asset.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")) {
        let actual: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
        if !actual.eq_ignore_ascii_case(expected) {
            let _ = std::fs::remove_file(to);
            return Err("the download didn't match GitHub's fingerprint, so it wasn't installed".into());
        }
    }
    Ok(())
}

/// Download and start installing `release`. On success the caller should quit right away: the new
/// version is already starting (or, for manual installs, the download page is open).
pub fn install(release: &Release) -> Result<Outcome, String> {
    let kind = kind();
    let Some(asset) = release.asset.as_ref().filter(|_| kind != Kind::Manual) else {
        crate::util::open_path(&release.page);
        return Ok(Outcome::OpenedPage);
    };
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    match kind {
        Kind::WindowsInstaller => {
            let setup = std::env::temp_dir().join(format!("Wristless-Setup-{}.exe", release.version));
            download(asset, &setup)?;
            // The installer closes this copy, installs over it and starts the new version.
            crate::util::release_clock_lock();
            Command::new(&setup)
                .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS"])
                .spawn()
                .map_err(|e| format!("couldn't start the installer: {e}"))?;
            Ok(Outcome::Restarting)
        }
        _ => {
            // Replace the running file: download next to it, move the old one aside, put the new one in place.
            let target = std::env::var_os("APPIMAGE").map(PathBuf::from).unwrap_or(exe);
            let new = target.with_extension("new");
            let old = old_copy(&target);
            download(asset, &new).map_err(|e| {
                if e.contains("Permission") || e.contains("denied") {
                    format!("{e}; no permission to update the folder Wristless is in")
                } else {
                    e
                }
            })?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755));
            }
            let _ = std::fs::remove_file(&old);
            std::fs::rename(&target, &old).map_err(|e| format!("couldn't move the old version aside: {e}"))?;
            if let Err(e) = std::fs::rename(&new, &target) {
                let _ = std::fs::rename(&old, &target); // put the old version back
                return Err(format!("couldn't put the new version in place: {e}"));
            }
            // Hand over the single-instance lock, and flag the restart with an environment variable
            // (any version, old or new, starts normally with it).
            crate::util::release_clock_lock();
            Command::new(&target).env("WRISTLESS_AFTER_UPDATE", "1").spawn().map_err(|e| format!("couldn't start the new version: {e}"))?;
            Ok(Outcome::Restarting)
        }
    }
}

pub enum Outcome {
    Restarting,
    OpenedPage,
}

fn old_copy(target: &Path) -> PathBuf {
    target.with_extension("old")
}

/// After a self-replacing update, remove the previous version's file.
pub fn clean_up_old_version() {
    if let Ok(exe) = std::env::current_exe() {
        let target = std::env::var_os("APPIMAGE").map(PathBuf::from).unwrap_or(exe);
        let _ = std::fs::remove_file(old_copy(&target));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison() {
        assert!(is_newer("0.3.0", "0.2.0"));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(is_newer("1.0", "0.99.99"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.2.0", "0.3.0"));
        assert!(!is_newer("0.2", "0.2.0"));
    }

    #[test]
    fn picks_the_right_file() {
        let json: serde_json::Value = serde_json::from_str(
            r#"{"tag_name":"v0.3.0","html_url":"https://example/r","assets":[
                {"name":"Wristless-Setup.exe","size":10,"browser_download_url":"https://example/setup","digest":"sha256:ab"},
                {"name":"Wristless-Portable.exe","size":20,"browser_download_url":"https://example/portable"}]}"#,
        )
        .unwrap();
        let r = parse_release(&json, asset_names(Kind::WindowsInstaller, false)).unwrap();
        assert_eq!(r.version, "0.3.0");
        assert_eq!(r.asset.as_ref().unwrap().url, "https://example/setup");
        assert_eq!(r.asset.unwrap().digest.as_deref(), Some("sha256:ab"));
        assert!(parse_release(&json, asset_names(Kind::Manual, false)).unwrap().asset.is_none());
        // A release without ARM builds: ARM PCs get the x64 one.
        let r = parse_release(&json, asset_names(Kind::WindowsInstaller, true)).unwrap();
        assert_eq!(r.asset.unwrap().url, "https://example/setup");
    }

    #[test]
    fn arm_pcs_get_the_arm_build() {
        let json: serde_json::Value = serde_json::from_str(
            r#"{"tag_name":"v0.9.0","assets":[
                {"name":"Wristless-Setup.exe","size":10,"browser_download_url":"https://example/setup"},
                {"name":"Wristless-Setup-arm64.exe","size":10,"browser_download_url":"https://example/setup-arm64"}]}"#,
        )
        .unwrap();
        let arm = parse_release(&json, asset_names(Kind::WindowsInstaller, true)).unwrap();
        assert_eq!(arm.asset.unwrap().url, "https://example/setup-arm64");
        let x64 = parse_release(&json, asset_names(Kind::WindowsInstaller, false)).unwrap();
        assert_eq!(x64.asset.unwrap().url, "https://example/setup");
    }
}

#[cfg(test)]
mod network {
    use super::*;

    /// `cargo test -- --ignored rejects_tampered` (downloads a release file from GitHub).
    #[test]
    #[ignore]
    fn rejects_tampered_downloads() {
        let url = "https://github.com/Urepthor/wristless/releases/download/v0.2.0/wristless_amd64.deb";
        let to = std::env::temp_dir().join("wristless-tamper-test.bin");
        let bad = Asset { url: url.into(), size: 0, digest: Some(format!("sha256:{}", "0".repeat(64))) };
        let err = download(&bad, &to).unwrap_err();
        assert!(err.contains("fingerprint"), "{err}");
        assert!(!to.exists(), "a rejected download must be deleted");
        let wrong_size = Asset { url: url.into(), size: 123, digest: None };
        assert!(download(&wrong_size, &to).unwrap_err().contains("incomplete"));
    }
}
