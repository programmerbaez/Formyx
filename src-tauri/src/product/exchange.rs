use super::*;

// Portable workspace packages: manual exchange; import creates a new isolated copy.
const EXCHANGE_TABLES: &[&str] = &[
    "workspaces",
    "projects",
    "project_columns",
    "members",
    "cycles",
    "milestones",
    "documents",
    "labels",
    "rules",
    "tasks",
    "task_checklist_items",
    "task_labels",
];
const PACKAGE_LIMIT: usize = 10_000_000;

pub fn exports_dir(db: &Database) -> AppResult<PathBuf> {
    let dir = db
        .path()
        .parent()
        .ok_or_else(|| invalid("Ruta inválida."))?
        .join("exports");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn export_workspace(db: &Database, id: &str) -> AppResult<String> {
    domain::id(id)?;
    let bundle = db.with_connection(|c| {
        exists(c, "workspaces", id)?;
        let mut data = Map::new();
        for table in EXCHANGE_TABLES {
            let query = match *table {
                "workspaces" => "SELECT * FROM workspaces WHERE id=?1".to_owned(),
                "projects" | "members" => format!("SELECT * FROM {table} WHERE workspace_id=?1"),
                _ => format!(
                    "SELECT a.* FROM {table} a JOIN projects p ON p.id=a.project_id WHERE p.workspace_id=?1"
                ),
            };
            data.insert(table.to_string(), json!(rows(c, &query, &[&id])?));
        }
        Ok(json!({"format":"devflow-workspace","version":2,"data":data}))
    })?;
    let bytes = serde_json::to_vec_pretty(&bundle)
        .map_err(|_| invalid("No se pudo preparar el paquete."))?;
    if bytes.len() > PACKAGE_LIMIT {
        return Err(invalid(
            "El espacio supera el límite de 10 MB del intercambio.",
        ));
    }
    let path = exports_dir(db)?.join(format!("workspace-{}.devflow.json", domain::new_id()));
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    Ok(path.to_string_lossy().into_owned())
}

type IdMap = std::collections::HashMap<(String, String), String>;

fn package_rows<'a>(data: &'a Map<String, Value>, table: &str) -> AppResult<&'a Vec<Value>> {
    data.get(table)
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("Paquete incompleto."))
}

fn package_row(row: &Value) -> AppResult<&Map<String, Value>> {
    row.as_object()
        .ok_or_else(|| invalid("Registro de paquete inválido."))
}

fn mapped(map: &IdMap, table: &str, id: &str) -> AppResult<String> {
    map.get(&(table.to_owned(), id.to_owned()))
        .cloned()
        .ok_or_else(|| invalid("Referencia externa o inexistente en el paquete."))
}

fn insert_copy(
    conn: &Connection,
    table: &str,
    row: &Map<String, Value>,
    ids: &IdMap,
) -> AppResult<String> {
    let id = mapped(ids, table, text(row, "id")?)?;
    let mut values = Vec::<(String, Sql)>::new();
    values.push(("id".into(), Sql::Text(id.clone())));
    if let Some(col) = parent(table) {
        let target = if col == "workspace_id" {
            "workspaces"
        } else {
            "projects"
        };
        values.push((
            col.into(),
            Sql::Text(mapped(ids, target, text(row, col)?)?),
        ));
    }
    if table == "task_checklist_items" {
        values.push((
            "task_id".into(),
            Sql::Text(mapped(ids, "tasks", text(row, "task_id")?)?),
        ));
    }
    for key in fields(table)? {
        let Some(v) = row.get(*key) else {
            continue;
        };
        if *key == "parent_id" {
            continue;
        }
        let v = match *key {
            "cycle_id" | "milestone_id" | "assignee_id" | "column_id" if !v.is_null() => {
                let target = match *key {
                    "cycle_id" => "cycles",
                    "milestone_id" => "milestones",
                    "column_id" => "project_columns",
                    _ => "members",
                };
                json!(mapped(
                    ids,
                    target,
                    v.as_str().ok_or_else(|| invalid("Referencia inválida."))?
                )?)
            }
            "name" if table == "workspaces" => json!(format!(
                "{} (copia)",
                v.as_str()
                    .ok_or_else(|| invalid("Nombre inválido."))?
                    .chars()
                    .take(110)
                    .collect::<String>()
            )),
            "archived_at" if !v.is_null() => {
                let s = v.as_str().ok_or_else(|| invalid("Fecha inválida."))?;
                json!(s.get(..10).ok_or_else(|| invalid("Fecha inválida."))?)
            }
            _ => v.clone(),
        };
        values.push((key.to_string(), sql_value(key, &v)?));
    }
    if table == "tasks" {
        for key in ["number", "position"] {
            let n = row
                .get(key)
                .and_then(Value::as_i64)
                .ok_or_else(|| invalid("Número de tarea inválido."))?;
            if n < 0 || n > 1_000_000_000 || (key == "number" && n == 0) {
                return Err(invalid("Número de tarea fuera de rango."));
            }
            values.push((key.into(), Sql::Integer(n)));
        }
        if let Some(external) = row.get("external_id").and_then(Value::as_str) {
            if external.len() > 2048 || external.contains('\0') {
                return Err(invalid("Referencia externa inválida."));
            }
            values.push(("external_id".into(), Sql::Text(external.to_owned())));
        }
        if row.get("status").and_then(Value::as_str) == Some("completed") {
            let completed = row
                .get("completed_at")
                .and_then(Value::as_str)
                .filter(|s| s.len() <= 64 && s.get(..10).map(valid_date).unwrap_or(false));
            if let Some(s) = completed {
                values.push(("completed_at".into(), Sql::Text(s.to_owned())));
            }
        }
    }
    let cols = values
        .iter()
        .map(|(k, _)| k.as_str())
        .collect::<Vec<_>>()
        .join(",");
    let marks = vec!["?"; values.len()].join(",");
    conn.execute(
        &format!("INSERT INTO {table}({cols}) VALUES ({marks})"),
        params_from_iter(values.into_iter().map(|(_, v)| v)),
    )?;
    if table == "tasks" {
        conn.execute(
            "UPDATE tasks SET completed_at=coalesce(completed_at, strftime('%Y-%m-%dT%H:%M:%fZ','now')) WHERE id=?1 AND status='completed'",
            [&id],
        )?;
    }
    Ok(id)
}

