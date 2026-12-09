//! Two local application-data profiles. Never relocate or copy the legacy profile.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::OnceLock,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProfileId {
    Normal,
    Test,
}
impl ProfileId {
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Test => "Test",
        }
    }
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileInfo {
    pub id: String,
    pub name: String,
    pub data_directory: String,
    pub can_switch: bool,
}
#[derive(Debug, Clone)]
pub struct ProfileContext {
    pub root: PathBuf,
    pub data_dir: PathBuf,
    pub selected: ProfileId,
    pub can_switch: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    version: u8,
    profile: ProfileId,
}

static CURRENT: OnceLock<Result<ProfileContext, String>> = OnceLock::new();
pub fn current() -> Result<&'static ProfileContext, String> {
    CURRENT
        .get_or_init(|| {
            #[cfg(feature = "native-qa")]
            {
                let root = crate::native_qa::profile()?;
                return Ok(ProfileContext {
                    data_dir: root.join("data"),
                    root,
                    selected: ProfileId::Test,
                    can_switch: false,
                });
            }
            #[cfg(not(feature = "native-qa"))]
            {
                let root = dirs::data_dir()
                    .ok_or("The application-data directory is unavailable.")?
                    .join("com.cnerd.agentcenter");
                load(&root)
            }
        })
        .as_ref()
        .map_err(Clone::clone)
}
impl ProfileContext {
    pub fn info(&self) -> ProfileInfo {
        ProfileInfo {
            id: if self.can_switch {
                match self.selected {
                    ProfileId::Normal => "normal",
                    ProfileId::Test => "test",
                }
            } else {
                "qa"
            }
            .into(),
            name: if self.can_switch {
                self.selected.label()
            } else {
                "QA"
            }
            .into(),
            data_directory: self.data_dir.to_string_lossy().into_owned(),
            can_switch: self.can_switch,
        }
    }
    pub fn select(&self, target: ProfileId) -> Result<(), String> {
        if !self.can_switch {
            return Err("Compiled QA profiles cannot switch to user data.".into());
        }
        if read_selection(&self.root)? != self.selected {
            return Err(
                "Profile selection changed outside this window. Reopen Forge before switching."
                    .into(),
            );
        }
        let destination = profile_directory(&self.root, target)?;
        fs::create_dir_all(&destination)
            .map_err(|e| format!("Could not prepare {} profile: {e}", target.label()))?;
        let probe = destination.join(format!(".profile-write-{}", uuid::Uuid::new_v4()));
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options
            .open(&probe)
            .map_err(|e| format!("The {} profile is not writable: {e}", target.label()))?;
        drop(file);
        fs::remove_file(&probe).map_err(|e| e.to_string())?;
        let database = destination.join("agent-center.sqlite3");
        if database.exists() {
            fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&database)
                .map_err(|e| {
                    format!(
                        "The {} profile database is not writable: {e}",
                        target.label()
                    )
                })?;
            let connection = rusqlite::Connection::open_with_flags(
                &database,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .map_err(|e| {
                format!(
                    "Could not read the {} profile database: {e}",
                    target.label()
                )
            })?;
            connection
                .query_row("PRAGMA schema_version", [], |row| row.get::<_, i64>(0))
                .map_err(|e| format!("The {} profile database is invalid: {e}", target.label()))?;
        }
        write_selection(&self.root, target)
    }
}
fn load(root: &Path) -> Result<ProfileContext, String> {
    let selected = read_selection(root)?;
    Ok(ProfileContext {
        root: root.into(),
        data_dir: profile_directory(root, selected)?,
        selected,
        can_switch: true,
    })
}
fn read_selection(root: &Path) -> Result<ProfileId, String> {
    let path = root.join("profile-selection.json");
    check_path(&path)?;
    match fs::read(&path) {
        Ok(bytes) => {
            let selection: Selection = serde_json::from_slice(&bytes).map_err(|_| "Profile selection is invalid. Restore profile-selection.json from a known selection before reopening Forge.")?;
            if selection.version != 1 {
                return Err("Unsupported profile-selection version.".into());
            }
            Ok(selection.profile)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(ProfileId::Normal),
        Err(e) => Err(format!("Could not read profile selection: {e}")),
    }
}
// Reject linked profile directories so Test cannot silently resolve to Normal.
fn check_path(path: &Path) -> Result<(), String> {
    for ancestor in path.ancestors() {
        match fs::symlink_metadata(ancestor) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(format!(
                    "Profile paths cannot contain symbolic links: {}",
                    ancestor.display()
                ));
            }
            Ok(_) => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(format!("Could not inspect profile path: {e}")),
        }
    }
    Ok(())
}
fn profile_directory(root: &Path, selected: ProfileId) -> Result<PathBuf, String> {
    let path = match selected {
        ProfileId::Normal => root.into(),
        ProfileId::Test => root.join("profiles/test"),
    };
    check_path(&path)?;
    for name in [
        "agent-center.sqlite3",
        "agent-center.sqlite3-wal",
        "agent-center.sqlite3-shm",
        "agent-center.sqlite3-journal",
    ] {
        check_path(&path.join(name))?;
    }
    Ok(path)
}
fn write_selection(root: &Path, selected: ProfileId) -> Result<(), String> {
    check_path(&root.join("profile-selection.json"))?;
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let temporary = root.join(format!(".profile-selection-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary).map_err(|e| e.to_string())?;
        file.write_all(
            &serde_json::to_vec(&Selection {
                version: 1,
                profile: selected,
            })
            .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        // std::fs::rename replaces the previous selection atomically on supported desktop platforms.
        fs::rename(&temporary, root.join("profile-selection.json")).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn root() -> PathBuf {
        std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("cnerd-profiles-{}", uuid::Uuid::new_v4()))
    }
    #[test]
    fn switching_round_trip_preserves_normal_and_test_databases() {
        let root = root();
        fs::create_dir_all(&root).unwrap();
        let legacy = root.join("agent-center.sqlite3");
        let c = rusqlite::Connection::open(&legacy).unwrap();
        c.execute("CREATE TABLE preserved (name TEXT)", []).unwrap();
        c.execute(
            "INSERT INTO preserved VALUES ('normal teams and history')",
            [],
        )
        .unwrap();
        drop(c);
        let before = fs::read(&legacy).unwrap();
        let normal = load(&root).unwrap();
        assert_eq!(normal.data_dir, root);
        normal.select(ProfileId::Test).unwrap();
        // The running process continues to use its original paths until restart.
        assert_eq!(normal.data_dir, root);
        let test = load(&root).unwrap();
        assert_eq!(test.selected, ProfileId::Test);
        fs::create_dir_all(&test.data_dir).unwrap();
        let c = rusqlite::Connection::open(test.data_dir.join("agent-center.sqlite3")).unwrap();
        c.execute("CREATE TABLE test_state (name TEXT)", [])
            .unwrap();
        drop(c);
        let test_before = fs::read(test.data_dir.join("agent-center.sqlite3")).unwrap();
        test.select(ProfileId::Normal).unwrap();
        assert_eq!(load(&root).unwrap().selected, ProfileId::Normal);
        assert_eq!(fs::read(legacy).unwrap(), before);
        assert_eq!(
            fs::read(test.data_dir.join("agent-center.sqlite3")).unwrap(),
            test_before
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn invalid_selection_and_failed_switch_do_not_fall_back_to_normal() {
        let root = root();
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("profile-selection.json"),
            r#"{"version":1,"profile":"../../normal"}"#,
        )
        .unwrap();
        assert!(load(&root).is_err());
        fs::write(
            root.join("profile-selection.json"),
            r#"{"version":2,"profile":"test"}"#,
        )
        .unwrap();
        assert!(load(&root).is_err());
        fs::remove_file(root.join("profile-selection.json")).unwrap();
        let normal = load(&root).unwrap();
        fs::write(root.join("profiles"), "file prevents Test path").unwrap();
        // Directory usability is checked at startup and by the switch command before saving selection.
        assert!(normal.select(ProfileId::Test).is_err());
        assert_eq!(read_selection(&root).unwrap(), ProfileId::Normal);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn profile_database_and_library_state_survive_switching() {
        let root = root();
        fs::create_dir_all(&root).unwrap();
        let normal = load(&root).unwrap();
        let db = crate::persistence::Database::open(&normal.data_dir.join("agent-center.sqlite3"))
            .unwrap();
        // Use the actual SQLite schema and native settings boundary, never user data.
        db.set_max_live_sessions(5).unwrap();
        let count = db.list_agent_groups(true).unwrap().len();
        drop(db);
        fs::create_dir_all(root.join("global-library")).unwrap();
        fs::write(root.join("global-library/preserved.txt"), "normal library").unwrap();
        normal.select(ProfileId::Test).unwrap();
        let test = load(&root).unwrap();
        let db = crate::persistence::Database::open(&test.data_dir.join("agent-center.sqlite3"))
            .unwrap();
        assert_eq!(db.max_live_sessions().unwrap(), 2);
        db.set_max_live_sessions(3).unwrap();
        drop(db);
        test.select(ProfileId::Normal).unwrap();
        let restored = load(&root).unwrap();
        let db =
            crate::persistence::Database::open(&restored.data_dir.join("agent-center.sqlite3"))
                .unwrap();
        assert_eq!(db.max_live_sessions().unwrap(), 5);
        assert_eq!(db.list_agent_groups(true).unwrap().len(), count);
        assert_eq!(
            fs::read_to_string(root.join("global-library/preserved.txt")).unwrap(),
            "normal library"
        );
        drop(db);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn target_file_does_not_commit_profile_selection() {
        let root = root();
        fs::create_dir_all(root.join("profiles")).unwrap();
        fs::write(root.join("profiles/test"), "not a directory").unwrap();
        let normal = load(&root).unwrap();
        assert!(normal.select(ProfileId::Test).is_err());
        assert_eq!(read_selection(&root).unwrap(), ProfileId::Normal);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn stale_selection_and_qa_cannot_switch() {
        let root = root();
        let normal = load(&root).unwrap();
        normal.select(ProfileId::Test).unwrap();
        assert!(normal.select(ProfileId::Normal).is_err());
        let mut qa = load(&root).unwrap();
        qa.can_switch = false;
        assert!(qa.select(ProfileId::Normal).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn test_database_symlink_and_invalid_database_cannot_commit_selection() {
        let root = root();
        fs::create_dir_all(root.join("profiles/test")).unwrap();
        let normal_db = root.join("agent-center.sqlite3");
        let c = rusqlite::Connection::open(&normal_db).unwrap();
        c.execute("CREATE TABLE preserved (id TEXT)", []).unwrap();
        drop(c);
        let test_db = root.join("profiles/test/agent-center.sqlite3");
        std::os::unix::fs::symlink(&normal_db, &test_db).unwrap();
        let normal = load(&root).unwrap();
        assert!(normal.select(ProfileId::Test).is_err());
        assert_eq!(read_selection(&root).unwrap(), ProfileId::Normal);
        fs::remove_file(&test_db).unwrap();
        fs::write(&test_db, "not SQLite").unwrap();
        assert!(normal.select(ProfileId::Test).is_err());
        assert_eq!(read_selection(&root).unwrap(), ProfileId::Normal);
        fs::remove_dir_all(root).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn test_profile_cannot_alias_normal_through_a_symlink() {
        let root = root();
        fs::create_dir_all(root.join("profiles")).unwrap();
        std::os::unix::fs::symlink(&root, root.join("profiles/test")).unwrap();
        let normal = load(&root).unwrap();
        assert!(normal.select(ProfileId::Test).is_err());
        assert_eq!(read_selection(&root).unwrap(), ProfileId::Normal);
        fs::remove_dir_all(root).unwrap();
    }
}
