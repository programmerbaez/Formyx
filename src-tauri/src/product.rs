//! Local application operations. SQL identifiers originate exclusively from this module.
use crate::{
    database::Database,
    domain,
    errors::{AppError, AppResult},
};
use rusqlite::{
    params, params_from_iter,
    types::{Value as Sql, ValueRef},
    Connection, OptionalExtension, TransactionBehavior,
};
use serde_json::{json, Map, Value};
use serde::Deserialize;
use std::collections::HashSet;
use std::path::PathBuf;

const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ','now')";
const TABLES: &[&str] = &[
    "workspaces",
    "projects",
    "project_columns",
    "tasks",
    "labels",
    "cycles",
    "milestones",
    "documents",
    "members",
    "rules",
    "task_labels",
    "task_checklist_items",
    "task_activity",
    "mcp_trace",
    "github_repositories",
    "github_commits",
    "task_commit_links",
    "github_sync_state",
    "github_suggestion_dismissals",
    "activity_logs",
    "github_cache",
];

fn invalid(msg: &str) -> AppError {
    AppError::new("validation", msg)
}

fn missing() -> AppError {
    AppError::new("not_found", "Registro no encontrado.")
}

fn fields(table: &str) -> AppResult<&'static [&'static str]> {
    Ok(match table {
        "workspaces" => &["name", "description", "color", "icon", "archived_at"],
        "projects" => &[
            "name",
            "prefix",
            "description",
            "icon",
            "color",
            "status",
            "priority",
            "version",
            "start_date",
            "target_date",
            "repository_url",
            "archived_at",
            "favorite",
            "selected_branch",
        ],
        "project_columns" => &[
            "name",
            "description",
            "color",
            "position",
            "category",
            "collapsed",
            "archived_at",
        ],
        "tasks" => &[
            "title",
            "description",
            "status",
            "priority",
            "kind",
            "estimate",
            "due_date",
            "cycle_id",
            "milestone_id",
            "assignee_id",
            "column_id",
            "archived_at",
        ],
        "labels" => &["name", "color"],
        "cycles" => &["name", "description", "start_date", "end_date", "status"],
        "milestones" => &["name", "description", "target_date", "status", "version"],
        "documents" => &["title", "body", "parent_id"],
        "members" => &["name", "role"],
        "rules" => &["name", "trigger_status", "action_priority", "enabled"],
        "task_checklist_items" => &["title", "completed", "position", "item_type"],
        _ => return Err(invalid("Entidad no editable.")),
    })
}

fn parent(table: &str) -> Option<&'static str> {
    match table {
        "workspaces" => None,
        "projects" | "members" => Some("workspace_id"),
        _ => Some("project_id"),
    }
}

fn text<'a>(v: &'a Map<String, Value>, key: &str) -> AppResult<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("Falta un campo obligatorio."))
}

fn exists(conn: &Connection, table: &str, id: &str) -> AppResult<()> {
    domain::id(id)?;
    let found: bool = conn.query_row(
        &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id=?1)"),
        [id],
        |r| r.get(0),
    )?;
    if !found {
        return Err(missing());
    }
    Ok(())
}

pub(crate) fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b
            .iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let y = s[..4].parse::<u32>().unwrap_or(0);
    let m = s[5..7].parse::<u32>().unwrap_or(0);
    let d = s[8..].parse::<u32>().unwrap_or(0);
    let max = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        _ => 0,
    };
    y > 0 && d > 0 && d <= max
}

fn sql_value(key: &str, value: &Value) -> AppResult<Sql> {
    if value.is_null() {
        if [
            "version",
            "start_date",
            "target_date",
            "repository_url",
            "estimate",
            "due_date",
            "cycle_id",
            "milestone_id",
            "assignee_id",
            "column_id",
            "archived_at",
            "parent_id",
            "selected_branch",
        ]
        .contains(&key)
        {
            return Ok(Sql::Null);
        }
        return Err(invalid("Campo obligatorio."));
    }
    if ["estimate", "enabled", "favorite", "collapsed", "completed", "position"].contains(&key) {
        let n = value.as_i64().ok_or_else(|| invalid("Número inválido."))?;
        let is_bool = ["enabled", "favorite", "collapsed", "completed"].contains(&key);
        let max = if is_bool {
            1
        } else if key == "position" {
            1_000_000
        } else {
            100_000
        };
        if n < 0 || n > max {
            return Err(invalid("Número fuera de rango."));
        }
        return Ok(Sql::Integer(n));
    }
    let s = value.as_str().ok_or_else(|| invalid("Texto inválido."))?;
    if key == "repository_url" && s.trim().is_empty() {
        return Ok(Sql::Null);
    }
    if key == "selected_branch" && s.trim().is_empty() {
        return Ok(Sql::Null);
    }
    if key == "prefix" {
        return Ok(Sql::Text(domain::prefix(s)?));
    }
    if key == "name" || key == "title" {
        return Ok(Sql::Text(
            domain::required(s, if key == "title" { 240 } else { 120 })?.to_owned(),
        ));
    }
    if key == "category"
        && !["pending", "active", "completed", "cancelled", "custom"].contains(&s)
    {
        return Err(invalid("Categoría de columna inválida."));
    }
    if key == "item_type" && !["item", "criterion"].contains(&s) {
        return Err(invalid("Tipo de elemento inválido."));
    }
    let max = if key == "body" {
        500_000
    } else if key == "description" {
        50_000
    } else if key == "selected_branch" || key == "icon" {
        255
    } else {
        2048
    };
    if s.len() > max || s.contains('\0') {
        return Err(invalid("Texto demasiado largo o inválido."));
    }
    if key.ends_with("_date") && !valid_date(s) {
        return Err(invalid("Fecha inválida."));
    }
    if key.ends_with("_id") {
        domain::id(s)?;
    }
    if key == "repository_url" {
        crate::github::parse_repo(s)?;
    }
    if key == "color"
        && (s.len() != 7 || !s.starts_with('#') || !s[1..].bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err(invalid("Color inválido."));
    }
    if key == "archived_at" && !valid_date(s) {
        return Err(invalid("Fecha de archivo inválida."));
    }
    Ok(Sql::Text(s.to_owned()))
}

pub fn status_for_category(category: &str) -> &'static str {
    match category {
        "completed" => "completed",
        "cancelled" => "cancelled",
        "pending" => "pending",
        "active" | "custom" => "in_progress",
        _ => "backlog",
    }
}

fn category_for_status(status: &str) -> &'static str {
    match status {
        "completed" => "completed",
        "cancelled" => "cancelled",
        "backlog" | "pending" => "pending",
        _ => "active",
    }
}

pub fn log_task_activity(
    conn: &Connection,
    task_id: &str,
    project_id: &str,
    event_type: &str,
    summary: &str,
    meta: Value,
) -> AppResult<()> {
    conn.execute(
        "INSERT INTO task_activity(id,task_id,project_id,event_type,summary,meta) VALUES (?1,?2,?3,?4,?5,?6)",
        params![
            domain::new_id(),
            task_id,
            project_id,
            event_type,
            summary,
            meta.to_string()
        ],
    )?;
    Ok(())
}

