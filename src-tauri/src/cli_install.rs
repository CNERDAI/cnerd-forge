use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{application_contract::CliInstallStatus, persistence::Database};

const INSTALL_ID: &str = "com.cnerd.agentcenter.cli";
const MARKER_NAME: &str = "cnerd.cnerd-install.json";

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InstallMarker {
    install_id: String,
    version: String,
    sha256: String,
}

pub fn status(app: &tauri::AppHandle, db: &Database) -> Result<CliInstallStatus, String> {
    status_with_source(db, &bundled_cli_path(app)?)
}

fn status_with_source(db: &Database, bundled_source: &Path) -> Result<CliInstallStatus, String> {
    if !bundled_source.is_file() {
        return Err("The bundled CNERD CLI is missing from this application build.".to_string());
    }
    let Some(stored) = db.cli_install_path()? else {
        return Ok(CliInstallStatus {
            bundled_version: env!("CARGO_PKG_VERSION").to_string(),
            installed_path: None,
            installed_version: None,
            state: "not_installed".to_string(),
            path_on_path: false,
            path_guidance: None,
        });
    };
    let directory = PathBuf::from(&stored);
    let destination = destination_path(&directory);
    let marker = read_marker(&directory).ok();
    let valid = marker.as_ref().is_some_and(|marker| {
        marker.install_id == INSTALL_ID
            && destination.is_file()
            && file_hash(&destination).ok().as_deref() == Some(marker.sha256.as_str())
    });
    let path_on_path = directory_on_path(&directory);
    let state = if valid {
        if marker
            .as_ref()
            .is_some_and(|marker| marker.version == env!("CARGO_PKG_VERSION"))
        {
            "installed"
        } else {
            "update_available"
        }
    } else {
        "missing_or_changed"
    };
    Ok(CliInstallStatus {
        bundled_version: env!("CARGO_PKG_VERSION").to_string(),
        installed_path: Some(destination.to_string_lossy().to_string()),
        installed_version: marker.filter(|_| valid).map(|marker| marker.version),
        state: state.to_string(),
        path_on_path,
        path_guidance: (!path_on_path).then(|| path_guidance(&directory)),
    })
}

pub fn install(
    app: &tauri::AppHandle,
    db: &Database,
    directory: &Path,
) -> Result<CliInstallStatus, String> {
    let source = bundled_cli_path(app)?;
    install_from_source(db, &source, directory)
}

