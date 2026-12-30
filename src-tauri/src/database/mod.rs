use crate::errors::{AppError, AppResult};
use rusqlite::{Connection, TransactionBehavior};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

pub const SCHEMA_VERSION: i64 = 15;
const INITIAL: &str = include_str!("../../migrations/001_initial.sql");
const SECOND: &str = include_str!("../../migrations/002_productivity.sql");
const THIRD: &str = include_str!("../../migrations/003_dynamic_boards_github.sql");
const FOURTH: &str = include_str!("../../migrations/004_github_repo_import.sql");
const FIFTH: &str = include_str!("../../migrations/005_wiki.sql");
const SIXTH: &str = include_str!("../../migrations/006_wiki_runs.sql");
const SEVENTH: &str = include_str!("../../migrations/007_architecture.sql");
const TWELFTH: &str = include_str!("../../migrations/012_mcp.sql");
const THIRTEENTH: &str = include_str!("../../migrations/013_mcp_planning.sql");
const ELEVENTH: &str = include_str!("../../migrations/011_task_acceptance.sql");
const TENTH: &str = include_str!("../../migrations/010_team_collaboration.sql");
const NINTH: &str = include_str!("../../migrations/009_team_sync.sql");
const EIGHTH: &str = include_str!("../../migrations/008_analysis_providers.sql");
const FOURTEENTH: &str = include_str!("../../migrations/014_project_guests.sql");
const FIFTEENTH: &str = include_str!("../../migrations/015_large_dataset_indexes.sql");

/// Selects the stable product directory, preserving all competing databases.
pub fn storage_path(tauri_data_dir: &Path) -> AppResult<PathBuf> {
    let mut candidates = vec![tauri_data_dir.join("devflow.sqlite3")];
    let base = if cfg!(target_os = "macos") {
        let support = tauri_data_dir.parent().ok_or_else(|| {
            AppError::new("storage_path", "No se pudo resolver Application Support.")
        })?;
        if let Some(library) = support.parent() {
            candidates.push(library.join("DevFlow/devflow.sqlite3"));
        }
        support.join("DevFlow")
    } else if cfg!(target_os = "windows") {
        let local = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| tauri_data_dir.parent()?.parent().map(|p| p.join("Local")))
            .ok_or_else(|| AppError::new("storage_path", "No se pudo resolver LOCALAPPDATA."))?;
        if let Some(roaming) = std::env::var_os("APPDATA") {
            candidates.push(PathBuf::from(roaming).join("com.andresbaez.devflow/devflow.sqlite3"));
        }
        candidates.push(local.join("com.andresbaez.devflow/devflow.sqlite3"));
        local.join("DevFlow")
    } else {
        tauri_data_dir.to_path_buf()
    };
    prepare_storage(&base, candidates)
}

fn prepare_storage(base: &Path, candidates: Vec<PathBuf>) -> AppResult<PathBuf> {
    std::fs::create_dir_all(base)?;
    // SQLite's OS-level lock is automatically released after a process crash.
    let mut lock = Connection::open(base.join("migration-lock.sqlite3"))?;
    lock.busy_timeout(Duration::from_secs(30))?;
    let guard = lock.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let target = base.join("devflow.sqlite3");
    let target_identity = std::fs::canonicalize(&target).ok();
    let mut sources = Vec::new();
    for source in candidates.into_iter().filter(|p| p.is_file()) {
        let identity = std::fs::canonicalize(&source)?;
        if target_identity.as_ref() == Some(&identity)
            || sources
                .iter()
                .any(|p: &PathBuf| std::fs::canonicalize(p).ok().as_ref() == Some(&identity))
        {
            continue;
        }
        sources.push(source);
    }
    // A prior migration to Library/DevFlow may already include the original
    // database. Treat that ancestor as historical, not a competing source.
    let all_sources = sources.clone();
    sources.retain(|source| {
        !all_sources
            .iter()
            .any(|other| other != source && migration_source_matches(other, source))
    });
    if target.exists() {
        sources.retain(|source| !migration_source_matches(&target, source));
    }
    if sources.len() > 1 {
        return Err(AppError::new(
            "storage_conflict",
            "Se encontraron varias bases independientes. No se modificará ninguna.",
        ));
    }
    if let Some(source) = sources.first() {
        migrate_legacy_database(source, &target)?;
    }
    for dir in ["settings", "projects", "backups", "exports", "logs"] {
        std::fs::create_dir_all(base.join(dir))?;
    }
    guard.commit()?;
    Ok(target)
}

