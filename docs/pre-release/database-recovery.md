# Database upgrade and recovery

Schema 1 introduces a transactional boundary around the former unversioned schema initialization and backfills. A database with a newer schema is refused before journal-mode changes or application writes. New empty databases need no backup. Existing unversioned databases receive an independently verified SQLite online backup including committed WAL content while a reserved writer prevents concurrent changes. Backup names include the destination schema and a unique identifier; they are never overwritten or pruned automatically.

An upgrade advances SQLite user_version only after all migration operations and quick/foreign-key integrity checks complete within one transaction. On failure, startup refuses to continue and identifies the pre-upgrade backup. Preserve the failed database, its WAL/SHM files and the backup. Do not open them with older application versions.

To recover: close every app/CLI instance using this database. Preserve the current database and its sidecars in a separate recovery directory. Inspect a copy of the named backup with SQLite quick_check and foreign_key_check; both must succeed. Restore that copy as the database only after moving the original database and its sidecars aside, so an old WAL cannot attach to the restored file. Use the compatible application version and retain all recovery files until its history/settings have been verified. Recovery is explicit; the application never silently downgrades a newer schema.

Tests and fixtures operate only in disposable temporary directories. Actual installer upgrades, power-loss recovery and Windows execution require platform qualification.