fn rows(conn: &Connection, query: &str, args: &[&dyn rusqlite::ToSql]) -> AppResult<Vec<Value>> {
    let mut stmt = conn.prepare(query)?;
    let names: Vec<String> = stmt.column_names().iter().map(|s| s.to_string()).collect();
    let data = stmt
        .query_map(args, |r| {
            let mut obj = Map::new();
            for (i, name) in names.iter().enumerate() {
                let v = match r.get_ref(i)? {
                    ValueRef::Null => Value::Null,
                    ValueRef::Integer(n) => json!(n),
                    ValueRef::Real(n) => json!(n),
                    ValueRef::Text(s) => json!(String::from_utf8_lossy(s)),
                    ValueRef::Blob(_) => Value::Null,
                };
                obj.insert(name.clone(), v);
            }
            Ok(Value::Object(obj))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(data)
}

fn workspace_for(conn: &Connection, table: &str, id: &str) -> AppResult<String> {
    let sql = match table {
        "workspaces" => "SELECT id FROM workspaces WHERE id=?1".to_owned(),
        "projects" | "members" => format!("SELECT workspace_id FROM {table} WHERE id=?1"),
        _ => format!(
            "SELECT p.workspace_id FROM {table} t JOIN projects p ON p.id=t.project_id WHERE t.id=?1"
        ),
    };
    Ok(conn.query_row(&sql, [id], |r| r.get(0))?)
}

fn log(
    conn: &Connection,
    workspace: &str,
    kind: &str,
    id: &str,
    action: &str,
) -> AppResult<()> {
    conn.execute(
        "INSERT INTO activity_logs(id,workspace_id,entity_type,entity_id,action) VALUES (?1,?2,?3,?4,?5)",
        params![domain::new_id(), workspace, kind, id, action],
    )?;
    Ok(())
}

fn patch(conn: &Connection, table: &str, id: &str, values: &Map<String, Value>) -> AppResult<()> {
    let allowed = fields(table)?;
    let mut cols = Vec::new();
    let mut args = Vec::new();
    for (k, v) in values {
        if !allowed.contains(&k.as_str()) {
            return Err(invalid("Campo no permitido."));
        }
        cols.push(format!("{k}=?"));
        args.push(sql_value(k, v)?);
    }
    if !cols.is_empty() {
        args.push(Sql::Text(id.to_owned()));
        conn.execute(
            &format!("UPDATE {table} SET {} WHERE id=?", cols.join(",")),
            params_from_iter(args),
        )?;
    }
    Ok(())
}

fn active_parent(conn: &Connection, table: &str, id: &str) -> AppResult<()> {
    exists(conn, table, id)?;
    let query = if table == "workspaces" {
        "SELECT archived_at IS NULL FROM workspaces WHERE id=?1"
    } else {
        "SELECT p.archived_at IS NULL AND p.status!='archived' AND w.archived_at IS NULL FROM projects p JOIN workspaces w ON p.workspace_id=w.id WHERE p.id=?1"
    };
    if !conn.query_row(query, [id], |r| r.get::<_, bool>(0))? {
        return Err(invalid("El contenedor está archivado."));
    }
    Ok(())
}

fn apply_rules(conn: &Connection, id: &str, previous: Option<&str>) -> AppResult<()> {
    let (project, status): (String, String) = conn.query_row(
        "SELECT project_id,status FROM tasks WHERE id=?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if previous == Some(status.as_str()) {
        return Ok(());
    }
    let result: Option<String> = conn
        .query_row(
            "SELECT action_priority FROM rules WHERE project_id=?1 AND trigger_status=?2 AND enabled=1 ORDER BY id LIMIT 1",
            params![project, status],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(priority) = result {
        conn.execute(
            "UPDATE tasks SET priority=?2 WHERE id=?1",
            params![id, priority],
        )?;
        let w = workspace_for(conn, "tasks", id)?;
        log(conn, &w, "tasks", id, "automation")?;
        log_task_activity(
            conn,
            id,
            &project,
            "priority_changed",
            &format!("Prioridad ajustada automáticamente a {priority}"),
            json!({"priority": priority, "automation": true}),
        )?;
    }
    Ok(())
}

fn insert_template_columns(conn: &Connection, project_id: &str, template: &str) -> AppResult<()> {
    let defs: &[(&str, &str, &str)] = match template {
        "empty" => &[],
        "kanban" => &[
            ("Pendiente", "pending", "#3b82f6"),
            ("En progreso", "active", "#6366f1"),
            ("Completado", "completed", "#16a34a"),
        ],
        "release" => &[
            ("Planificación", "pending", "#64748b"),
            ("Desarrollo", "active", "#6366f1"),
            ("Compilación", "active", "#d97706"),
            ("Pruebas", "active", "#0d9488"),
            ("Publicación", "completed", "#16a34a"),
        ],
        "software" => &[
            ("Backlog", "pending", "#64748b"),
            ("Fases pendientes", "pending", "#3b82f6"),
            ("En desarrollo", "active", "#6366f1"),
            ("En pruebas", "active", "#0d9488"),
            ("Fases terminadas", "completed", "#16a34a"),
        ],
        _ => return Err(invalid("Plantilla desconocida.")),
    };
    for (idx, (name, category, color)) in defs.iter().enumerate() {
        conn.execute(
            "INSERT INTO project_columns(id,project_id,name,color,position,category) VALUES (?1,?2,?3,?4,?5,?6)",
            params![
                domain::new_id(),
                project_id,
                name,
                color,
                idx as i64,
                category
            ],
        )?;
    }
    Ok(())
}

pub fn snapshot(db: &Database) -> AppResult<Value> {
    db.with_connection(|conn| {
        let mut data = Map::new();
        for table in TABLES {
            let query = if *table == "tasks" {
                "SELECT * FROM (SELECT * FROM tasks ORDER BY updated_at DESC, id DESC LIMIT 500) ORDER BY position, number"
                    .to_owned()
            } else {
                let suffix = match *table {
                    "activity_logs" => " ORDER BY created_at DESC LIMIT 500",
                    "project_columns" => " ORDER BY position, created_at",
                    "task_checklist_items" => " ORDER BY position, created_at, id",
                    "task_activity" => " ORDER BY created_at DESC, id DESC LIMIT 500",
                    "github_commits" => " ORDER BY committed_at DESC, created_at DESC LIMIT 1000",
                    _ => "",
                };
                format!("SELECT * FROM {table}{suffix}")
            };
            data.insert(table.to_string(), json!(rows(conn, &query, &[])?));
        }
        let settings = rows(conn, "SELECT key,value FROM app_settings", &[])?;
        let mut map = Map::new();
        for row in settings {
            if let (Some(k), Some(v)) = (row["key"].as_str(), row["value"].as_str()) {
                map.insert(k.to_owned(), json!(v));
            }
        }
        data.insert("settings".into(), Value::Object(map));
        Ok(Value::Object(data))
    })
}

pub fn save(
    db: &Database,
    table: &str,
    id: Option<String>,
    scope: Option<String>,
    values: Value,
) -> AppResult<String> {
    save_with_labels(db, table, id, scope, values, None)
}

pub fn save_with_labels(
    db: &Database,
    table: &str,
    id: Option<String>,
    scope: Option<String>,
    values: Value,
    labels: Option<Vec<String>>,
) -> AppResult<String> {
    save_with_checklist(db, table, id, scope, values, labels, None)
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ChecklistEntry {
    pub id: Option<String>,
    pub title: String,
    pub completed: bool,
    pub item_type: String,
}

#[derive(Debug, Deserialize)]
pub struct ChecklistChange {
    pub before: Vec<ChecklistEntry>,
    pub after: Vec<ChecklistEntry>,
}

pub fn save_with_checklist(
    db: &Database,
    table: &str,
    id: Option<String>,
    scope: Option<String>,
    values: Value,
    labels: Option<Vec<String>>,
    checklist: Option<ChecklistChange>,
) -> AppResult<String> {
    db.with_connection(|conn| {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = save_with_checklist_tx(&tx, table, id, scope, values, labels, checklist)?;
        tx.commit()?;
        Ok(result)
    })
}

pub(crate) fn save_with_checklist_tx(
    tx: &rusqlite::Transaction<'_>,
    table: &str,
    id: Option<String>,
    scope: Option<String>,
    values: Value,
    labels: Option<Vec<String>>,
    checklist: Option<ChecklistChange>,
) -> AppResult<String> {
    if checklist.is_some() && table != "tasks" {
        return Err(invalid("Los ítems solo corresponden a tareas."));
    }
    if labels.is_some() && table != "tasks" {
        return Err(invalid("Las etiquetas solo corresponden a tareas."));
    }
    let allowed = fields(table)?;
    let values = values
        .as_object()
        .ok_or_else(|| invalid("Datos inválidos."))?;
    for (k, v) in values {
        if !allowed.contains(&k.as_str()) {
            return Err(invalid("Campo no permitido."));
        }
        sql_value(k, v)?;
    }

        let creating = id.is_none();
        let id = id.unwrap_or_else(domain::new_id);
        let mut old_task: Option<(String, String, String, String, Option<String>)> = None;

        if creating {
            let p = scope.as_deref().unwrap_or("");
            if let Some(col) = parent(table) {
                active_parent(
                    &tx,
                    if col == "workspace_id" {
                        "workspaces"
                    } else {
                        "projects"
                    },
                    p,
                )?;
            }
            match table {
                "workspaces" => {
                    tx.execute(
                        "INSERT INTO workspaces(id,name) VALUES (?1,?2)",
                        params![id, text(values, "name")?],
                    )?;
                }
                "projects" => {
                    tx.execute(
                        "INSERT INTO projects(id,workspace_id,name,prefix) VALUES (?1,?2,?3,?4)",
                        params![
                            id,
                            p,
                            text(values, "name")?,
                            domain::prefix(text(values, "prefix")?)?
                        ],
                    )?;
                    tx.execute("INSERT INTO project_sequences(project_id) VALUES (?1)", [&id])?;
                }
                "project_columns" => {
                    let pos: i64 = match values.get("position").and_then(Value::as_i64) {
                        Some(n) => n,
                        None => tx.query_row(
                            "SELECT coalesce(max(position),-1)+1 FROM project_columns WHERE project_id=?1",
                            [p],
                            |r| r.get(0),
                        )?,
                    };
                    tx.execute(
                        "INSERT INTO project_columns(id,project_id,name,position) VALUES (?1,?2,?3,?4)",
                        params![id, p, text(values, "name")?, pos],
                    )?;
                }
                "tasks" => {
                    let n: i64 = tx.query_row(
                        "SELECT next_number FROM project_sequences WHERE project_id=?1",
                        [p],
                        |r| r.get(0),
                    )?;
                    let next = n.checked_add(1).ok_or_else(|| invalid("Secuencia agotada."))?;
                    let requested_col = values
                        .get("column_id")
                        .and_then(Value::as_str)
                        .map(|s| s.to_owned());
                    let pos: i64 = if let Some(ref cid) = requested_col {
                        tx.query_row(
                            "SELECT coalesce(max(position),-1)+1 FROM tasks WHERE project_id=?1 AND column_id=?2",
                            params![p, cid],
                            |r| r.get(0),
                        )?
                    } else {
                        tx.query_row(
                            "SELECT coalesce(max(position),-1)+1 FROM tasks WHERE project_id=?1",
                            [p],
                            |r| r.get(0),
                        )?
                    };
                    tx.execute(
                        "INSERT INTO tasks(id,project_id,number,title,position) VALUES (?1,?2,?3,?4,?5)",
                        params![id, p, n, text(values, "title")?, pos],
                    )?;
                    tx.execute(
                        "UPDATE project_sequences SET next_number=?2 WHERE project_id=?1",
                        params![p, next],
                    )?;
                }
                "cycles" => {
                    tx.execute(
                        "INSERT INTO cycles(id,project_id,name,start_date,end_date) VALUES (?1,?2,?3,?4,?5)",
                        params![
                            id,
                            p,
                            text(values, "name")?,
                            text(values, "start_date")?,
                            text(values, "end_date")?
                        ],
                    )?;
                }
                "rules" => {
                    tx.execute(
                        "INSERT INTO rules(id,project_id,name,trigger_status,action_priority) VALUES (?1,?2,?3,?4,?5)",
                        params![
                            id,
                            p,
                            text(values, "name")?,
                            text(values, "trigger_status")?,
                            text(values, "action_priority")?
                        ],
                    )?;
                }
                "documents" => {
                    tx.execute(
                        "INSERT INTO documents(id,project_id,title) VALUES (?1,?2,?3)",
                        params![id, p, text(values, "title")?],
                    )?;
                }
                _ => {
                    let col = parent(table).ok_or_else(|| invalid("Contenedor inválido."))?;
                    tx.execute(
                        &format!("INSERT INTO {table}(id,{col},name) VALUES (?1,?2,?3)"),
                        params![id, p, text(values, "name")?],
                    )?;
                }
            }
        } else {
            exists(&tx, table, &id)?;
            if table == "tasks" {
                old_task = Some(tx.query_row(
                    "SELECT title,description,priority,status,column_id FROM tasks WHERE id=?1",
                    [&id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                )?);
            }
        }

        let previous_repo: Option<String> = if table == "projects" && !creating {
            tx.query_row(
                "SELECT repository_url FROM projects WHERE id=?1",
                [&id],
                |r| r.get(0),
            )?
        } else {
            None
        };

        patch(&tx, table, &id, values)?;

        if table == "projects" {
            if values.contains_key("status") {
                tx.execute(
                    "UPDATE projects SET archived_at=CASE WHEN status='archived' THEN coalesce(archived_at,date('now')) ELSE NULL END WHERE id=?1",
                    [&id],
                )?;
            }
            if values.contains_key("repository_url") {
                let current: Option<String> = tx.query_row(
                    "SELECT repository_url FROM projects WHERE id=?1",
                    [&id],
                    |r| r.get(0),
                )?;
                if previous_repo != current {
                    tx.execute("DELETE FROM github_cache WHERE project_id=?1", [&id])?;
                    if current.is_none() {
                        tx.execute("DELETE FROM github_repositories WHERE project_id=?1", [&id])?;
                        tx.execute("UPDATE projects SET selected_branch=NULL WHERE id=?1", [&id])?;
                    }
                }
            }
        }

        if table == "tasks" {
            let (project, status, priority, title, description, col_id): (
                String,
                String,
                String,
                String,
                String,
                Option<String>,
            ) = tx.query_row(
                "SELECT project_id,status,priority,title,description,column_id FROM tasks WHERE id=?1",
                [&id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                },
            )?;

            // Resolve column_id and sync status cleanly.
            let mut effective_col = col_id.clone();
            if creating && effective_col.is_none() {
                let target_cat = category_for_status(&status);
                effective_col = tx
                    .query_row(
                        "SELECT id FROM project_columns WHERE project_id=?1 AND archived_at IS NULL AND category=?2 ORDER BY position LIMIT 1",
                        params![project, target_cat],
                        |r| r.get::<_, String>(0),
                    )
                    .optional()?
                    .or_else(|| {
                        tx.query_row(
                            "SELECT id FROM project_columns WHERE project_id=?1 AND archived_at IS NULL ORDER BY position LIMIT 1",
                            [&project],
                            |r| r.get::<_, String>(0),
                        )
                        .optional()
                        .ok()
                        .flatten()
                    });
                if let Some(ref cid) = effective_col {
                    tx.execute(
                        "UPDATE tasks SET column_id=?2 WHERE id=?1",
                        params![id, cid],
                    )?;
                }
            }

            let old_status = old_task.as_ref().map(|t| t.3.as_str());
            let old_col_id = old_task.as_ref().and_then(|t| t.4.as_deref());

            // If column_id was provided or changed, align status with the column's semantic category.
            if let Some(ref cid) = effective_col {
                if creating || old_col_id != Some(cid.as_str()) {
                    let (col_name, cat): (String, String) = tx.query_row(
                        "SELECT name,category FROM project_columns WHERE id=?1 AND project_id=?2",
                        params![cid, project],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )?;
                    let derived = status_for_category(&cat);
                    if derived != status {
                        tx.execute(
                            "UPDATE tasks SET status=?2 WHERE id=?1",
                            params![id, derived],
                        )?;
                    }
                    if !creating && old_col_id != Some(cid.as_str()) {
                        let new_pos: i64 = tx.query_row(
                            "SELECT coalesce(max(position),-1)+1 FROM tasks WHERE project_id=?1 AND column_id=?2 AND id!=?3",
                            params![project, cid, id],
                            |r| r.get(0),
                        )?;
                        tx.execute(
                            "UPDATE tasks SET position=?2 WHERE id=?1",
                            params![id, new_pos],
                        )?;
                        log_task_activity(
                            &tx,
                            &id,
                            &project,
                            "moved",
                            &format!("Movida a {col_name}"),
                            json!({"to_column": col_name, "category": cat}),
                        )?;
                    }
                    if creating {
                        log_task_activity(
                            &tx,
                            &id,
                            &project,
                            "created",
                            &format!("Tarjeta creada en {col_name}"),
                            json!({"column": col_name}),
                        )?;
                    }
                }
            } else if creating {
                log_task_activity(&tx, &id, &project, "created", "Tarjeta creada", json!({}))?;
            }

            if !creating {
                if let Some((old_title, old_desc, old_prio, _, _)) = &old_task {
                    if old_prio != &priority {
                        log_task_activity(
                            &tx,
                            &id,
                            &project,
                            "priority_changed",
                            &format!("Prioridad cambiada de {old_prio} a {priority}"),
                            json!({"from": old_prio, "to": priority}),
                        )?;
                    }
                    if old_title != &title || old_desc != &description {
                        log_task_activity(
                            &tx,
                            &id,
                            &project,
                            "updated",
                            "Detalles de tarjeta actualizados",
                            json!({}),
                        )?;
                    }
                }
            }

            if let Some(labels) = labels {
                write_labels(&tx, &id, labels)?;
            }
            if let Some(change) = checklist {
                if scope.as_deref() != Some(project.as_str()) {
                    return Err(invalid("La tarea no pertenece al proyecto seleccionado."));
                }
                active_parent(&tx, "projects", &project)?;
                write_checklist(&tx, &id, &project, change)?;
            }
            apply_rules(&tx, &id, old_status)?;
        }

        let w = workspace_for(&tx, table, &id)?;
        log(&tx, &w, table, &id, if creating { "created" } else { "updated" })?;
        Ok(id)
}

pub fn create_project_with_template(
    db: &Database,
    workspace: &str,
    name: &str,
    prefix: &str,
    description: Option<String>,
    icon: Option<String>,
    color: Option<String>,
    repository_url: Option<String>,
    template: &str,
) -> AppResult<String> {
    let prefix = domain::prefix(prefix)?;
    let name = domain::required(name, 120)?.to_owned();
    let desc = description.unwrap_or_default();
    if desc.len() > 50_000 || desc.contains('\0') {
        return Err(invalid("Descripción inválida."));
    }
    let icon = icon.unwrap_or_else(|| "folder".to_owned());
    let color = color.unwrap_or_else(|| "#635bff".to_owned());
    if color.len() != 7
        || !color.starts_with('#')
        || !color[1..].bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(invalid("Color inválido."));
    }
    let parsed_repo = match repository_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => {
            let (owner, rname) = crate::github::parse_repo(raw)?;
            Some((raw.to_owned(), owner, rname))
        }
        None => None,
    };

    db.with_connection(|conn| {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        active_parent(&tx, "workspaces", workspace)?;
        let id = domain::new_id();
        let repo_col = parsed_repo
            .as_ref()
            .map(|(_, o, r)| format!("https://github.com/{o}/{r}"));
        tx.execute(
            "INSERT INTO projects(id,workspace_id,name,prefix,description,icon,color,status,repository_url) VALUES (?1,?2,?3,?4,?5,?6,?7,'active',?8)",
            params![id, workspace, name, prefix, desc, icon, color, repo_col],
        )?;
        tx.execute("INSERT INTO project_sequences(project_id) VALUES (?1)", [&id])?;
        insert_template_columns(&tx, &id, template)?;

        if let Some((_, owner, rname)) = parsed_repo {
            let full = format!("{owner}/{rname}");
            let url = format!("https://github.com/{full}");
            tx.execute(
                "INSERT INTO github_repositories(id,project_id,owner,name,full_name,url,default_branch,selected_branch) VALUES (?1,?2,?3,?4,?5,?6,'main','main')",
                params![domain::new_id(), id, owner, rname, full, url],
            )?;
        }

        log(&tx, workspace, "projects", &id, "created")?;
        tx.commit()?;
        Ok(id)
    })
}

fn next_copy_prefix(conn: &Connection, workspace: &str, base: &str) -> AppResult<String> {
    let trimmed: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(8)
        .collect::<String>()
        .to_ascii_uppercase();
    let stem = if trimmed.len() >= 2 {
        trimmed
    } else {
        "CPY".to_owned()
    };
    for i in 2..=999 {
        let candidate = format!("{}{}", &stem[..stem.len().min(9)], i);
        let taken: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE workspace_id=?1 AND prefix=?2)",
            params![workspace, candidate],
            |r| r.get(0),
        )?;
        if !taken {
            return Ok(candidate);
        }
    }
    Err(invalid("No hay prefijos disponibles para duplicar."))
}

pub fn duplicate_project(db: &Database, id: &str) -> AppResult<String> {
    domain::id(id)?;
    db.with_connection(|conn| {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        exists(&tx, "projects", id)?;
        let (ws, name, prefix, desc, icon, color, priority): (
            String,
            String,
            String,
            String,
            String,
            String,
            String,
        ) = tx.query_row(
            "SELECT workspace_id,name,prefix,description,icon,color,priority FROM projects WHERE id=?1",
            [id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        )?;
        active_parent(&tx, "workspaces", &ws)?;
        let new_id = domain::new_id();
        let new_prefix = next_copy_prefix(&tx, &ws, &prefix)?;
        let new_name: String = format!("{} (copia)", name.chars().take(110).collect::<String>());
        tx.execute(
            "INSERT INTO projects(id,workspace_id,name,prefix,description,icon,color,status,priority) VALUES (?1,?2,?3,?4,?5,?6,?7,'active',?8)",
            params![new_id, ws, new_name, new_prefix, desc, icon, color, priority],
        )?;
        tx.execute(
            "INSERT INTO project_sequences(project_id,next_number) VALUES (?1,1)",
            [&new_id],
        )?;

        let mut col_map = std::collections::HashMap::<String, String>::new();
        {
            let mut stmt = tx.prepare(
                "SELECT id,name,description,color,position,category,collapsed FROM project_columns WHERE project_id=?1 AND archived_at IS NULL ORDER BY position",
            )?;
            let cols = stmt
                .query_map([id], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, i64>(6)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            for (old_cid, cname, cdesc, ccolor, pos, cat, collapsed) in cols {
                let ncid = domain::new_id();
                tx.execute(
                    "INSERT INTO project_columns(id,project_id,name,description,color,position,category,collapsed) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                    params![ncid, new_id, cname, cdesc, ccolor, pos, cat, collapsed],
                )?;
                col_map.insert(old_cid, ncid);
            }
        }

        let mut label_map = std::collections::HashMap::<String, String>::new();
        {
            let mut stmt = tx.prepare("SELECT id,name,color FROM labels WHERE project_id=?1")?;
            let labels = stmt
                .query_map([id], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            for (old_lid, lname, lcolor) in labels {
                let nlid = domain::new_id();
                tx.execute(
                    "INSERT INTO labels(id,project_id,name,color) VALUES (?1,?2,?3,?4)",
                    params![nlid, new_id, lname, lcolor],
                )?;
                label_map.insert(old_lid, nlid);
            }
        }

        let mut next_num = 1_i64;
        {
            let mut stmt = tx.prepare(
                "SELECT id,title,description,status,priority,kind,estimate,due_date,position,column_id FROM tasks WHERE project_id=?1 AND archived_at IS NULL ORDER BY number",
            )?;
            let tasks = stmt
                .query_map([id], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, Option<i64>>(6)?,
                        r.get::<_, Option<String>>(7)?,
                        r.get::<_, i64>(8)?,
                        r.get::<_, Option<String>>(9)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            for (old_tid, title, tdesc, tstatus, tprio, tkind, est, due, pos, old_cid) in tasks {
                let ntid = domain::new_id();
                let mapped_cid = old_cid.and_then(|c| col_map.get(&c).cloned());
                tx.execute(
                    "INSERT INTO tasks(id,project_id,number,title,description,status,priority,kind,estimate,due_date,position,column_id) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
                    params![
                        ntid, new_id, next_num, title, tdesc, tstatus, tprio, tkind, est, due, pos, mapped_cid
                    ],
                )?;
                next_num += 1;

                let mut cl_stmt = tx.prepare(
                    "SELECT title,completed,position,item_type FROM task_checklist_items WHERE task_id=?1 ORDER BY position,created_at,id",
                )?;
                let cl_items = cl_stmt
                    .query_map([&old_tid], |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, i64>(1)?,
                            r.get::<_, i64>(2)?,
                            r.get::<_, String>(3)?,
                        ))
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                for (ctitle, ccomp, cpos, item_type) in cl_items {
                    tx.execute(
                        "INSERT INTO task_checklist_items(id,task_id,project_id,title,completed,position,item_type) VALUES (?1,?2,?3,?4,?5,?6,?7)",
                        params![domain::new_id(), ntid, new_id, ctitle, ccomp, cpos, item_type],
                    )?;
                }

                let mut tl_stmt = tx.prepare("SELECT label_id FROM task_labels WHERE task_id=?1")?;
                let tl_items = tl_stmt
                    .query_map([&old_tid], |r| r.get::<_, String>(0))?
                    .collect::<Result<Vec<_>, _>>()?;
                for old_lid in tl_items {
                    if let Some(nlid) = label_map.get(&old_lid) {
                        tx.execute(
                            "INSERT INTO task_labels(task_id,label_id,project_id) VALUES (?1,?2,?3)",
                            params![ntid, nlid, new_id],
                        )?;
                    }
                }
            }
        }
        tx.execute(
            "UPDATE project_sequences SET next_number=?2 WHERE project_id=?1",
            params![new_id, next_num],
        )?;
        log(&tx, &ws, "projects", &new_id, "created")?;
        tx.commit()?;
        Ok(new_id)
    })
}

pub fn toggle_project_favorite(db: &Database, id: &str, favorite: bool) -> AppResult<()> {
    domain::id(id)?;
    db.with_connection(|conn| {
        exists(conn, "projects", id)?;
        conn.execute(
            "UPDATE projects SET favorite=?2 WHERE id=?1",
            params![id, if favorite { 1 } else { 0 }],
        )?;
        Ok(())
    })
}

pub fn reorder_columns(db: &Database, project_id: &str, ordered_ids: Vec<String>) -> AppResult<()> {
    domain::id(project_id)?;
    db.with_connection(|conn| {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        active_parent(&tx, "projects", project_id)?;
        for cid in &ordered_ids {
            domain::id(cid)?;
            let belongs: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM project_columns WHERE id=?1 AND project_id=?2)",
                params![cid, project_id],
                |r| r.get(0),
            )?;
            if !belongs {
                return Err(invalid("La columna no pertenece al proyecto."));
            }
        }
        for (idx, cid) in ordered_ids.iter().enumerate() {
            tx.execute(
                "UPDATE project_columns SET position=?2 WHERE id=?1",
                params![cid, idx as i64],
            )?;
        }
        tx.commit()?;
        Ok(())
    })
}

pub fn duplicate_column(db: &Database, id: &str) -> AppResult<String> {
    domain::id(id)?;
    db.with_connection(|conn| {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        exists(&tx, "project_columns", id)?;
        let (project_id, name, desc, color, pos, cat): (
            String,
            String,
            String,
            String,
            i64,
            String,
        ) = tx.query_row(
            "SELECT project_id,name,description,color,position,category FROM project_columns WHERE id=?1",
            [id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )?;
        active_parent(&tx, "projects", &project_id)?;
        tx.execute(
            "UPDATE project_columns SET position=position+1 WHERE project_id=?1 AND position>?2",
            params![project_id, pos],
        )?;
        let new_id = domain::new_id();
        let copy_name: String = format!("{} (copia)", name.chars().take(110).collect::<String>());
        tx.execute(
            "INSERT INTO project_columns(id,project_id,name,description,color,position,category) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![new_id, project_id, copy_name, desc, color, pos + 1, cat],
        )?;
        let w = workspace_for(&tx, "project_columns", &new_id)?;
        log(&tx, &w, "project_columns", &new_id, "created")?;
        tx.commit()?;
        Ok(new_id)
    })
}

pub fn delete_column_with_transfer(
    db: &Database,
    id: &str,
    target_column_id: Option<String>,
) -> AppResult<()> {
    domain::id(id)?;
    db.with_connection(|conn| {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        exists(&tx, "project_columns", id)?;
        let (project_id, old_name, old_cat): (String, String, String) = tx.query_row(
            "SELECT project_id,name,category FROM project_columns WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        active_parent(&tx, "projects", &project_id)?;
        let task_ids: Vec<String> = {
            let mut stmt = tx.prepare(
                "SELECT id FROM tasks WHERE column_id=?1 ORDER BY position,number",
            )?;
            let rows = stmt.query_map([id], |r| r.get::<_, String>(0))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };

        if !task_ids.is_empty() {
            let target = target_column_id.ok_or_else(|| {
                invalid("La columna contiene tarjetas. Selecciona otra columna para trasladarlas antes de eliminarla.")
            })?;
            domain::id(&target)?;
            if target == id {
                return Err(invalid("La columna de destino debe ser distinta."));
            }
            let (target_name, target_cat): (String, String) = tx
                .query_row(
                    "SELECT name,category FROM project_columns WHERE id=?1 AND project_id=?2 AND archived_at IS NULL",
                    params![target, project_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(|_| invalid("Columna de destino no válida."))?;
            let new_status = status_for_category(&target_cat);
            let mut next_pos: i64 = tx.query_row(
                "SELECT coalesce(max(position),-1)+1 FROM tasks WHERE project_id=?1 AND column_id=?2",
                params![project_id, target],
                |r| r.get(0),
            )?;
            for tid in task_ids {
                tx.execute(
                    "UPDATE tasks SET column_id=?2,status=?3,position=?4 WHERE id=?1",
                    params![tid, target, new_status, next_pos],
                )?;
                next_pos += 1;
                log_task_activity(
                    &tx,
                    &tid,
                    &project_id,
                    "moved",
                    &format!("Trasladada de {old_name} a {target_name}"),
                    json!({"from_column": old_name, "to_column": target_name}),
                )?;
                if old_cat != "completed" && target_cat == "completed" {
                    log_task_activity(
                        &tx,
                        &tid,
                        &project_id,
                        "completed",
                        &format!("Marcada como completada en {target_name}"),
                        json!({"column": target_name}),
                    )?;
                } else if old_cat == "completed" && target_cat != "completed" {
                    log_task_activity(
                        &tx,
                        &tid,
                        &project_id,
                        "reopened",
                        &format!("Reabierta en {target_name}"),
                        json!({"column": target_name}),
                    )?;
                }
            }
        }

        let w = workspace_for(&tx, "project_columns", id)?;
        log(&tx, &w, "project_columns", id, "deleted")?;
        tx.execute("DELETE FROM project_columns WHERE id=?1", [id])?;
        tx.commit()?;
        Ok(())
    })
}

pub fn remove(db: &Database, table: &str, id: &str) -> AppResult<()> {
    if table == "project_columns" {
        return delete_column_with_transfer(db, id, None);
    }
    fields(table)?;
    db.with_connection(|conn| {
        let tx = conn.transaction()?;
        exists(&tx, table, id)?;
        let w = workspace_for(&tx, table, id)?;
        if table != "workspaces" {
            log(&tx, &w, table, id, "deleted")?;
        }
        tx.execute(&format!("DELETE FROM {table} WHERE id=?1"), [id])?;
        tx.commit()?;
        Ok(())
    })
}

pub fn move_task_to_column(
    db: &Database,
    id: &str,
    column_id: &str,
    before: Option<String>,
) -> AppResult<()> {
    domain::id(id)?;
    domain::id(column_id)?;
    if let Some(ref b) = before {
        domain::id(b)?;
    }
    db.with_connection(|conn| {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (p, old_status, old_col_id): (String, String, Option<String>) = tx
            .query_row(
                "SELECT project_id,status,column_id FROM tasks WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(|_| missing())?;
        active_parent(&tx, "projects", &p)?;

        let (col_name, col_cat): (String, String) = tx
            .query_row(
                "SELECT name,category FROM project_columns WHERE id=?1 AND project_id=?2 AND archived_at IS NULL",
                params![column_id, p],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|_| invalid("Columna de destino no válida para este proyecto."))?;

        let old_col_info: Option<(String, String)> = if let Some(ref ocid) = old_col_id {
            tx.query_row(
                "SELECT name,category FROM project_columns WHERE id=?1",
                [ocid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
        } else {
            None
        };

        let mut order = {
            let mut stmt = tx.prepare(
                "SELECT id FROM tasks WHERE project_id=?1 AND column_id=?2 AND id!=?3 ORDER BY position,number",
            )?;
            let result = stmt
                .query_map(params![p, column_id, id], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            result
        };

        let index = match before {
            Some(ref b) => order
                .iter()
                .position(|v| v == b)
                .ok_or_else(|| invalid("Destino no válido."))?,
            None => order.len(),
        };
        order.insert(index, id.to_owned());

        let new_status = status_for_category(&col_cat);
        for (i, key) in order.iter().enumerate() {
            if key == id {
                tx.execute(
                    "UPDATE tasks SET column_id=?2,status=?3,position=?4 WHERE id=?1",
                    params![key, column_id, new_status, i as i64],
                )?;
            } else {
                tx.execute(
                    "UPDATE tasks SET position=?2 WHERE id=?1",
                    params![key, i as i64],
                )?;
            }
        }

        if old_col_id.as_deref() != Some(column_id) {
            let from_name = old_col_info
                .as_ref()
                .map(|(n, _)| n.as_str())
                .unwrap_or("Sin columna");
            let from_cat = old_col_info
                .as_ref()
                .map(|(_, c)| c.as_str())
                .unwrap_or_else(|| category_for_status(&old_status));
            log_task_activity(
                &tx,
                id,
                &p,
                "moved",
                &format!("Movida de {from_name} a {col_name}"),
                json!({"from_column": from_name, "to_column": col_name}),
            )?;
            if from_cat != "completed" && col_cat == "completed" {
                log_task_activity(
                    &tx,
                    id,
                    &p,
                    "completed",
                    &format!("Completada en {col_name}"),
                    json!({"column": col_name}),
                )?;
            } else if from_cat == "completed" && col_cat != "completed" {
                log_task_activity(
                    &tx,
                    id,
                    &p,
                    "reopened",
                    &format!("Reabierta en {col_name}"),
                    json!({"column": col_name}),
                )?;
            }
        }

        apply_rules(&tx, id, Some(&old_status))?;
        let w = workspace_for(&tx, "tasks", id)?;
        log(&tx, &w, "tasks", id, "moved")?;
        tx.commit()?;
        Ok(())
    })
}

pub fn move_task(
    db: &Database,
    id: &str,
    status: &str,
    before: Option<String>,
) -> AppResult<()> {
    if ![
        "backlog",
        "pending",
        "in_progress",
        "review",
        "testing",
        "completed",
        "cancelled",
    ]
    .contains(&status)
    {
        return Err(invalid("Estado inválido."));
    }
    let matching_col: Option<String> = db.with_connection(|conn| {
        let p: String = conn.query_row("SELECT project_id FROM tasks WHERE id=?1", [id], |r| r.get(0))?;
        let cat = category_for_status(status);
        Ok(conn
            .query_row(
                "SELECT id FROM project_columns WHERE project_id=?1 AND archived_at IS NULL AND category=?2 ORDER BY position LIMIT 1",
                params![p, cat],
                |r| r.get::<_, String>(0),
            )
            .optional()?)
    })?;
    if let Some(col_id) = matching_col {
        return move_task_to_column(db, id, &col_id, before);
    }

    db.with_connection(|conn| {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (p, old): (String, String) = tx.query_row(
            "SELECT project_id,status FROM tasks WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        active_parent(&tx, "projects", &p)?;
        let mut order = {
            let mut stmt = tx.prepare(
                "SELECT id FROM tasks WHERE project_id=?1 AND status=?2 AND id!=?3 ORDER BY position,number",
            )?;
            let result = stmt
                .query_map(params![p, status, id], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            result
        };
        let index = match before {
            Some(ref b) => order
                .iter()
                .position(|v| v == b)
                .ok_or_else(|| invalid("Destino no válido."))?,
            None => order.len(),
        };
        order.insert(index, id.to_owned());
        for (i, key) in order.iter().enumerate() {
            tx.execute(
                "UPDATE tasks SET status=?2,position=?3 WHERE id=?1",
                params![key, status, i as i64],
            )?;
        }
        apply_rules(&tx, id, Some(&old))?;
        let w = workspace_for(&tx, "tasks", id)?;
        log(&tx, &w, "tasks", id, "moved")?;
        tx.commit()?;
        Ok(())
    })
}

// The editor sends a before/after snapshot only when the checklist changed.
// Refuse stale edits so a background team sync cannot be silently overwritten.
fn write_checklist(
    conn: &Connection,
    task: &str,
    project: &str,
    change: ChecklistChange,
) -> AppResult<()> {
    let current = {
        let mut stmt = conn.prepare(
            "SELECT id,title,completed,item_type FROM task_checklist_items WHERE task_id=?1 AND project_id=?2 ORDER BY position,created_at,id",
        )?;
        let rows = stmt.query_map(params![task, project], |r| {
            Ok(ChecklistEntry { id: Some(r.get(0)?), title: r.get(1)?, completed: r.get::<_, i64>(2)? == 1, item_type: r.get(3)? })
        })?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    if current != change.before {
        return Err(invalid("Los ítems cambiaron desde que abriste la tarea. Cierra y vuelve a abrir para revisar los cambios."));
    }
    if change.after.len() > 1000 {
        return Err(invalid("Se permiten como máximo 1000 ítems y criterios por tarea."));
    }
    let mut seen = HashSet::new();
    let mut after = change.after;
    for entry in &mut after {
        entry.title = domain::required(&entry.title, 240)?.to_owned();
        if !["item", "criterion"].contains(&entry.item_type.as_str()) {
            return Err(invalid("Tipo de elemento inválido."));
        }
        if let Some(id) = &entry.id {
            domain::id(id)?;
            if !seen.insert(id.clone()) || !current.iter().any(|r| r.id.as_ref() == Some(id)) {
                return Err(invalid("Elemento duplicado o de otra tarea."));
            }
        }
    }
    for old in &current {
        let id = old.id.as_deref().ok_or_else(missing)?;
        if !seen.contains(id) {
            conn.execute("DELETE FROM task_checklist_items WHERE id=?1 AND task_id=?2 AND project_id=?3", params![id,task,project])?;
            log_task_activity(conn,task,project,"checklist_removed",&format!("Elemento eliminado: {}",old.title),json!({"item_type":old.item_type}))?;
        }
    }
    for (index, entry) in after.iter().enumerate() {
        let position = index as i64;
        let completed = if entry.completed { 1_i64 } else { 0_i64 };
        if let Some(id) = &entry.id {
            let old = current.iter().find(|r|r.id.as_ref()==Some(id)).ok_or_else(missing)?;
            if old != entry {
                conn.execute("UPDATE task_checklist_items SET title=?2,completed=?3,item_type=?4,position=?5 WHERE id=?1 AND task_id=?6 AND project_id=?7",
                    params![id,entry.title,completed,entry.item_type,position,task,project])?;
                let event = if old.completed != entry.completed { "checklist_toggled" } else { "checklist_updated" };
                log_task_activity(conn,task,project,event,&format!("{}: {}",if entry.completed {"Elemento completado"} else {"Elemento pendiente"},entry.title),json!({"item_type":entry.item_type,"completed":entry.completed}))?;
            } else {
                conn.execute("UPDATE task_checklist_items SET position=?2 WHERE id=?1 AND task_id=?3 AND project_id=?4 AND position!=?2",params![id,position,task,project])?;
            }
        } else {
            conn.execute("INSERT INTO task_checklist_items(id,task_id,project_id,title,completed,position,item_type) VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![domain::new_id(),task,project,entry.title,completed,position,entry.item_type])?;
            log_task_activity(conn,task,project,"checklist_added",&format!("Elemento añadido: {}",entry.title),json!({"item_type":entry.item_type,"completed":entry.completed}))?;
        }
    }
    Ok(())
}

pub fn save_checklist_item(
    db: &Database,
    id: Option<String>,
    task_id: String,
    title: Option<String>,
    completed: Option<bool>,
) -> AppResult<String> {
    domain::id(&task_id)?;
    db.with_connection(|conn| {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let project_id: String = tx
            .query_row("SELECT project_id FROM tasks WHERE id=?1", [&task_id], |r| r.get(0))
            .map_err(|_| missing())?;
        active_parent(&tx, "projects", &project_id)?;

        if let Some(item_id) = id {
            domain::id(&item_id)?;
            let (old_title, old_comp): (String, i64) = tx
                .query_row(
                    "SELECT title,completed FROM task_checklist_items WHERE id=?1 AND task_id=?2",
                    params![item_id, task_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(|_| missing())?;
            if let Some(ref t) = title {
                let clean = domain::required(t, 240)?;
                tx.execute(
                    "UPDATE task_checklist_items SET title=?2 WHERE id=?1",
                    params![item_id, clean],
                )?;
            }
            if let Some(comp) = completed {
                let val = if comp { 1_i64 } else { 0_i64 };
                tx.execute(
                    "UPDATE task_checklist_items SET completed=?2 WHERE id=?1",
                    params![item_id, val],
                )?;
                if val != old_comp {
                    log_task_activity(
                        &tx,
                        &task_id,
                        &project_id,
                        "checklist_toggled",
                        &format!(
                            "Checklist {}: {}",
                            if comp { "completado" } else { "pendiente" },
                            title.as_deref().unwrap_or(&old_title)
                        ),
                        json!({"completed": comp}),
                    )?;
                }
            }
            tx.commit()?;
            Ok(item_id)
        } else {
            let raw_title = title.ok_or_else(|| invalid("El título del elemento es obligatorio."))?;
            let clean = domain::required(&raw_title, 240)?;
            let pos: i64 = tx.query_row(
                "SELECT coalesce(max(position),-1)+1 FROM task_checklist_items WHERE task_id=?1",
                [&task_id],
                |r| r.get(0),
            )?;
            let new_id = domain::new_id();
            tx.execute(
                "INSERT INTO task_checklist_items(id,task_id,project_id,title,completed,position) VALUES (?1,?2,?3,?4,?5,?6)",
                params![new_id, task_id, project_id, clean, if completed.unwrap_or(false) { 1 } else { 0 }, pos],
            )?;
            log_task_activity(
                &tx,
                &task_id,
                &project_id,
                "checklist_added",
                &format!("Checklist añadido: {clean}"),
                json!({}),
            )?;
            tx.commit()?;
            Ok(new_id)
        }
    })
}

pub fn delete_checklist_item(db: &Database, id: &str) -> AppResult<()> {
    domain::id(id)?;
    db.with_connection(|conn| {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (task_id, project_id, title): (String, String, String) = tx
            .query_row(
                "SELECT task_id,project_id,title FROM task_checklist_items WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(|_| missing())?;
        tx.execute("DELETE FROM task_checklist_items WHERE id=?1", [id])?;
        log_task_activity(
            &tx,
            &task_id,
            &project_id,
            "checklist_removed",
            &format!("Checklist eliminado: {title}"),
            json!({}),
        )?;
        tx.commit()?;
        Ok(())
    })
}

pub fn link_task_commit(db: &Database, task_id: &str, commit_id: &str) -> AppResult<String> {
    db.with_connection(|conn| {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = link_task_commit_tx(&tx, task_id, commit_id)?;
        tx.commit()?;
        Ok(result)
    })
}

pub(crate) fn link_task_commit_tx(tx: &rusqlite::Transaction<'_>, task_id: &str, commit_id: &str) -> AppResult<String> {
    domain::id(task_id)?;
    domain::id(commit_id)?;
        let project_id: String = tx
            .query_row("SELECT project_id FROM tasks WHERE id=?1", [task_id], |r| r.get(0))
            .map_err(|_| missing())?;
        active_parent(&tx, "projects", &project_id)?;
        let (short_sha, message): (String, String) = tx
            .query_row(
                "SELECT short_sha,message FROM github_commits WHERE id=?1 AND project_id=?2",
                params![commit_id, project_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|_| invalid("El commit no pertenece a este proyecto."))?;

        if let Some(existing) = tx
            .query_row(
                "SELECT id FROM task_commit_links WHERE task_id=?1 AND commit_id=?2",
                params![task_id, commit_id],
                |r| r.get::<_, String>(0),
            )
            .optional()?
        {
            return Ok(existing);
        }

        let id = domain::new_id();
        tx.execute(
            "INSERT INTO task_commit_links(id,project_id,task_id,commit_id) VALUES (?1,?2,?3,?4)",
            params![id, project_id, task_id, commit_id],
        )?;
        tx.execute(
            "DELETE FROM github_suggestion_dismissals WHERE task_id=?1 AND commit_id=?2",
            params![task_id, commit_id],
        )?;
        let first_line = message.lines().next().unwrap_or(&message);
        log_task_activity(
            &tx,
            task_id,
            &project_id,
            "commit_linked",
            &format!("Commit vinculado ({short_sha}): {first_line}"),
            json!({"commit_id": commit_id, "short_sha": short_sha}),
        )?;
        let w = workspace_for(&tx, "tasks", task_id)?;
        log(&tx, &w, "tasks", task_id, "updated")?;
        Ok(id)
}

pub fn unlink_task_commit(db: &Database, task_id: &str, commit_id: &str) -> AppResult<()> {
    domain::id(task_id)?;
    domain::id(commit_id)?;
    db.with_connection(|conn| {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let project_id: String = tx
            .query_row("SELECT project_id FROM tasks WHERE id=?1", [task_id], |r| r.get(0))
            .map_err(|_| missing())?;
        let short_sha: Option<String> = tx
            .query_row(
                "SELECT short_sha FROM github_commits WHERE id=?1 AND project_id=?2",
                params![commit_id, project_id],
                |r| r.get(0),
            )
            .optional()?;
        let affected = tx.execute(
            "DELETE FROM task_commit_links WHERE task_id=?1 AND commit_id=?2",
            params![task_id, commit_id],
        )?;
        if affected > 0 {
            log_task_activity(
                &tx,
                task_id,
                &project_id,
                "commit_unlinked",
                &format!(
                    "Commit desvinculado ({})",
                    short_sha.as_deref().unwrap_or("commit")
                ),
                json!({"commit_id": commit_id}),
            )?;
        }
        tx.commit()?;
        Ok(())
    })
}

pub fn dismiss_commit_suggestion(db: &Database, task_id: &str, commit_id: &str) -> AppResult<()> {
    domain::id(task_id)?;
    domain::id(commit_id)?;
    db.with_connection(|conn| {
        let project_id: String = conn
            .query_row("SELECT project_id FROM tasks WHERE id=?1", [task_id], |r| r.get(0))
            .map_err(|_| missing())?;
        let commit_ok: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM github_commits WHERE id=?1 AND project_id=?2)",
            params![commit_id, project_id],
            |r| r.get(0),
        )?;
        if !commit_ok {
            return Err(invalid("El commit no pertenece a este proyecto."));
        }
        conn.execute(
            "INSERT INTO github_suggestion_dismissals(project_id,task_id,commit_id) VALUES (?1,?2,?3) ON CONFLICT DO NOTHING",
            params![project_id, task_id, commit_id],
        )?;
        Ok(())
    })
}

fn write_labels(conn: &Connection, id: &str, labels: Vec<String>) -> AppResult<()> {
    if labels.len() > 100 {
        return Err(invalid("Demasiadas etiquetas."));
    }
    let p: String = conn.query_row("SELECT project_id FROM tasks WHERE id=?1", [id], |r| r.get(0))?;
    conn.execute("DELETE FROM task_labels WHERE task_id=?1", [id])?;
    for label in labels {
        conn.execute(
            "INSERT INTO task_labels(task_id,label_id,project_id) VALUES (?1,?2,?3)",
            params![id, label, p],
        )?;
    }
    Ok(())
}

pub fn set_labels(db: &Database, id: &str, labels: Vec<String>) -> AppResult<()> {
    db.with_connection(|conn| {
        let tx = conn.transaction()?;
        write_labels(&tx, id, labels)?;
        tx.commit()?;
        Ok(())
    })
}

pub fn setting(db: &Database, key: &str, value: &str) -> AppResult<()> {
    // Only these two scoped preference families are accepted, not arbitrary keys.
    let panel_project = key
        .strip_prefix("commits_open_")
        .or_else(|| key.strip_prefix("commits_width_"));
    let valid = match key {
        "theme" => ["light", "dark", "system"].contains(&value),
        "language" => ["es", "en"].contains(&value),
        "onboarded" | "collapsed" | "restore_view" => ["true", "false"].contains(&value),
        "workspace" | "project" => value.is_empty() || uuid::Uuid::parse_str(value).is_ok(),
        "dashboard" => ["v1", "v2"].contains(&value),
        "sidebar_icons" => ["mono", "color", "accent"].contains(&value),
        "last_view" => value.len() < 80 && value.starts_with('/'),
        "accent" => sql_value("color", &json!(value)).is_ok(),
        "github_auto_sync" => ["manual", "on_open", "periodic"].contains(&value),
        "github_sync_interval_minutes" => ["15", "30", "60", "180", "360"].contains(&value),
        "analysis_retention_generations" => value
            .parse::<u8>()
            .is_ok_and(|limit| (1..=100).contains(&limit) && value == limit.to_string()),
        _ => panel_project.is_some_and(|id| {
            uuid::Uuid::parse_str(id).is_ok()
                && if key.starts_with("commits_open_") {
                    ["true", "false"].contains(&value)
                } else {
                    value.parse::<u16>().is_ok_and(|width| {
                        (260..=560).contains(&width) && value == width.to_string()
                    })
                }
        }),
    };
    if !valid {
        return Err(invalid("Preferencia inválida."));
    }
    db.with_connection(|c| {
        if let Some(id) = panel_project {
            let exists: bool = c.query_row(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1)",
                [id],
                |row| row.get(0),
            )?;
            if !exists {
                return Err(invalid("Proyecto de la preferencia no encontrado."));
            }
        }
        c.execute(
            &format!(
                "INSERT INTO app_settings(key,value) VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value,updated_at={NOW}"
            ),
            params![key, value],
        )?;
        Ok(())
    })
}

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
    let version: i64 = source.query_row("SELECT max(version) FROM schema_migrations", [], |r| r.get(0))?;
    if ok != "ok" || version != crate::database::SCHEMA_VERSION {
        return Err(invalid("Copia dañada o incompatible."));
    }
    let fk: bool = source.query_row("SELECT EXISTS(SELECT 1 FROM pragma_foreign_key_check)", [], |r| r.get(0))?;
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

// Import is explicitly local-only and never writes to GitHub.
pub fn import_issue(db: &Database, project: &str, key: &str) -> AppResult<String> {
    db.with_connection(|conn| {
        let (title, body, state): (String, String, String) = conn.query_row(
            "SELECT title,body,state FROM github_cache WHERE project_id=?1 AND kind='issues' AND remote_key=?2",
            params![project, key],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let external = format!("github:{key}");
        if let Some(id) = conn
            .query_row(
                "SELECT id FROM tasks WHERE project_id=?1 AND external_id=?2",
                params![project, external],
                |r| r.get::<_, String>(0),
            )
            .optional()?
        {
            return Ok(id);
        }
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        active_parent(&tx, "projects", project)?;
        let id = domain::new_id();
        let n: i64 = tx.query_row(
            "SELECT next_number FROM project_sequences WHERE project_id=?1",
            [project],
            |r| r.get(0),
        )?;
        let next = n.checked_add(1).ok_or_else(|| invalid("Secuencia agotada."))?;
        let status = if state == "closed" { "completed" } else { "backlog" };
        let cat = if state == "closed" { "completed" } else { "pending" };
        let col_id: Option<String> = tx
            .query_row(
                "SELECT id FROM project_columns WHERE project_id=?1 AND archived_at IS NULL AND category=?2 ORDER BY position LIMIT 1",
                params![project, cat],
                |r| r.get(0),
            )
            .optional()?;
        let position: i64 = tx.query_row(
            "SELECT coalesce(max(position),-1)+1 FROM tasks WHERE project_id=?1 AND status=?2",
            params![project, status],
            |r| r.get(0),
        )?;
        let title = if title.trim().is_empty() {
            "GitHub issue".to_owned()
        } else {
            title.chars().take(240).collect()
        };
        tx.execute(
            "INSERT INTO tasks(id,project_id,number,title,description,external_id,position,column_id) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![id, project, n, title, body, external, position, col_id],
        )?;
        tx.execute(
            "UPDATE tasks SET status=?2 WHERE id=?1",
            params![id, status],
        )?;
        tx.execute(
            "UPDATE project_sequences SET next_number=?2 WHERE project_id=?1",
            params![project, next],
        )?;
        log_task_activity(
            &tx,
            &id,
            project,
            "created",
            "Incidencia importada desde GitHub",
            json!({"external_id": external}),
        )?;
        apply_rules(&tx, &id, None)?;
        let w = workspace_for(&tx, "tasks", &id)?;
        log(&tx, &w, "tasks", &id, "imported")?;
        tx.commit()?;
        Ok(id)
    })
}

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

pub fn open_data_folder(db: &Database, kind: &str) -> AppResult<()> {
    let path = match kind {
        "data" => db
            .path()
            .parent()
            .ok_or_else(|| invalid("Ruta inválida."))?
            .to_path_buf(),
        "backups" => backup_dir(db)?,
        "exports" => exports_dir(db)?,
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

pub fn refresh_issue(db: &Database, project: &str, key: &str) -> AppResult<String> {
    db.with_connection(|conn| {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        active_parent(&tx, "projects", project)?;
        let (title, body, state): (String, String, String) = tx.query_row(
            "SELECT title,body,state FROM github_cache WHERE project_id=?1 AND kind='issues' AND remote_key=?2",
            params![project, key],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let (id, old): (String, String) = tx.query_row(
            "SELECT id,status FROM tasks WHERE project_id=?1 AND external_id=?2",
            params![project, format!("github:{key}")],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let status = if state == "closed" {
            "completed"
        } else if old == "completed" {
            "backlog"
        } else {
            old.as_str()
        };
        let title = if title.trim().is_empty() {
            "GitHub issue".to_owned()
        } else {
            title.chars().take(240).collect()
        };
        tx.execute(
            "UPDATE tasks SET title=?2,description=?3,status=?4 WHERE id=?1",
            params![id, title, body, status],
        )?;
        log_task_activity(
            &tx,
            &id,
            project,
            "updated",
            "Actualizada desde incidencia de GitHub",
            json!({"external_key": key}),
        )?;
        apply_rules(&tx, &id, Some(&old))?;
        let w = workspace_for(&tx, "tasks", &id)?;
        log(&tx, &w, "tasks", &id, "synced")?;
        tx.commit()?;
        Ok(id)
    })
}

pub fn open_repository(db: &Database, id: &str) -> AppResult<()> {
    let repo: String = db.with_connection(|c| {
        Ok(c.query_row(
            "SELECT repository_url FROM projects WHERE id=?1",
            [id],
            |r| r.get(0),
        )?)
    })?;
    let (owner, name) = crate::github::parse_repo(&repo)?;
    let url = format!("https://github.com/{owner}/{name}");
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("/usr/bin/open");
    #[cfg(target_os = "windows")]
    let mut cmd = std::process::Command::new("explorer.exe");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut cmd = std::process::Command::new("xdg-open");
    let mut child = cmd
        .arg(url)
        .spawn()
        .map_err(|_| invalid("No se pudo abrir el navegador."))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