fn install_from_source(
    db: &Database,
    source: &Path,
    directory: &Path,
) -> Result<CliInstallStatus, String> {
    if !directory.is_dir() {
        return Err(
            "Choose an existing directory where the `cnerd` command should be installed."
                .to_string(),
        );
    }
    let directory = fs::canonicalize(directory)
        .map_err(|error| format!("The CLI destination could not be resolved: {error}"))?;
    let destination = destination_path(&directory);
    let marker_path = directory.join(MARKER_NAME);
    if destination.exists() && !owned_install_matches(&directory, &destination)? {
        return Err(format!(
            "{} already exists and is not a verified CNERD installation. Nothing was overwritten.",
            destination.display()
        ));
    }
    if marker_path.exists() && read_marker(&directory)?.install_id != INSTALL_ID {
        return Err(format!(
            "{} is not a CNERD CLI identity marker. Nothing was overwritten.",
            marker_path.display()
        ));
    }
    let source_hash = file_hash(&source)?;
    let transaction_id = Uuid::new_v4();
    let temporary = directory.join(format!(".cnerd-installing-{transaction_id}"));
    let temporary_marker = directory.join(format!(".cnerd-marker-{transaction_id}"));
    let binary_backup = directory.join(format!(".cnerd-binary-backup-{transaction_id}"));
    let marker_backup = directory.join(format!(".cnerd-marker-backup-{transaction_id}"));
    fs::copy(&source, &temporary)
        .map_err(|error| format!("The bundled CLI could not be copied: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&temporary, fs::Permissions::from_mode(0o755))
            .map_err(|error| format!("The installed CLI could not be made executable: {error}"))?;
    }
    if file_hash(&temporary)? != source_hash {
        let _ = fs::remove_file(&temporary);
        return Err("The copied CLI did not match the bundled binary.".to_string());
    }
    let marker = InstallMarker {
        install_id: INSTALL_ID.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        sha256: source_hash.clone(),
    };
    let marker_bytes = serde_json::to_vec_pretty(&marker)
        .map_err(|error| format!("The CLI identity marker could not be encoded: {error}"))?;
    fs::write(&temporary_marker, marker_bytes)
        .map_err(|error| format!("The CLI identity marker could not be staged: {error}"))?;

    let had_binary = destination.exists();
    let had_marker = marker_path.exists();
    if had_binary {
        fs::rename(&destination, &binary_backup)
            .map_err(|error| format!("The previous verified CLI could not be staged: {error}"))?;
    }
    if had_marker && let Err(error) = fs::rename(&marker_path, &marker_backup) {
        if had_binary {
            let _ = fs::rename(&binary_backup, &destination);
        }
        let _ = fs::remove_file(&temporary);
        let _ = fs::remove_file(&temporary_marker);
        return Err(format!(
            "The previous CNERD identity marker could not be staged: {error}"
        ));
    }
    let install_result = fs::rename(&temporary, &destination)
        .map_err(|error| format!("The CLI could not be installed atomically: {error}"))
        .and_then(|_| {
            fs::rename(&temporary_marker, &marker_path)
                .map_err(|error| format!("The CLI identity marker could not be installed: {error}"))
        });
    if let Err(error) = install_result {
        if file_hash(&destination).ok().as_deref() == Some(source_hash.as_str()) {
            let _ = fs::remove_file(&destination);
        }
        let _ = fs::remove_file(&marker_path);
        if had_binary {
            let _ = fs::rename(&binary_backup, &destination);
        }
        if had_marker {
            let _ = fs::rename(&marker_backup, &marker_path);
        }
        let _ = fs::remove_file(&temporary);
        let _ = fs::remove_file(&temporary_marker);
        return Err(error);
    }
    if let Err(error) = db.set_cli_install_path(Some(&directory.to_string_lossy())) {
        if file_hash(&destination).ok().as_deref() == Some(source_hash.as_str()) {
            let _ = fs::remove_file(&destination);
        }
        let _ = fs::remove_file(&marker_path);
        if had_binary {
            let _ = fs::rename(&binary_backup, &destination);
        }
        if had_marker {
            let _ = fs::rename(&marker_backup, &marker_path);
        }
        return Err(error);
    }
    if had_binary {
        let _ = fs::remove_file(&binary_backup);
    }
    if had_marker {
        let _ = fs::remove_file(&marker_backup);
    }
    status_with_source(db, source)
}

pub fn remove(app: &tauri::AppHandle, db: &Database) -> Result<CliInstallStatus, String> {
    let source = bundled_cli_path(app)?;
    remove_with_source(db, &source)
}

fn remove_with_source(db: &Database, bundled_source: &Path) -> Result<CliInstallStatus, String> {
    let stored = db
        .cli_install_path()?
        .ok_or_else(|| "The CNERD CLI is not installed.".to_string())?;
    let directory = PathBuf::from(stored);
    let destination = destination_path(&directory);
    if !owned_install_matches(&directory, &destination)? {
        return Err(
            "The installed file no longer matches CNERD's identity marker. Nothing was removed."
                .to_string(),
        );
    }
    let marker_path = directory.join(MARKER_NAME);
    let transaction_id = Uuid::new_v4();
    let binary_backup = directory.join(format!(".cnerd-removing-binary-{transaction_id}"));
    let marker_backup = directory.join(format!(".cnerd-removing-marker-{transaction_id}"));
    fs::rename(&destination, &binary_backup)
        .map_err(|error| format!("The installed CLI could not be staged for removal: {error}"))?;
    if let Err(error) = fs::rename(&marker_path, &marker_backup) {
        let _ = fs::rename(&binary_backup, &destination);
        return Err(format!(
            "The CLI identity marker could not be staged for removal: {error}"
        ));
    }
    if let Err(error) = db.set_cli_install_path(None) {
        let _ = fs::rename(&binary_backup, &destination);
        let _ = fs::rename(&marker_backup, &marker_path);
        return Err(error);
    }
    let _ = fs::remove_file(&binary_backup);
    let _ = fs::remove_file(&marker_backup);
    status_with_source(db, bundled_source)
}

fn bundled_cli_path(_app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let current = std::env::current_exe()
        .map_err(|error| format!("The application executable could not be located: {error}"))?;
    let packaged = current
        .parent()
        .map(|parent| destination_path(parent))
        .filter(|path| path.is_file());
    if let Some(path) = packaged {
        return Ok(path);
    }
    if let Some(path) = development_cli_path().filter(|path| path.is_file()) {
        return Ok(path);
    }
    Err("The bundled CNERD CLI is missing from this application build.".to_string())
}

fn development_cli_path() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    {
        Some(destination_path(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("target")
                .join("debug"),
        ))
    }
    #[cfg(not(debug_assertions))]
    {
        None
    }
}

