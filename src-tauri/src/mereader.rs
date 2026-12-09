use std::{path::Path, process::Command};

#[cfg(target_os = "macos")]
use std::ffi::OsString;

use serde::Serialize;
#[cfg(any(test, not(target_os = "macos")))]
use url::Url;

use crate::{persistence::Database, portable_memory};

const MEREADER_BUNDLE_ID: &str = "us.mereader.app";
const MEREADER_INSTALL_URL: &str = "https://mereader.us";
#[cfg(target_os = "macos")]
const MEREADER_APPLICATION_PATH: &str = "/Applications/meReader.app";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenInMeReaderResult {
    pub status: String,
    pub reason: Option<String>,
}

pub fn open_discussion(database: &Database, run_id: &str) -> Result<OpenInMeReaderResult, String> {
    let path = portable_memory::discussion_markdown_path(database, run_id)?;
    let path = Path::new(&path);
    if !path.is_file() {
        return Err("The portable collaborative result is no longer available.".to_string());
    }
    if !matches!(
        path.extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| extension.to_ascii_lowercase())
            .as_deref(),
        Some("md" | "markdown")
    ) {
        return Err("Only verified Markdown results can be opened in meReader.".to_string());
    }
    launch_mereader(path)
}

pub fn open_install_website() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let mut command = Command::new("/usr/bin/open");
    #[cfg(target_os = "windows")]
    let mut command = Command::new("explorer.exe");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = Command::new("xdg-open");

    command
        .arg(MEREADER_INSTALL_URL)
        .spawn()
        .map_err(|error| format!("The meReader website could not be opened: {error}"))?;
    Ok(())
}

#[cfg(any(test, not(target_os = "macos")))]
fn handoff_uri(path: &Path) -> Result<String, String> {
    if !path.is_absolute() {
        return Err("The meReader handoff requires an absolute file path.".to_string());
    }
    let file_url = Url::from_file_path(path)
        .map_err(|_| "The Markdown path could not be encoded for meReader.".to_string())?;
    let mut handoff = Url::parse("mereader://open")
        .map_err(|error| format!("The meReader handoff URL is invalid: {error}"))?;
    handoff
        .query_pairs_mut()
        .append_pair("file", file_url.as_str());
    Ok(handoff.into())
}

#[cfg(target_os = "macos")]
fn launch_mereader(path: &Path) -> Result<OpenInMeReaderResult, String> {
    let installed_application = Path::new(MEREADER_APPLICATION_PATH);
    let output = Command::new("/usr/bin/open")
        .args(macos_open_arguments(path, installed_application.is_dir()))
        .output()
        .map_err(|error| format!("meReader could not be launched: {error}"))?;
    if output.status.success() {
        return Ok(opened());
    }
    let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if reason.contains("LSCopyApplicationURLsForBundleIdentifier")
        || reason.contains("Unable to find application")
        || reason.contains("-10814")
    {
        return Ok(not_installed());
    }
    Ok(failed(if reason.is_empty() {
        "macOS could not open the result in meReader.".to_string()
    } else {
        reason
    }))
}

#[cfg(target_os = "macos")]
fn macos_open_arguments(path: &Path, installed_application_available: bool) -> Vec<OsString> {
    let mut arguments = if installed_application_available {
        // Launch Services may know about several development builds with the same
        // bundle identifier. Target the installed app explicitly so the same copy
        // receives every handoff. Passing the Markdown file directly also works
        // with older meReader builds that predate the custom URL protocol.
        vec![
            OsString::from("-a"),
            OsString::from(MEREADER_APPLICATION_PATH),
        ]
    } else {
        vec![OsString::from("-b"), OsString::from(MEREADER_BUNDLE_ID)]
    };
    arguments.push(path.as_os_str().to_os_string());
    arguments
}

#[cfg(target_os = "windows")]
fn launch_mereader(path: &Path) -> Result<OpenInMeReaderResult, String> {
    let registered = Command::new("reg.exe")
        .args(["query", r"HKCR\mereader\shell\open\command"])
        .output()
        .map_err(|error| format!("The meReader registration could not be checked: {error}"))?;
    if !registered.status.success() {
        return Ok(not_installed());
    }
    let uri = handoff_uri(path)?;
    Command::new("explorer.exe")
        .arg(&uri)
        .spawn()
        .map(|_| opened())
        .map_err(|error| format!("meReader could not be launched: {error}"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn launch_mereader(path: &Path) -> Result<OpenInMeReaderResult, String> {
    let uri = handoff_uri(path)?;
    Command::new("xdg-open")
        .arg(&uri)
        .spawn()
        .map(|_| opened())
        .map_err(|error| format!("meReader could not be launched: {error}"))
}

fn opened() -> OpenInMeReaderResult {
    OpenInMeReaderResult {
        status: "opened".to_string(),
        reason: None,
    }
}

fn not_installed() -> OpenInMeReaderResult {
    OpenInMeReaderResult {
        status: "notInstalled".to_string(),
        reason: None,
    }
}

fn failed(reason: String) -> OpenInMeReaderResult {
    OpenInMeReaderResult {
        status: "failed".to_string(),
        reason: Some(reason),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use url::Url;

    use super::{MEREADER_INSTALL_URL, handoff_uri};

    #[cfg(target_os = "macos")]
    use super::macos_open_arguments;

    #[test]
    fn handoff_encodes_a_local_markdown_file_url() {
        #[cfg(unix)]
        let file_path = Path::new("/tmp/Final answer #1 & notes.md");
        #[cfg(windows)]
        let file_path = Path::new(r"C:\Temp\Final answer #1 & notes.md");
        let uri = handoff_uri(file_path).expect("encode meReader handoff");
        let parsed = Url::parse(&uri).expect("parse handoff");
        assert_eq!(parsed.scheme(), "mereader");
        assert_eq!(parsed.host_str(), Some("open"));
        let file = parsed
            .query_pairs()
            .find(|(key, _)| key == "file")
            .map(|(_, value)| value.into_owned())
            .expect("file query");
        #[cfg(unix)]
        assert_eq!(file, "file:///tmp/Final%20answer%20%231%20&%20notes.md");
        #[cfg(windows)]
        assert_eq!(file, "file:///C:/Temp/Final%20answer%20%231%20&%20notes.md");
    }

    #[test]
    fn handoff_rejects_relative_paths() {
        let error = handoff_uri(Path::new("collaborative-result.md"))
            .expect_err("relative path must be rejected");
        assert!(error.contains("absolute"));
    }

    #[test]
    fn installer_fallback_uses_the_public_mereader_website() {
        assert_eq!(MEREADER_INSTALL_URL, "https://mereader.us");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_prefers_the_installed_app_and_opens_the_file_directly() {
        let path = Path::new("/tmp/collaborative-result.md");
        let arguments = macos_open_arguments(path, true);
        assert_eq!(
            arguments,
            [
                "-a",
                "/Applications/meReader.app",
                "/tmp/collaborative-result.md"
            ]
            .map(std::ffi::OsString::from)
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_bundle_fallback_still_opens_the_file_directly() {
        let path = Path::new("/tmp/collaborative-result.md");
        let arguments = macos_open_arguments(path, false);
        assert_eq!(
            arguments,
            ["-b", "us.mereader.app", "/tmp/collaborative-result.md"].map(std::ffi::OsString::from)
        );
    }
}
