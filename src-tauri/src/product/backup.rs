use super::exchange::exports_dir;
use super::*;

pub fn backup_dir(db: &Database) -> AppResult<PathBuf> {
    let dir = db
        .path()
        .parent()
        .ok_or_else(|| invalid("Ruta inválida."))?
        .join("backups");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn list_backups(db: &Database) -> AppResult<Value> {
    let dir = backup_dir(db)?;
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if safe_backup(&name) && entry.file_type()?.is_file() {
            files.push(json!({"name": name, "bytes": entry.metadata()?.len()}));
        }
    }
    Ok(json!({"directory": dir.to_string_lossy(), "files": files}))
}

fn safe_backup(name: &str) -> bool {
    let inner = name
        .strip_prefix("devflow-pre-v3-")
        .or_else(|| name.strip_prefix("devflow-"))
        .and_then(|s| s.strip_suffix(".sqlite3"));
    inner
        .map(|s| uuid::Uuid::parse_str(s).is_ok())
        .unwrap_or(false)
}

pub fn backup(db: &Database) -> AppResult<String> {
    let name = format!("devflow-{}.sqlite3", domain::new_id());
    let path = backup_dir(db)?.join(&name);
    db.with_connection(|c| {
        c.execute("VACUUM INTO ?1", [path.to_string_lossy().as_ref()])?;
        Ok(())
    })?;
    Ok(name)
}

pub fn restore(db: &Database, name: &str) -> AppResult<String> {
    if !safe_backup(name) {
        return Err(invalid("Nombre de copia inválido."));
    }
    let path = backup_dir(db)?.join(name);
    if !std::fs::symlink_metadata(&path)?.file_type().is_file() {
        return Err(invalid("Copia no válida."));
    }
    let source = Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    source.pragma_update(None, "trusted_schema", "OFF")?;
    let ok: String = source.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    let version: i64 = source.query_row("SELECT max(version) FROM schema_migrations", [], |r| {
        r.get(0)
    })?;
    if ok != "ok" || version != crate::database::SCHEMA_VERSION {
        return Err(invalid("Copia dañada o incompatible."));
    }
    let fk: bool = source.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_foreign_key_check)",
        [],
        |r| r.get(0),
    )?;
    if fk {
        return Err(invalid("La copia contiene referencias inválidas."));
    }
    for table in TABLES {
        source.prepare(&format!("SELECT * FROM {table} LIMIT 0"))?;
    }
    let previous = format!("devflow-{}.sqlite3", domain::new_id());
    let previous_path = backup_dir(db)?.join(&previous);
    db.with_connection(|dest| {
        let schema = "SELECT type,name,tbl_name,sql FROM sqlite_master WHERE name NOT LIKE 'sqlite_%' ORDER BY type,name";
        if rows(dest, schema, &[])? != rows(&source, schema, &[])? {
            return Err(invalid("La estructura de la copia no coincide con esta versión."));
        }
        dest.execute("VACUUM INTO ?1", [previous_path.to_string_lossy().as_ref()])?;
        let b = rusqlite::backup::Backup::new(&source, dest)?;
        b.run_to_completion(32, std::time::Duration::from_millis(20), None)?;
        Ok(())
    })?;
    Ok(previous)
}

pub fn open_data_folder(db: &Database, kind: &str) -> AppResult<()> {
    let path = match kind {
        "data" => db
            .path()
            .parent()
            .ok_or_else(|| invalid("Ruta inválida."))?
            .to_path_buf(),
        "backups" => backup_dir(db)?,
        "exports" => exports_dir(db)?,
        "updates" => crate::updates::updates_dir(db)?,
        _ => return Err(invalid("Carpeta inválida.")),
    };
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("/usr/bin/open");
    #[cfg(target_os = "windows")]
    let mut cmd = std::process::Command::new("explorer.exe");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(path)
        .spawn()
        .map_err(|_| AppError::new("filesystem", "No se pudo abrir la carpeta."))?;
    Ok(())
}
