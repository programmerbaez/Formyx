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
use serde::Deserialize;
use serde_json::{json, Map, Value};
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
    if [
        "estimate",
        "enabled",
        "favorite",
        "collapsed",
        "completed",
        "position",
    ]
    .contains(&key)
    {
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
    if key == "category" && !["pending", "active", "completed", "cancelled", "custom"].contains(&s)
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

fn log(conn: &Connection, workspace: &str, kind: &str, id: &str, action: &str) -> AppResult<()> {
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

mod backup;
mod checklist;
mod crud;
mod exchange;

pub use backup::{backup, backup_dir, list_backups, open_data_folder, restore};
pub use checklist::{
    delete_checklist_item, save_checklist_item, save_with_checklist, ChecklistChange,
    ChecklistEntry,
};
pub use crud::{
    close_cycle, create_project_with_template, delete_column_with_transfer,
    dismiss_commit_suggestion, duplicate_column, duplicate_project, import_issue, link_task_commit,
    move_task, move_task_to_column, open_repository, refresh_issue, remove, reorder_columns, save,
    save_with_labels, set_labels, setting, snapshot, toggle_project_favorite, unlink_task_commit,
};
pub(crate) use crud::{link_task_commit_tx, save_with_checklist_tx};
pub use exchange::{export_workspace, exports_dir, import_workspace};