fn owned_install_matches(directory: &Path, destination: &Path) -> Result<bool, String> {
    if !destination.is_file() {
        return Ok(false);
    }
    let marker = match read_marker(directory) {
        Ok(marker) => marker,
        Err(_) => return Ok(false),
    };
    Ok(marker.install_id == INSTALL_ID && file_hash(destination)? == marker.sha256)
}

fn read_marker(directory: &Path) -> Result<InstallMarker, String> {
    let bytes = fs::read(directory.join(MARKER_NAME))
        .map_err(|_| "The CNERD CLI identity marker is missing.".to_string())?;
    serde_json::from_slice(&bytes)
        .map_err(|_| "The CNERD CLI identity marker is invalid.".to_string())
}

fn file_hash(path: &Path) -> Result<String, String> {
    let bytes =
        fs::read(path).map_err(|error| format!("{} could not be read: {error}", path.display()))?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

fn destination_path(directory: &Path) -> PathBuf {
    directory.join(if cfg!(windows) { "cnerd.exe" } else { "cnerd" })
}

fn directory_on_path(directory: &Path) -> bool {
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|entry| {
            fs::canonicalize(&entry).unwrap_or(entry)
                == fs::canonicalize(directory).unwrap_or_else(|_| directory.to_path_buf())
        })
    })
}

fn path_guidance(directory: &Path) -> String {
    #[cfg(windows)]
    return format!(
        "Add {} to your user PATH, then open a new terminal.",
        directory.display()
    );
    #[cfg(not(windows))]
    {
        let directory = shell_quote(&directory.to_string_lossy());
        let shell = std::env::var_os("SHELL")
            .and_then(|path| PathBuf::from(path).file_name().map(|name| name.to_owned()))
            .and_then(|name| name.to_str().map(str::to_string))
            .unwrap_or_else(|| "shell".to_string());
        match shell.as_str() {
            "zsh" => format!(
                "Add `export PATH={directory}:\"$PATH\"` to ~/.zshrc, then open a new terminal."
            ),
            "bash" => format!(
                "Add `export PATH={directory}:\"$PATH\"` to ~/.bashrc, then open a new terminal."
            ),
            "fish" => format!("Run `fish_add_path {directory}`, then open a new terminal."),
            _ => format!(
                "Add `export PATH={directory}:\"$PATH\"` to your {shell} startup file, then open a new terminal."
            ),
        }
    }
}

