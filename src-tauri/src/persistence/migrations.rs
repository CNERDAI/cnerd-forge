use super::*;
use rusqlite::{
    OpenFlags,
    backup::{Backup, StepResult},
};
use std::{
    fs::OpenOptions,
    time::{Duration, Instant},
};

pub(super) const SCHEMA_VERSION: i64 = 3;

pub(super) fn version(connection: &Connection) -> Result<i64, String> {
    connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(db_error)
}

pub(super) fn open_connection(path: &Path) -> Result<Connection, String> {
    #[allow(unused_mut)]
    let mut flags = OpenFlags::default();
    #[cfg(unix)]
    if !path.as_os_str().is_empty() && path != Path::new(":memory:") {
        use std::os::unix::fs::OpenOptionsExt;
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
        {
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(format!("Could not create local project history: {error}")),
        }
        flags.remove(OpenFlags::SQLITE_OPEN_CREATE);
    }
    let connection = Connection::open_with_flags(path, flags)
        .map_err(|e| format!("Could not open local project history: {e}"))?;
    let found = version(&connection)?;
    if found > SCHEMA_VERSION {
        return Err(format!(
            "Database schema {found} is newer than supported schema {SCHEMA_VERSION}. Use a compatible newer application; this application refused to modify it."
        ));
    }
    check_integrity(&connection)?;
    connection
        .execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;")
        .map_err(db_error)?;
    Ok(connection)
}

pub(super) fn check_integrity(connection: &Connection) -> Result<(), String> {
    let result: String = connection
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(db_error)?;
    if result != "ok" {
        return Err(format!("Database integrity check failed: {result}"));
    }
    let mut statement = connection
        .prepare("PRAGMA foreign_key_check")
        .map_err(db_error)?;
    if statement
        .query([])
        .map_err(db_error)?
        .next()
        .map_err(db_error)?
        .is_some()
    {
        return Err("Database contains invalid foreign-key references; preserve the database and recover from a verified backup.".into());
    }
    Ok(())
}