fn migration_marker(target: &Path) -> PathBuf {
    target.with_extension("migration.json")
}

fn migration_source_matches(target: &Path, source: &Path) -> bool {
    let Ok(bytes) = std::fs::read(migration_marker(target)) else {
        return false;
    };
    let Ok(record) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return false;
    };
    record["source"].as_str() == Some(source.to_string_lossy().as_ref())
        && record["destination"].as_str() == Some(target.to_string_lossy().as_ref())
        && record["integrity"].as_str() == Some("ok")
}

#[derive(serde::Serialize, serde::Deserialize)]
struct PendingMigration {
    source: PathBuf,
    destination: PathBuf,
    sha256: String,
    projects: i64,
}

fn file_digest(path: &Path) -> AppResult<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(format!("{:x}", digest.finalize()))
}

fn write_record(path: &Path, value: &impl serde::Serialize) -> AppResult<()> {
    use std::io::Write;
    let temp = path.with_extension(format!("tmp-{}", uuid::Uuid::new_v4()));
    let bytes = serde_json::to_vec_pretty(value)
        .map_err(|e| AppError::new("storage_migration_record", e.to_string()))?;
    let mut file = std::fs::File::create(&temp)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    // Never replace an existing record: an independent migration must not be hidden.
    if path.exists() {
        let _ = std::fs::remove_file(&temp);
        return Err(AppError::new(
            "storage_conflict",
            "Existe un registro de migración previo.",
        ));
    }
    std::fs::rename(&temp, path)?;
    Ok(())
}

