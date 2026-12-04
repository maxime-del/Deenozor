//! Opens Deezer's official web player in a chrome-less browser window.
//!
//! Full tracks are DRM-protected and only Deezer's own player may decode them.
//! Instead of touching the streams, this launches the installed Edge/Chromium
//! in `--app` mode with a dedicated profile, so sign-in and full playback happen
//! on Deezer's site inside an app-style window. Cookies persist between runs.

use std::path::PathBuf;
use std::process::Command;

/// The page a first-time user needs: Deezer's own sign-in.
pub const LOGIN_URL: &str = "https://account.deezer.com/login/";

/// Open a Deezer page in a dedicated app window, or the default browser when no
/// Chromium-based browser is installed.
pub fn open(url: &str) -> Result<(), String> {
    let profile = profile_dir()?;

    if let Some(browser) = find_browser() {
        let mut command = Command::new(browser);
        command
            .arg(format!("--app={url}"))
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg("--window-size=1280,860");

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW: a GUI browser should not flash a console.
            command.creation_flags(0x0800_0000);
        }

        command
            .spawn()
            .map_err(|error| format!("Could not launch the Deezer web player: {error}"))?;
        return Ok(());
    }

    open::that(url).map_err(|error| format!("Could not open Deezer: {error}"))
}

fn profile_dir() -> Result<PathBuf, String> {
    let base = dirs::data_local_dir().unwrap_or_else(std::env::temp_dir);
    let directory = base.join("Deenozor").join("web-profile");
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("Could not create {}: {error}", directory.display()))?;
    Ok(directory)
}

#[cfg(target_os = "windows")]
fn find_browser() -> Option<PathBuf> {
    let mut candidates = Vec::new();

    if let Ok(program_files) = std::env::var("PROGRAMFILES(X86)") {
        let base = PathBuf::from(program_files);
        candidates.push(base.join("Microsoft").join("Edge").join("Application").join("msedge.exe"));
        candidates.push(base.join("Google").join("Chrome").join("Application").join("chrome.exe"));
    }
    if let Ok(program_files) = std::env::var("PROGRAMFILES") {
        let base = PathBuf::from(program_files);
        candidates.push(base.join("Microsoft").join("Edge").join("Application").join("msedge.exe"));
        candidates.push(base.join("Google").join("Chrome").join("Application").join("chrome.exe"));
    }
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let base = PathBuf::from(local_app_data);
        candidates.push(base.join("Microsoft").join("Edge").join("Application").join("msedge.exe"));
        candidates.push(base.join("Google").join("Chrome").join("Application").join("chrome.exe"));
    }

    candidates.into_iter().find(|path| path.is_file())
}

#[cfg(target_os = "macos")]
fn find_browser() -> Option<PathBuf> {
    [
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
        "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
    ]
    .iter()
    .map(PathBuf::from)
    .find(|path| path.is_file())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn find_browser() -> Option<PathBuf> {
    [
        "microsoft-edge",
        "chromium",
        "chromium-browser",
        "google-chrome",
        "google-chrome-stable",
        "brave-browser",
    ]
    .iter()
    .find_map(|name| find_on_path(name))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn find_on_path(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|directory| directory.join(name))
        .find(|path| path.is_file())
}