// The caller holds BEGIN IMMEDIATE. Another read connection includes committed WAL
// pages while the reserved writer prevents a concurrent change to this snapshot.
pub(super) fn backup_legacy(
    path: &Path,
    connection: &Connection,
) -> Result<Option<std::path::PathBuf>, String> {
    let tables: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
            [],
            |r| r.get(0),
        )
        .map_err(db_error)?;
    if tables == 0 {
        return Ok(None);
    }
    let filename = path
        .file_name()
        .ok_or("Database path has no filename")?
        .to_string_lossy();
    let destination = path.with_file_name(format!(
        "{filename}.pre-schema-{}.{}.sqlite3",
        SCHEMA_VERSION,
        Uuid::new_v4()
    ));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options
        .open(&destination)
        .map_err(|e| format!("Could not reserve pre-upgrade backup: {e}"))?;
    let result: Result<(), String> = (|| {
        let source = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(db_error)?;
        let mut target = Connection::open(&destination).map_err(db_error)?;
        {
            let backup = Backup::new(&source, &mut target).map_err(db_error)?;
            copy_backup(
                || backup.step(256).map_err(db_error),
                Duration::from_secs(10),
            )?;
        }
        check_integrity(&target)?;
        drop(target);
        file.sync_all()
            .map_err(|e| format!("Could not synchronize pre-upgrade backup: {e}"))?;
        #[cfg(unix)]
        {
            fs::File::open(destination.parent().ok_or("Backup has no parent")?)
                .and_then(|f| f.sync_all())
                .map_err(|e| format!("Could not synchronize backup directory: {e}"))?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        drop(file);
        return match fs::remove_file(&destination) {
            Ok(()) => Err(format!("{error}. Upgrade did not start.")),
            Err(cleanup_error) => Err(format!(
                "{error}. Upgrade did not start; could not remove incomplete backup at {}: {cleanup_error}",
                destination.display()
            )),
        };
    }
    Ok(Some(destination))
}

fn copy_backup(
    mut step: impl FnMut() -> Result<StepResult, String>,
    busy_timeout: Duration,
) -> Result<(), String> {
    let mut busy_since = None;
    loop {
        match step()? {
            StepResult::Done => return Ok(()),
            StepResult::More => busy_since = None,
            StepResult::Busy | StepResult::Locked => {
                if busy_since.get_or_insert_with(Instant::now).elapsed() >= busy_timeout {
                    return Err(
                        "Pre-upgrade backup timed out waiting for SQLite; upgrade refused".into(),
                    );
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => return Err("Unexpected SQLite backup state".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backup_progress_resets_the_lock_timeout() {
        let mut steps = [
            StepResult::Busy,
            StepResult::More,
            StepResult::Locked,
            StepResult::Done,
        ]
        .into_iter();
        let timeout = Duration::from_millis(25);
        copy_backup(
            || {
                let result = steps.next().unwrap();
                if matches!(result, StepResult::More) {
                    std::thread::sleep(timeout);
                }
                Ok(result)
            },
            timeout,
        )
        .unwrap();
        assert!(copy_backup(|| Ok(StepResult::Busy), timeout).is_err());
    }

    #[test]
    fn failed_backup_removes_reserved_file() {
        let root = std::env::temp_dir().join(format!("forge-failed-backup-{}", Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE fixture(id INT)").unwrap();
        assert!(backup_legacy(&root.join("missing.sqlite3"), &db).is_err());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
        fs::remove_dir(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn new_database_is_private_and_existing_permissions_are_preserved() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("forge-private-db-{}", Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let path = root.join("history.sqlite3");
        drop(open_connection(&path).unwrap());
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        drop(open_connection(&path).unwrap());
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o640
        );
        fs::remove_dir_all(root).unwrap();
    }

    fn legacy(path: &Path) {
        let c = Connection::open(path).unwrap();
        c.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE projects(id TEXT PRIMARY KEY,name TEXT NOT NULL,workspace_path TEXT NOT NULL UNIQUE,branch TEXT NOT NULL,is_dirty INTEGER NOT NULL DEFAULT 0,created_at TEXT NOT NULL,updated_at TEXT NOT NULL,default_provider_id TEXT NOT NULL); INSERT INTO projects VALUES('legacy','Preserved','/tmp/legacy-m4','main',0,'2026-01-01','2026-01-01','codex');").unwrap();
    }
    #[test]
    fn every_upgrade_boundary_rolls_back_and_can_be_retried() {
        let root = std::env::temp_dir().join(format!("cnerd-m4-{}", Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let probe = root.join("probe.sqlite3");
        legacy(&probe);
        let mut boundaries = vec![];
        Database::open_with_migration_hook(&probe, &mut |name| {
            boundaries.push(name.to_owned());
            Ok(())
        })
        .unwrap();
        for (index, boundary) in boundaries.iter().enumerate() {
            let path = root.join(format!("failure-{index}.sqlite3"));
            legacy(&path);
            let error = Database::open_with_migration_hook(&path, &mut |name| {
                if name == boundary {
                    Err("injected interruption".into())
                } else {
                    Ok(())
                }
            })
            .err()
            .unwrap();
            assert!(error.contains("Pre-upgrade backup:"));
            let c = Connection::open(&path).unwrap();
            assert_eq!(version(&c).unwrap(), 0);
            assert_eq!(
                c.query_row("SELECT name FROM projects WHERE id='legacy'", [], |r| {
                    r.get::<_, String>(0)
                })
                .unwrap(),
                "Preserved"
            );
            assert_eq!(
                c.query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type='table'",
                    [],
                    |r| r.get::<_, i64>(0)
                )
                .unwrap(),
                1
            );
            drop(c);
            let db = Database::open(&path).unwrap();
            assert_eq!(db.get_project("legacy").unwrap().name, "Preserved");
            drop(db);
            Database::open(&path).unwrap();
        }
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn backup_includes_committed_wal_and_preserves_legacy_schema() {
        let root = std::env::temp_dir().join(format!("cnerd-m4-wal-{}", Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let path = root.join("db.sqlite3");
        legacy(&path);
        let writer = Connection::open(&path).unwrap();
        writer.execute_batch("PRAGMA wal_autocheckpoint=0; UPDATE projects SET name='Committed WAL' WHERE id='legacy';").unwrap();
        Database::open(&path).unwrap();
        let backup = fs::read_dir(&root)
            .unwrap()
            .flatten()
            .find(|e| e.file_name().to_string_lossy().contains("pre-schema"))
            .unwrap()
            .path();
        let c = Connection::open(&backup).unwrap();
        assert_eq!(version(&c).unwrap(), 0);
        assert_eq!(
            c.query_row("SELECT name FROM projects", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "Committed WAL"
        );
        check_integrity(&c).unwrap();
        drop(c);
        drop(writer);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn newer_schema_and_corrupt_input_are_refused_without_rewriting() {
        let root = std::env::temp_dir().join(format!("cnerd-m4-refuse-{}", Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let path = root.join("newer.sqlite3");
        let c = Connection::open(&path).unwrap();
        c.execute_batch("PRAGMA user_version=999; CREATE TABLE sentinel(value TEXT); INSERT INTO sentinel VALUES('untouched');").unwrap();
        drop(c);
        let before = fs::read(&path).unwrap();
        assert!(Database::open(&path).err().unwrap().contains("newer"));
        assert_eq!(before, fs::read(&path).unwrap());
        let corrupt = root.join("corrupt.sqlite3");
        fs::write(&corrupt, b"invalid database").unwrap();
        assert!(Database::open(&corrupt).is_err());
        assert_eq!(fs::read(corrupt).unwrap(), b"invalid database");
        fs::remove_dir_all(root).unwrap();
    }
}