fn finish_migration(target: &Path, pending: &PendingMigration) -> AppResult<()> {
    let check = Connection::open_with_flags(target, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let integrity: String = check.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if integrity != "ok" || file_digest(target)? != pending.sha256 {
        return Err(AppError::new(
            "storage_conflict",
            "El destino no coincide con la copia verificada; se conservan todos los archivos.",
        ));
    }
    drop(check);
    write_record(
        &migration_marker(target),
        &serde_json::json!({
            "completed_at": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs(),
            "source": pending.source, "destination": pending.destination,
            "integrity": "ok", "source_integrity": "ok", "projects": pending.projects,
            "sha256": pending.sha256
        }),
    )?;
    std::fs::remove_file(target.with_extension("migration.pending"))?;
    Ok(())
}

fn migrate_legacy_database(source: &Path, target: &Path) -> AppResult<()> {
    let intent = target.with_extension("migration.pending");
    if target.exists() {
        if migration_source_matches(target, source) {
            return Ok(());
        }
        let pending = std::fs::read(&intent)
            .ok()
            .and_then(|b| serde_json::from_slice::<PendingMigration>(&b).ok());
        if let Some(pending) = pending.filter(|p| p.source == source && p.destination == target) {
            return finish_migration(target, &pending);
        }
        return Err(AppError::new(
            "storage_conflict",
            "Existen bases de datos antigua y nueva; no se sobrescribirá ninguna.",
        ));
    }
    let parent = target
        .parent()
        .ok_or_else(|| AppError::new("storage_path", "Destino inválido."))?;
    let backups = parent.join("backups");
    std::fs::create_dir_all(&backups)?;
    // If interrupted before publishing, archive the intent and start from a fresh snapshot.
    if intent.exists() {
        std::fs::rename(
            &intent,
            backups.join(format!("migration-pending-{}.json", uuid::Uuid::new_v4())),
        )?;
    }
    let source_conn =
        Connection::open_with_flags(source, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let integrity: String = source_conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if integrity != "ok" {
        return Err(AppError::new(
            "storage_integrity",
            "La base antigua no supera la comprobación de integridad.",
        ));
    }
    let backup = backups.join(format!(
        "devflow-legacy-backup-{}.sqlite3",
        uuid::Uuid::new_v4()
    ));
    let mut backup_conn = Connection::open(&backup)?;
    {
        let copy = rusqlite::backup::Backup::new(&source_conn, &mut backup_conn)?;
        copy.run_to_completion(100, Duration::from_millis(10), None)?;
    }
    let integrity: String = backup_conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    let projects: i64 = backup_conn.query_row("SELECT count(*) FROM projects", [], |r| r.get(0))?;
    drop(backup_conn);
    if integrity != "ok" {
        return Err(AppError::new(
            "storage_verification",
            "La copia no pasó la verificación.",
        ));
    }
    let staging = target.with_extension(format!("migration-{}.sqlite3", uuid::Uuid::new_v4()));
    std::fs::copy(&backup, &staging)?;
    std::fs::File::open(&staging)?.sync_all()?;
    let pending = PendingMigration {
        source: source.to_path_buf(),
        destination: target.to_path_buf(),
        sha256: file_digest(&staging)?,
        projects,
    };
    write_record(&intent, &pending)?;
    // hard_link is atomic and fails if the target exists (unlike rename on Unix).
    std::fs::hard_link(&staging, target)?;
    std::fs::remove_file(&staging)?;
    finish_migration(target, &pending)
}

#[cfg(test)]
mod storage_tests {
    use super::*;

    #[test]
    fn legacy_copy_keeps_source_and_reopens_completed_target() {
        let root = std::env::temp_dir().join(format!("devflow-migration-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let source = root.join("legacy.sqlite3");
        let target = root.join("new").join("devflow.sqlite3");
        let old = Database::open(&source).unwrap();
        old.with_connection(|conn| {
            conn.execute("INSERT INTO workspaces(id,name) VALUES ('test-workspace','Test')", [])?;
            conn.execute("INSERT INTO projects(id,workspace_id,name,prefix) VALUES ('test-project','test-workspace','Project','TEST')", [])?;
            conn.execute("INSERT INTO app_settings(key,value) VALUES ('theme','dark')", [])?;
            Ok(())
        }).unwrap();
        drop(old);

        migrate_legacy_database(&source, &target).unwrap();
        assert!(source.exists());
        let migrated = Connection::open(&target).unwrap();
        assert_eq!(
            migrated
                .query_row("SELECT count(*) FROM projects", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            migrated
                .query_row(
                    "SELECT value FROM app_settings WHERE key='theme'",
                    [],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            "dark"
        );
        assert_eq!(
            migrated
                .query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "ok"
        );
        drop(migrated);
        assert!(migration_marker(&target).exists());
        assert!(migrate_legacy_database(&source, &target).is_ok());
        assert!(source.exists());
        let _ = std::fs::remove_dir_all(root);
    }
    #[test]
    fn storage_reopens_and_deduplicates_legacy_paths() {
        let root = std::env::temp_dir().join(format!("devflow-repeat-{}", uuid::Uuid::new_v4()));
        let source = root.join("old/db.sqlite3");
        let base = root.join("new");
        drop(Database::open(&source).unwrap());
        let target = prepare_storage(&base, vec![source.clone(), source.clone()]).unwrap();
        assert!(target.exists());
        assert_eq!(
            prepare_storage(&base, vec![source.clone()]).unwrap(),
            target
        );
        assert_eq!(
            prepare_storage(&base, vec![source.clone()]).unwrap(),
            target
        );
        assert!(source.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn parallel_initialization_uses_one_verified_copy() {
        let root = std::env::temp_dir().join(format!("devflow-parallel-{}", uuid::Uuid::new_v4()));
        let source = root.join("old/db.sqlite3");
        let base = root.join("new");
        drop(Database::open(&source).unwrap());
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let workers: Vec<_> = (0..2)
            .map(|_| {
                let (source, base, barrier) = (source.clone(), base.clone(), barrier.clone());
                std::thread::spawn(move || {
                    barrier.wait();
                    let target = prepare_storage(&base, vec![source]).unwrap();
                    drop(Database::open(&target).unwrap());
                    target
                })
            })
            .collect();
        for worker in workers {
            assert_eq!(worker.join().unwrap(), base.join("devflow.sqlite3"));
        }
        assert_eq!(std::fs::read_dir(base.join("backups")).unwrap().count(), 1);
        assert!(source.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn prior_migration_lineage_selects_newest_copy() {
        let root = std::env::temp_dir().join(format!("devflow-lineage-{}", uuid::Uuid::new_v4()));
        let source = root.join("old/db.sqlite3");
        drop(Database::open(&source).unwrap());
        let intermediate =
            prepare_storage(&root.join("intermediate"), vec![source.clone()]).unwrap();
        let db = Database::open(&intermediate).unwrap();
        db.with_connection(|c| {
            c.execute(
                "INSERT INTO app_settings(key,value) VALUES ('theme','dark')",
                [],
            )?;
            Ok(())
        })
        .unwrap();
        drop(db);
        let base = root.join("new");
        let target = prepare_storage(&base, vec![source.clone(), intermediate.clone()]).unwrap();
        let db = Database::open(&target).unwrap();
        assert_eq!(
            db.with_connection(|c| Ok(c.query_row(
                "SELECT value FROM app_settings WHERE key='theme'",
                [],
                |r| r.get::<_, String>(0)
            )?))
            .unwrap(),
            "dark"
        );
        drop(db);
        assert_eq!(
            prepare_storage(&base, vec![source, intermediate]).unwrap(),
            target
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn independent_databases_are_not_overwritten() {
        let root = std::env::temp_dir().join(format!("devflow-conflict-{}", uuid::Uuid::new_v4()));
        let first = root.join("first.sqlite3");
        let second = root.join("second.sqlite3");
        drop(Database::open(&first).unwrap());
        drop(Database::open(&second).unwrap());
        assert!(prepare_storage(&root.join("new"), vec![first.clone(), second.clone()]).is_err());
        assert!(first.exists() && second.exists());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn interrupted_publication_requires_exact_verified_snapshot() {
        let root = std::env::temp_dir().join(format!("devflow-resume-{}", uuid::Uuid::new_v4()));
        let source = root.join("old.sqlite3");
        let target = root.join("new.sqlite3");
        drop(Database::open(&source).unwrap());
        std::fs::copy(&source, &target).unwrap();
        let pending = PendingMigration {
            source: source.clone(),
            destination: target.clone(),
            sha256: file_digest(&target).unwrap(),
            projects: 0,
        };
        write_record(&target.with_extension("migration.pending"), &pending).unwrap();
        assert!(migrate_legacy_database(&source, &target).is_ok());
        assert!(migration_marker(&target).exists());
        assert!(!target.with_extension("migration.pending").exists());
        assert!(source.exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}

pub struct Database {
    connection: Mutex<Option<Connection>>,
    path: PathBuf,
}

impl Database {
    pub fn open(path: &Path) -> AppResult<Self> {
        Ok(Self {
            connection: Mutex::new(Some(Self::open_connection(path)?)),
            path: path.to_path_buf(),
        })
    }

    /// MCP opens an existing, already migrated database; it never creates one.
    pub fn open_mcp(path: &Path) -> AppResult<Self> {
        let connection =
            Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.pragma_update(None, "trusted_schema", "OFF")?;
        let version: i64 = connection.query_row(
            "SELECT coalesce(max(version),0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )?;
        if version != SCHEMA_VERSION {
            return Err(AppError::new(
                "schema_version",
                "Abre Formyx antes de conectar MCP.",
            ));
        }
        Ok(Self {
            connection: Mutex::new(Some(connection)),
            path: path.to_path_buf(),
        })
    }

    /// Allows the window to display storage errors and retry without replacing data.
    pub fn deferred(path: &Path) -> Self {
        Self {
            connection: Mutex::new(Self::open_connection(path).ok()),
            path: path.to_path_buf(),
        }
    }

    fn open_connection(path: &Path) -> AppResult<Connection> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        let root = path.parent().unwrap_or_else(|| Path::new("."));
        let mut lock = Connection::open(root.join("migration-lock.sqlite3"))?;
        lock.busy_timeout(Duration::from_secs(30))?;
        let guard = lock.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.pragma_update(None, "trusted_schema", "OFF")?;
        migrate(&mut connection, path)?;
        // WAL improves concurrent reading; retain SQLite's full durability setting.
        let mode: String = connection.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
        if !mode.eq_ignore_ascii_case("wal") {
            return Err(AppError::new(
                "journal",
                "No se pudo activar WAL en este almacenamiento.",
            ));
        }
        connection.pragma_update(None, "synchronous", "FULL")?;
        guard.commit()?;
        Ok(connection)
    }

    pub fn with_connection<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> AppResult<T>,
    ) -> AppResult<T> {
        let mut conn = self
            .connection
            .lock()
            .map_err(|_| AppError::new("lock", "El almacenamiento no está disponible."))?;
        if conn.is_none() {
            *conn = Some(Self::open_connection(&self.path)?);
        }
        f(conn
            .as_mut()
            .ok_or_else(|| AppError::new("database", "Almacenamiento no disponible."))?)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

fn pre_migration_backup(conn: &Connection, path: &Path) -> AppResult<()> {
    let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) else {
        return Ok(());
    };
    let backup_dir = parent.join("backups");
    std::fs::create_dir_all(&backup_dir)?;
    let backup_path = backup_dir.join(format!(
        "devflow-pre-schema-{}.sqlite3",
        uuid::Uuid::new_v4()
    ));
    conn.execute("VACUUM INTO ?1", [backup_path.to_string_lossy().as_ref()])?;
    Ok(())
}

fn migrate(conn: &mut Connection, path: &Path) -> AppResult<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let known: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='schema_migrations')",
        [],
        |r| r.get(0),
    )?;
    let other: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%')",
        [],
        |r| r.get(0),
    )?;
    if !known && other {
        return Err(AppError::new(
            "schema_version",
            "El archivo no pertenece a Formyx (antes DevFlow). No se modificará.",
        ));
    }
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')));",
    )?;
    let versions = {
        let mut stmt = tx.prepare("SELECT version FROM schema_migrations ORDER BY version")?;
        let rows = stmt.query_map([], |r| r.get::<_, i64>(0))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    match versions.as_slice() {
        [] => {
            tx.execute_batch(INITIAL)?;
            tx.execute("INSERT INTO schema_migrations(version) VALUES (1)", [])?;
        }
        [1]
        | [1, 2]
        | [1, 2, 3]
        | [1, 2, 3, 4]
        | [1, 2, 3, 4, 5]
        | [1, 2, 3, 4, 5, 6]
        | [1, 2, 3, 4, 5, 6, 7]
        | [1, 2, 3, 4, 5, 6, 7, 8]
        | [1, 2, 3, 4, 5, 6, 7, 8, 9]
        | [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
        | [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]
        | [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]
        | [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]
        | [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]
        | [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15] => {}
        _ => {
            return Err(AppError::new(
                "schema_version",
                "Versión de datos desconocida. No se modificará la base de datos.",
            ));
        }
    }
    let applied = (versions.len() as i64).max(1);
    let tx = if !versions.is_empty() && applied < SCHEMA_VERSION {
        tx.commit()?;
        pre_migration_backup(conn, path)?;
        conn.transaction_with_behavior(TransactionBehavior::Immediate)?
    } else {
        tx
    };
    for (version, sql) in [
        (2, SECOND),
        (3, THIRD),
        (4, FOURTH),
        (5, FIFTH),
        (6, SIXTH),
        (7, SEVENTH),
        (8, EIGHTH),
        (9, NINTH),
        (10, TENTH),
        (11, ELEVENTH),
        (12, TWELFTH),
        (13, THIRTEENTH),
        (14, FOURTEENTH),
        (15, FIFTEENTH),
    ] {
        if version > applied {
            tx.execute_batch(sql)?;
            tx.execute(
                "INSERT INTO schema_migrations(version) VALUES (?1)",
                [version],
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}