#[cfg(not(windows))]
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_directory_fallback_is_debug_only() {
        assert_eq!(development_cli_path().is_some(), cfg!(debug_assertions));
    }

    fn fixture() -> (PathBuf, PathBuf, PathBuf, Database) {
        let root = std::env::temp_dir().join(format!("cnerd-cli-{}", Uuid::new_v4()));
        let destination = root.join("destination");
        let source = root.join("bundled-cnerd");
        fs::create_dir_all(&destination).expect("create CLI destination");
        fs::write(&source, b"cnerd fixture version one").expect("write bundled CLI fixture");
        let database =
            Database::open(&root.join("agent-center.sqlite3")).expect("open CLI database");
        (root, destination, source, database)
    }

    #[test]
    fn install_destination_has_stable_name() {
        let destination = destination_path(Path::new("/tmp/bin"));
        assert!(destination.ends_with(if cfg!(windows) { "cnerd.exe" } else { "cnerd" }));
    }

    #[cfg(not(windows))]
    #[test]
    fn path_guidance_quotes_shell_metacharacters_as_literal_text() {
        let quoted = shell_quote("/tmp/a $HOME `touch nope` 'quoted'");
        assert_eq!(quoted, "'/tmp/a $HOME `touch nope` '\\''quoted'\\'''");
        let guidance = path_guidance(Path::new("/tmp/a $HOME `touch nope`"));
        assert!(guidance.contains("'/tmp/a $HOME `touch nope`'"));
        assert!(!guidance.contains("PATH=\"/tmp"));
    }

    #[test]
    fn unrelated_binary_never_matches_the_cnerd_identity_marker() {
        let root = std::env::temp_dir().join(format!("cnerd-cli-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create CLI fixture");
        let destination = destination_path(&root);
        fs::write(&destination, b"unrelated executable").expect("write unrelated binary");
        assert!(!owned_install_matches(&root, &destination).expect("inspect unrelated binary"));

        let marker = InstallMarker {
            install_id: INSTALL_ID.to_string(),
            version: "0.0.0".to_string(),
            sha256: "not-the-file-hash".to_string(),
        };
        fs::write(
            root.join(MARKER_NAME),
            serde_json::to_vec(&marker).expect("encode fake marker"),
        )
        .expect("write fake marker");
        assert!(!owned_install_matches(&root, &destination).expect("reject hash mismatch"));
        fs::remove_dir_all(root).expect("remove CLI fixture");
    }

    #[test]
    fn install_update_and_remove_are_verified_filesystem_transactions() {
        let (root, directory, source, database) = fixture();
        let installed = install_from_source(&database, &source, &directory)
            .expect("install bundled CLI into selected directory");
        let destination = destination_path(&directory);
        assert_eq!(installed.state, "installed");
        assert_eq!(
            fs::read(&destination).expect("read installed CLI"),
            fs::read(&source).expect("read bundled CLI")
        );
        assert!(owned_install_matches(&directory, &destination).expect("verify installed CLI"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&destination)
                    .expect("installed metadata")
                    .permissions()
                    .mode()
                    & 0o111,
                0o111,
                "all normal executable bits should be set"
            );
        }

        fs::write(&source, b"cnerd fixture version two").expect("replace bundled CLI fixture");
        install_from_source(&database, &source, &directory).expect("update verified CLI");
        assert_eq!(
            fs::read(&destination).expect("read updated CLI"),
            fs::read(&source).expect("read updated source")
        );
        assert!(owned_install_matches(&directory, &destination).expect("verify updated CLI"));

        let removed = remove_with_source(&database, &source).expect("remove verified CLI");
        assert_eq!(removed.state, "not_installed");
        assert!(!destination.exists());
        assert!(!directory.join(MARKER_NAME).exists());
        assert!(
            database
                .cli_install_path()
                .expect("read install path")
                .is_none()
        );
        drop(database);
        fs::remove_dir_all(root).expect("remove CLI transaction fixture");
    }

    #[test]
    fn install_and_remove_preserve_unrelated_or_tampered_binaries() {
        let (root, directory, source, database) = fixture();
        let destination = destination_path(&directory);
        fs::write(&destination, b"unrelated executable").expect("write unrelated binary");
        assert!(install_from_source(&database, &source, &directory).is_err());
        assert_eq!(
            fs::read(&destination).expect("read preserved unrelated binary"),
            b"unrelated executable"
        );

        fs::remove_file(&destination).expect("clear unrelated fixture");
        install_from_source(&database, &source, &directory).expect("install verified CLI");
        fs::write(&destination, b"tampered after install").expect("tamper installed CLI");
        assert!(remove_with_source(&database, &source).is_err());
        assert_eq!(
            fs::read(&destination).expect("read preserved tampered binary"),
            b"tampered after install"
        );
        assert!(directory.join(MARKER_NAME).exists());
        assert!(
            database
                .cli_install_path()
                .expect("read install path")
                .is_some()
        );
        drop(database);
        fs::remove_dir_all(root).expect("remove CLI safety fixture");
    }
}