pub fn import_workspace(db: &Database, content: &str) -> AppResult<String> {
    if content.len() > PACKAGE_LIMIT {
        return Err(invalid("El paquete supera 10 MB."));
    }
    let package: Value = serde_json::from_str(content)
        .map_err(|_| invalid("El archivo no contiene JSON válido."))?;
    if package["format"] != "devflow-workspace" || !matches!(package["version"].as_i64(), Some(1 | 2)) {
        return Err(invalid("Formato o versión de paquete desconocido."));
    }
    let data = package["data"]
        .as_object()
        .ok_or_else(|| invalid("Paquete incompleto."))?;
    let ws = package_rows(data, "workspaces")?;
    if ws.len() != 1 {
        return Err(invalid("El paquete debe contener un único espacio."));
    }
    let mut ids = IdMap::new();
    let mut count = 0;
    for table in EXCHANGE_TABLES {
        // Older v1 packages might omit project_columns or task_checklist_items.
        let list = match data.get(*table).and_then(Value::as_array) {
            Some(l) => l,
            None if ["project_columns", "task_checklist_items"].contains(table) => continue,
            None => return Err(invalid("Paquete incompleto.")),
        };
        count += list.len();
        if count > 20_000 {
            return Err(invalid("Demasiados registros."));
        }
        if *table == "task_labels" {
            continue;
        }
        for row in list {
            let old = text(package_row(row)?, "id")?;
            domain::id(old)?;
            if ids
                .insert((table.to_string(), old.to_owned()), domain::new_id())
                .is_some()
            {
                return Err(invalid("Identificador duplicado."));
            }
        }
    }
    let workspace = mapped(&ids, "workspaces", text(package_row(&ws[0])?, "id")?)?;
    db.with_connection(|c| {
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
        for table in EXCHANGE_TABLES {
            if *table == "task_labels" {
                continue;
            }
            let Some(list) = data.get(*table).and_then(Value::as_array) else {
                continue;
            };
            for row in list {
                insert_copy(&tx, table, package_row(row)?, &ids)?;
            }
        }
        for row in package_rows(data, "documents")? {
            let row = package_row(row)?;
            if let Some(parent) = row.get("parent_id").and_then(Value::as_str) {
                let id = mapped(&ids, "documents", text(row, "id")?)?;
                let parent = mapped(&ids, "documents", parent)?;
                tx.execute(
                    "UPDATE documents SET parent_id=?2 WHERE id=?1",
                    params![id, parent],
                )?;
            }
        }
        for row in package_rows(data, "task_labels")? {
            let row = package_row(row)?;
            tx.execute(
                "INSERT INTO task_labels(task_id,label_id,project_id) VALUES (?1,?2,?3)",
                params![
                    mapped(&ids, "tasks", text(row, "task_id")?)?,
                    mapped(&ids, "labels", text(row, "label_id")?)?,
                    mapped(&ids, "projects", text(row, "project_id")?)?
                ],
            )?;
        }
        tx.execute(
            "INSERT INTO project_sequences(project_id,next_number) SELECT p.id,coalesce((SELECT max(t.number)+1 FROM tasks t WHERE t.project_id=p.id),1) FROM projects p WHERE p.workspace_id=?1",
            [&workspace],
        )?;
        tx.execute(
            "UPDATE workspaces SET archived_at=NULL WHERE id=?1",
            [&workspace],
        )?;
        log(&tx, &workspace, "workspaces", &workspace, "imported")?;
        tx.commit()?;
        Ok(workspace)
    })
}

