//! Paginated reads and aggregate queries for large local databases.
use crate::{database::Database, domain, errors::AppError, errors::AppResult};
use rusqlite::{
    types::{Value as SqlValue, ValueRef},
    Connection,
};
use serde_json::{json, Map, Value};

const DEFAULT_TASK_LIMIT: u32 = 50;
const MAX_TASK_LIMIT: u32 = 200;
const DEFAULT_ACTIVITY_LIMIT: u32 = 20;
const MAX_ACTIVITY_LIMIT: u32 = 100;

fn invalid(message: &str) -> AppError {
    AppError::new("validation", message)
}

fn text(value: impl Into<String>) -> SqlValue {
    SqlValue::Text(value.into())
}

fn nonempty(value: Option<String>) -> Option<String> {
    value.and_then(|v| {
        let trimmed = v.trim().to_owned();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    })
}

fn check_id(value: &Option<String>) -> AppResult<Option<String>> {
    if let Some(id) = value {
        domain::id(id)?;
    }
    Ok(value.clone())
}

fn read_rows(c: &Connection, query: &str, args: &[SqlValue]) -> AppResult<Vec<Value>> {
    let mut stmt = c.prepare(query)?;
    let columns: Vec<String> = stmt
        .column_names()
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    let mut rows = stmt.query(rusqlite::params_from_iter(args.iter()))?;
    let mut result = Vec::new();
    while let Some(row) = rows.next()? {
        let mut map = Map::new();
        for (index, name) in columns.iter().enumerate() {
            let value = match row.get_ref(index)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(number) => json!(number),
                ValueRef::Real(number) => json!(number),
                ValueRef::Text(bytes) => Value::String(String::from_utf8_lossy(bytes).into_owned()),
                ValueRef::Blob(_) => Value::Null,
            };
            map.insert(name.clone(), value);
        }
        result.push(Value::Object(map));
    }
    Ok(result)
}

fn today_or(c: &Connection, today: Option<String>) -> AppResult<String> {
    if let Some(value) = nonempty(today) {
        return Ok(value);
    }
    Ok(c.query_row("SELECT date('now')", [], |r| r.get(0))?)
}

pub(crate) fn tasks_page(
    db: &Database,
    project_id: Option<String>,
    workspace_id: Option<String>,
    q: Option<String>,
    status: Option<String>,
    priority: Option<String>,
    kind: Option<String>,
    cycle_id: Option<String>,
    milestone_id: Option<String>,
    label_id: Option<String>,
    assignee_id: Option<String>,
    include_archived: Option<bool>,
    open_only: Option<bool>,
    active_projects: Option<bool>,
    due_state: Option<String>,
    due_to: Option<String>,
    today: Option<String>,
    sort: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> AppResult<Value> {
    let project_id = check_id(&nonempty(project_id))?;
    let workspace_id = check_id(&nonempty(workspace_id))?;
    if project_id.is_none() && workspace_id.is_none() {
        return Err(invalid("Proyecto o espacio requerido."));
    }
    let cycle_id = check_id(&nonempty(cycle_id))?;
    let milestone_id = check_id(&nonempty(milestone_id))?;
    let label_id = check_id(&nonempty(label_id))?;
    let assignee_id = check_id(&nonempty(assignee_id))?;
    let limit = limit.unwrap_or(DEFAULT_TASK_LIMIT);
    if limit == 0 || limit > MAX_TASK_LIMIT {
        return Err(invalid("Límite de tareas fuera de rango."));
    }
    let offset = offset.unwrap_or(0);
    let sort = sort.unwrap_or_else(|| "order".to_owned());
    let order = match sort.as_str() {
        "order" => "t.position ASC, t.number ASC, t.id ASC",
        "priority" => "CASE t.priority WHEN 'urgent' THEN 0 WHEN 'high' THEN 1 WHEN 'medium' THEN 2 WHEN 'low' THEN 3 ELSE 4 END ASC, t.position ASC, t.number ASC, t.id ASC",
        "due" => "CASE WHEN coalesce(t.due_date,'')='' THEN 1 ELSE 0 END ASC, t.due_date ASC, t.position ASC, t.number ASC, t.id ASC",
        "updated" => "t.updated_at DESC, t.id DESC",
        _ => return Err(invalid("Orden de tareas inválido.")),
    };
    let due_state = nonempty(due_state).map(|v| v.to_ascii_lowercase());
    if let Some(state) = due_state.as_deref() {
        if !matches!(state, "due" | "overdue" | "soon") {
            return Err(invalid("Estado de vencimiento inválido."));
        }
    }
    let q = nonempty(q);
    let status = nonempty(status);
    let priority = nonempty(priority);
    let kind = nonempty(kind);
    let due_to = nonempty(due_to);

    db.with_connection(|c| {
        let today = today_or(c, today)?;
        let mut conditions = Vec::new();
        let mut args: Vec<SqlValue> = Vec::new();
        if let Some(id) = project_id {
            conditions.push("t.project_id = ?".to_owned());
            args.push(text(id));
        }
        if let Some(id) = workspace_id {
            conditions.push("p.workspace_id = ?".to_owned());
            args.push(text(id));
        }
        if active_projects == Some(true) {
            conditions.push(
                "coalesce(p.archived_at,'')='' AND coalesce(p.status,'')<>'archived'".to_owned(),
            );
        }
        if include_archived != Some(true) {
            conditions.push("coalesce(t.archived_at,'')=''".to_owned());
        }
        if open_only == Some(true) {
            conditions.push("t.status NOT IN ('completed','cancelled')".to_owned());
        }
        if let Some(value) = status {
            conditions.push("t.status = ?".to_owned());
            args.push(text(value));
        }
        if let Some(value) = priority {
            conditions.push("t.priority = ?".to_owned());
            args.push(text(value));
        }
        if let Some(value) = kind {
            conditions.push("t.kind = ?".to_owned());
            args.push(text(value));
        }
        if let Some(id) = cycle_id {
            conditions.push("t.cycle_id = ?".to_owned());
            args.push(text(id));
        }
        if let Some(id) = milestone_id {
            conditions.push("t.milestone_id = ?".to_owned());
            args.push(text(id));
        }
        if let Some(id) = assignee_id {
            conditions.push("t.assignee_id = ?".to_owned());
            args.push(text(id));
        }
        if let Some(id) = label_id {
            conditions.push("EXISTS (SELECT 1 FROM task_labels tl WHERE tl.task_id=t.id AND tl.label_id=?)".to_owned());
            args.push(text(id));
        }
        if let Some(query) = q {
            conditions.push(
                "instr(lower(printf('%s-%03d', p.prefix, t.number) || ' ' || coalesce(t.title,'') || ' ' || coalesce(t.description,'')), lower(?)) > 0".to_owned(),
            );
            args.push(text(query));
        }
        match due_state.as_deref() {
            Some("due") => {
                conditions.push("coalesce(t.due_date,'')<>''".to_owned());
            }
            Some("overdue") => {
                conditions.push(
                    "coalesce(t.due_date,'')<>'' AND t.due_date < ? AND t.status NOT IN ('completed','cancelled')".to_owned(),
                );
                args.push(text(today.clone()));
            }
            Some("soon") => {
                conditions.push(
                    "coalesce(t.due_date,'')<>'' AND t.due_date >= ? AND t.due_date <= date(?, '+7 day') AND t.status NOT IN ('completed','cancelled')".to_owned(),
                );
                args.push(text(today.clone()));
                args.push(text(today.clone()));
            }
            _ => {}
        }
        if let Some(value) = due_to {
            conditions.push("coalesce(t.due_date,'')<>'' AND t.due_date <= ?".to_owned());
            args.push(text(value));
        }
        let where_sql = if conditions.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", conditions.join(" AND "))
        };
        let from = " FROM tasks t JOIN projects p ON p.id = t.project_id";
        let total: i64 = c.query_row(
            &format!("SELECT count(*){from}{where_sql}"),
            rusqlite::params_from_iter(args.iter()),
            |r| r.get(0),
        )?;
        let mut page_args = args;
        page_args.push(SqlValue::Integer(limit as i64));
        page_args.push(SqlValue::Integer(offset as i64));
        let items = read_rows(
            c,
            &format!("SELECT t.*{from}{where_sql} ORDER BY {order} LIMIT ? OFFSET ?"),
            &page_args,
        )?;
        let returned = items.len() as u32;
        Ok(json!({
            "items": items,
            "total": total,
            "limit": limit,
            "offset": offset,
            "has_more": (offset as i64) + (returned as i64) < total,
        }))
    })
}

fn load_entity(
    c: &Connection,
    kind: &str,
    id: &str,
    workspace_id: &str,
) -> AppResult<Option<Value>> {
    let (query, args): (&str, Vec<SqlValue>) = match kind {
        "commit" => (
            "SELECT gc.* FROM github_commits gc JOIN projects p ON p.id=gc.project_id WHERE gc.id=? AND p.workspace_id=? LIMIT 1",
            vec![text(id), text(workspace_id)],
        ),
        "tasks" => (
            "SELECT t.* FROM tasks t JOIN projects p ON p.id=t.project_id WHERE t.id=? AND p.workspace_id=? LIMIT 1",
            vec![text(id), text(workspace_id)],
        ),
        "projects" => (
            "SELECT * FROM projects WHERE id=? AND workspace_id=? LIMIT 1",
            vec![text(id), text(workspace_id)],
        ),
        "workspaces" => (
            "SELECT * FROM workspaces WHERE id=? AND id=? LIMIT 1",
            vec![text(id), text(workspace_id)],
        ),
        "members" => (
            "SELECT * FROM members WHERE id=? AND workspace_id=? LIMIT 1",
            vec![text(id), text(workspace_id)],
        ),
        "project_columns" => (
            "SELECT x.* FROM project_columns x JOIN projects p ON p.id=x.project_id WHERE x.id=? AND p.workspace_id=? LIMIT 1",
            vec![text(id), text(workspace_id)],
        ),
        "cycles" => (
            "SELECT x.* FROM cycles x JOIN projects p ON p.id=x.project_id WHERE x.id=? AND p.workspace_id=? LIMIT 1",
            vec![text(id), text(workspace_id)],
        ),
        "milestones" => (
            "SELECT x.* FROM milestones x JOIN projects p ON p.id=x.project_id WHERE x.id=? AND p.workspace_id=? LIMIT 1",
            vec![text(id), text(workspace_id)],
        ),
        "documents" => (
            "SELECT x.* FROM documents x JOIN projects p ON p.id=x.project_id WHERE x.id=? AND p.workspace_id=? LIMIT 1",
            vec![text(id), text(workspace_id)],
        ),
        "labels" => (
            "SELECT x.* FROM labels x JOIN projects p ON p.id=x.project_id WHERE x.id=? AND p.workspace_id=? LIMIT 1",
            vec![text(id), text(workspace_id)],
        ),
        "rules" => (
            "SELECT x.* FROM rules x JOIN projects p ON p.id=x.project_id WHERE x.id=? AND p.workspace_id=? LIMIT 1",
            vec![text(id), text(workspace_id)],
        ),
        _ => return Ok(None),
    };
    Ok(read_rows(c, query, &args)?.into_iter().next())
}

pub(crate) fn activity_page(
    db: &Database,
    workspace_id: String,
    source: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> AppResult<Value> {
    domain::id(&workspace_id)?;
    let limit = limit.unwrap_or(DEFAULT_ACTIVITY_LIMIT);
    if limit == 0 || limit > MAX_ACTIVITY_LIMIT {
        return Err(invalid("Límite de actividad fuera de rango."));
    }
    let offset = offset.unwrap_or(0);
    let source = nonempty(source)
        .unwrap_or_else(|| "all".to_owned())
        .to_ascii_lowercase();
    if !matches!(source.as_str(), "all" | "local" | "github") {
        return Err(invalid("Origen de actividad inválido."));
    }
    db.with_connection(|c| {
        let mut branches = Vec::new();
        let mut args: Vec<SqlValue> = Vec::new();
        if source != "github" {
            branches.push(
                "SELECT 'tasks' AS kind, ta.event_type AS action, 'task' AS origin, ta.id AS raw_id, \
                 'detail:' || ta.id AS event_id, \
                 CAST(ROUND((julianday(ta.created_at) - 2440587.5) * 86400000.0) AS INTEGER) AS timestamp, \
                 ta.task_id AS entity_id, ta.project_id AS project_id, ta.summary AS detail \
                 FROM task_activity ta \
                 JOIN tasks t ON t.id=ta.task_id AND t.project_id=ta.project_id \
                 JOIN projects p ON p.id=ta.project_id \
                 WHERE p.workspace_id=? AND julianday(ta.created_at) IS NOT NULL",
            );
            args.push(text(workspace_id.clone()));
            branches.push(
                "SELECT CASE \
                   WHEN al.entity_type IN ('workspace','workspaces') THEN 'workspaces' \
                   WHEN al.entity_type IN ('project','projects') THEN 'projects' \
                   WHEN al.entity_type IN ('task','tasks') THEN 'tasks' \
                   WHEN al.entity_type IN ('project_column','project_columns') THEN 'project_columns' \
                   WHEN al.entity_type IN ('cycle','cycles') THEN 'cycles' \
                   WHEN al.entity_type IN ('milestone','milestones') THEN 'milestones' \
                   WHEN al.entity_type IN ('document','documents') THEN 'documents' \
                   WHEN al.entity_type IN ('member','members') THEN 'members' \
                   WHEN al.entity_type IN ('label','labels') THEN 'labels' \
                   WHEN al.entity_type IN ('rule','rules') THEN 'rules' \
                   ELSE 'unknown' END AS kind, \
                 al.action AS action, 'log' AS origin, al.id AS raw_id, 'log:' || al.id AS event_id, \
                 CAST(ROUND((julianday(al.created_at) - 2440587.5) * 86400000.0) AS INTEGER) AS timestamp, \
                 al.entity_id AS entity_id, NULL AS project_id, NULL AS detail \
                 FROM activity_logs al \
                 WHERE al.workspace_id=? AND julianday(al.created_at) IS NOT NULL \
                 AND NOT (al.entity_type IN ('task','tasks') AND EXISTS ( \
                   SELECT 1 FROM task_activity ta \
                   WHERE ta.task_id=al.entity_id AND julianday(ta.created_at) IS NOT NULL \
                   AND abs(julianday(ta.created_at)-julianday(al.created_at))*86400000 <= 1000 \
                   AND ( \
                     (al.action='created' AND ta.event_type='created') OR \
                     (al.action='updated' AND ta.event_type IN ('updated','moved','priority_changed','commit_linked')) OR \
                     (al.action='moved' AND ta.event_type IN ('moved','completed','reopened','cycle_changed')) OR \
                     (al.action='automation' AND ta.event_type='automation') OR \
                     (al.action='imported' AND ta.event_type='created') OR \
                     (al.action='synced' AND ta.event_type='updated') \
                   ) \
                 ))",
            );
            args.push(text(workspace_id.clone()));
        }
        if source != "local" {
            branches.push(
                "SELECT 'commit' AS kind, 'commit' AS action, 'commit' AS origin, gc.id AS raw_id, \
                 'commit:' || gc.id AS event_id, \
                 CAST(ROUND((julianday(gc.committed_at) - 2440587.5) * 86400000.0) AS INTEGER) AS timestamp, \
                 gc.id AS entity_id, gc.project_id AS project_id, NULL AS detail \
                 FROM github_commits gc JOIN projects p ON p.id=gc.project_id \
                 WHERE p.workspace_id=? AND julianday(gc.committed_at) IS NOT NULL",
            );
            args.push(text(workspace_id.clone()));
        }
        let union_sql = branches.join(" UNION ALL ");
        let total: i64 = c.query_row(
            &format!("SELECT count(*) FROM ({union_sql})"),
            rusqlite::params_from_iter(args.iter()),
            |r| r.get(0),
        )?;
        let mut page_args = args;
        page_args.push(SqlValue::Integer(limit as i64));
        page_args.push(SqlValue::Integer(offset as i64));
        let raw = read_rows(
            c,
            &format!(
                "SELECT * FROM ({union_sql}) ORDER BY timestamp DESC, event_id ASC LIMIT ? OFFSET ?"
            ),
            &page_args,
        )?;
        let raw_count = raw.len() as i64;
        let mut events: Vec<Value> = Vec::new();
        for event in raw {
            let kind = event["kind"].as_str().unwrap_or("unknown");
            let entity_id = event["entity_id"].as_str().unwrap_or("").to_owned();
            let entity = if kind == "unknown" {
                None
            } else {
                load_entity(c, kind, &entity_id, &workspace_id)?
            };
            let project = if kind == "projects" {
                entity.clone()
            } else {
                let from_event = event["project_id"].as_str().map(str::to_owned);
                let from_entity = entity
                    .as_ref()
                    .and_then(|row| row["project_id"].as_str())
                    .map(str::to_owned);
                match from_event.or(from_entity) {
                    Some(project_id) => load_entity(c, "projects", &project_id, &workspace_id)?,
                    None => None,
                }
            };
            let mut map = Map::new();
            map.insert("id".into(), json!(event["event_id"]));
            map.insert("kind".into(), json!(kind));
            map.insert("action".into(), json!(event["action"]));
            map.insert(
                "source".into(),
                json!(if event["origin"] == "commit" { "github" } else { "local" }),
            );
            map.insert("timestamp".into(), json!(event["timestamp"]));
            map.insert("entityId".into(), json!(entity_id));
            map.insert("count".into(), json!(1));
            if let Some(entity) = entity {
                map.insert("entity".into(), entity);
            }
            if let Some(project) = project {
                map.insert("project".into(), project);
            }
            if let Some(detail) = event["detail"].as_str() {
                map.insert("detail".into(), json!(detail));
            }
            let next = Value::Object(map);
            let mut merged = false;
            if let Some(previous) = events.last_mut() {
                if previous["kind"] == "projects"
                    && previous["action"] == "updated"
                    && next["kind"] == "projects"
                    && next["action"] == "updated"
                    && previous["entityId"] == next["entityId"]
                    && previous["timestamp"].as_i64().unwrap_or(0)
                        - next["timestamp"].as_i64().unwrap_or(0)
                        <= 60000
                {
                    let count = previous["count"].as_i64().unwrap_or(1) + 1;
                    previous["count"] = json!(count);
                    merged = true;
                }
            }
            if !merged {
                events.push(next);
            }
        }
        let next_offset = (offset as i64) + raw_count;
        Ok(json!({
            "events": events,
            "total": total,
            "limit": limit,
            "offset": offset,
            "next_offset": next_offset,
            "has_more": next_offset < total,
        }))
    })
}

const CATEGORY_SQL: &str = r#"CASE
 WHEN lower(coalesce(pc.category,''))='completed' OR (coalesce(pc.category,'')='' AND t.status='completed') THEN 'done'
 WHEN lower(coalesce(pc.category,''))='cancelled' OR (coalesce(pc.category,'')='' AND t.status='cancelled') THEN 'cancelled'
 WHEN lower(coalesce(pc.category,''))='pending' OR (coalesce(pc.category,'')='' AND t.status IN ('backlog','pending')) THEN 'pending'
 ELSE 'active' END"#;

fn percent(done: i64, valid: i64) -> Value {
    if valid <= 0 {
        Value::Null
    } else if done >= valid {
        json!(100)
    } else {
        json!(std::cmp::min(
            99,
            ((done as f64) * 100.0 / (valid as f64)).round() as i64
        ))
    }
}

fn stats_object(row: &Value, include_project: bool) -> Value {
    let done = row["done"].as_i64().unwrap_or(0);
    let pending = row["pending"].as_i64().unwrap_or(0);
    let active = row["active"].as_i64().unwrap_or(0);
    let cancelled = row["cancelled"].as_i64().unwrap_or(0);
    let non_cancelled = pending + active + done;
    let mut map = Map::new();
    if include_project {
        map.insert("project_id".into(), row["project_id"].clone());
        map.insert("name".into(), row["name"].clone());
        map.insert("prefix".into(), row["prefix"].clone());
        let archived = !row["archived_at"].as_str().unwrap_or("").is_empty()
            || row["status"].as_str() == Some("archived");
        map.insert("archived".into(), json!(archived));
    } else {
        map.insert("id".into(), row["id"].clone());
        map.insert("project_id".into(), row["project_id"].clone());
    }
    map.insert("total".into(), json!(row["total"].as_i64().unwrap_or(0)));
    map.insert("non_cancelled".into(), json!(non_cancelled));
    map.insert("pending".into(), json!(pending));
    map.insert("active".into(), json!(active));
    map.insert("done".into(), json!(done));
    map.insert("cancelled".into(), json!(cancelled));
    map.insert("open".into(), json!(row["open"].as_i64().unwrap_or(0)));
    map.insert(
        "overdue".into(),
        json!(row["overdue"].as_i64().unwrap_or(0)),
    );
    map.insert("percent".into(), percent(done, non_cancelled));
    Value::Object(map)
}

fn grouped_stats(
    c: &Connection,
    table: &str,
    field: &str,
    workspace_id: &str,
    today: &str,
) -> AppResult<Vec<Value>> {
    let query = format!(
        "SELECT x.id AS id, x.project_id AS project_id, COUNT(t.id) AS total, \
         COALESCE(SUM(CASE WHEN t.id IS NOT NULL AND ({CATEGORY_SQL})='pending' THEN 1 ELSE 0 END),0) AS pending, \
         COALESCE(SUM(CASE WHEN t.id IS NOT NULL AND ({CATEGORY_SQL})='active' THEN 1 ELSE 0 END),0) AS active, \
         COALESCE(SUM(CASE WHEN t.id IS NOT NULL AND ({CATEGORY_SQL})='done' THEN 1 ELSE 0 END),0) AS done, \
         COALESCE(SUM(CASE WHEN t.id IS NOT NULL AND ({CATEGORY_SQL})='cancelled' THEN 1 ELSE 0 END),0) AS cancelled, \
         COALESCE(SUM(CASE WHEN t.id IS NOT NULL AND t.status NOT IN ('completed','cancelled') THEN 1 ELSE 0 END),0) AS open, \
         COALESCE(SUM(CASE WHEN t.id IS NOT NULL AND coalesce(t.due_date,'')<>'' AND t.due_date < ?2 AND t.status NOT IN ('completed','cancelled') THEN 1 ELSE 0 END),0) AS overdue \
         FROM {table} x JOIN projects p ON p.id=x.project_id \
         LEFT JOIN tasks t ON t.{field}=x.id AND t.project_id=x.project_id AND coalesce(t.archived_at,'')='' \
         LEFT JOIN project_columns pc ON pc.id=t.column_id AND pc.project_id=t.project_id AND coalesce(pc.archived_at,'')='' \
         WHERE p.workspace_id=?1 GROUP BY x.id, x.project_id ORDER BY x.id"
    );
    Ok(read_rows(c, &query, &[text(workspace_id), text(today)])?
        .iter()
        .map(|row| stats_object(row, false))
        .collect())
}

pub(crate) fn metrics(
    db: &Database,
    workspace_id: String,
    today: Option<String>,
    week_start: Option<String>,
    week_end: Option<String>,
) -> AppResult<Value> {
    domain::id(&workspace_id)?;
    db.with_connection(|c| {
        let today = today_or(c, today)?;
        let week_start = nonempty(week_start).unwrap_or_else(|| today.clone());
        let week_end = nonempty(week_end).unwrap_or_else(|| today.clone());
        let project_query = format!(
            "SELECT p.id AS project_id, p.name AS name, p.prefix AS prefix, p.archived_at AS archived_at, p.status AS status, \
             COUNT(t.id) AS total, \
             COALESCE(SUM(CASE WHEN t.id IS NOT NULL AND ({CATEGORY_SQL})='pending' THEN 1 ELSE 0 END),0) AS pending, \
             COALESCE(SUM(CASE WHEN t.id IS NOT NULL AND ({CATEGORY_SQL})='active' THEN 1 ELSE 0 END),0) AS active, \
             COALESCE(SUM(CASE WHEN t.id IS NOT NULL AND ({CATEGORY_SQL})='done' THEN 1 ELSE 0 END),0) AS done, \
             COALESCE(SUM(CASE WHEN t.id IS NOT NULL AND ({CATEGORY_SQL})='cancelled' THEN 1 ELSE 0 END),0) AS cancelled, \
             COALESCE(SUM(CASE WHEN t.id IS NOT NULL AND t.status NOT IN ('completed','cancelled') THEN 1 ELSE 0 END),0) AS open, \
             COALESCE(SUM(CASE WHEN t.id IS NOT NULL AND coalesce(t.due_date,'')<>'' AND t.due_date < ?2 AND t.status NOT IN ('completed','cancelled') THEN 1 ELSE 0 END),0) AS overdue \
             FROM projects p \
             LEFT JOIN tasks t ON t.project_id=p.id AND coalesce(t.archived_at,'')='' \
             LEFT JOIN project_columns pc ON pc.id=t.column_id AND pc.project_id=t.project_id AND coalesce(pc.archived_at,'')='' \
             WHERE p.workspace_id=?1 GROUP BY p.id, p.name, p.prefix, p.archived_at, p.status ORDER BY p.id"
        );
        let project_rows = read_rows(c, &project_query, &[text(workspace_id.clone()), text(today.clone())])?;
        let projects: Vec<Value> = project_rows
            .iter()
            .map(|row| stats_object(row, true))
            .collect();
        let mut summary = [0i64; 8]; // total, non_cancelled, pending, active, done, cancelled, open, overdue
        for row in &project_rows {
            let archived = !row["archived_at"].as_str().unwrap_or("").is_empty()
                || row["status"].as_str() == Some("archived");
            if archived {
                continue;
            }
            summary[0] += row["total"].as_i64().unwrap_or(0);
            summary[2] += row["pending"].as_i64().unwrap_or(0);
            summary[3] += row["active"].as_i64().unwrap_or(0);
            summary[4] += row["done"].as_i64().unwrap_or(0);
            summary[5] += row["cancelled"].as_i64().unwrap_or(0);
            summary[6] += row["open"].as_i64().unwrap_or(0);
            summary[7] += row["overdue"].as_i64().unwrap_or(0);
        }
        summary[1] = summary[2] + summary[3] + summary[4];
        let summary = json!({
            "total": summary[0],
            "non_cancelled": summary[1],
            "pending": summary[2],
            "active": summary[3],
            "done": summary[4],
            "cancelled": summary[5],
            "open": summary[6],
            "overdue": summary[7],
            "percent": percent(summary[4], summary[1]),
        });

        let status_rows = read_rows(
            c,
            "SELECT t.status AS status, COUNT(*) AS count FROM tasks t JOIN projects p ON p.id=t.project_id \
             WHERE p.workspace_id=?1 AND coalesce(t.archived_at,'')='' AND coalesce(p.archived_at,'')='' \
             AND coalesce(p.status,'')<>'archived' GROUP BY t.status",
            &[text(workspace_id.clone())],
        )?;
        let mut status_counts = Map::new();
        for row in status_rows {
            if let Some(status) = row["status"].as_str() {
                status_counts.insert(status.to_owned(), row["count"].clone());
            }
        }
        let priority_rows = read_rows(
            c,
            "SELECT t.priority AS priority, COUNT(*) AS count FROM tasks t JOIN projects p ON p.id=t.project_id \
             WHERE p.workspace_id=?1 AND coalesce(t.archived_at,'')='' AND coalesce(p.archived_at,'')='' \
             AND coalesce(p.status,'')<>'archived' AND t.status<>'cancelled' GROUP BY t.priority",
            &[text(workspace_id.clone())],
        )?;
        let mut priority_counts = Map::new();
        for row in priority_rows {
            if let Some(priority) = row["priority"].as_str() {
                priority_counts.insert(priority.to_owned(), row["count"].clone());
            }
        }
        let assignees = read_rows(
            c,
            "SELECT t.assignee_id AS member_id, COUNT(*) AS total, \
             COALESCE(SUM(CASE WHEN t.status='completed' THEN 1 ELSE 0 END),0) AS done \
             FROM tasks t JOIN projects p ON p.id=t.project_id \
             WHERE p.workspace_id=?1 AND coalesce(t.archived_at,'')='' AND coalesce(p.archived_at,'')='' \
             AND coalesce(p.status,'')<>'archived' AND t.assignee_id IS NOT NULL AND t.status<>'cancelled' \
             GROUP BY t.assignee_id ORDER BY t.assignee_id",
            &[text(workspace_id.clone())],
        )?;
        let daily = read_rows(
            c,
            "SELECT substr(t.completed_at,1,10) AS day, COUNT(*) AS count, \
             COALESCE(SUM(COALESCE(t.estimate,1)),0) AS points \
             FROM tasks t JOIN projects p ON p.id=t.project_id \
             WHERE p.workspace_id=?1 AND coalesce(t.archived_at,'')='' AND coalesce(p.archived_at,'')='' \
             AND coalesce(p.status,'')<>'archived' AND coalesce(t.completed_at,'')<>'' \
             AND t.completed_at >= date(?2,'-800 day') AND t.completed_at < date(?2,'+1 day') GROUP BY day ORDER BY day",
            &[text(workspace_id.clone()), text(today.clone())],
        )?;
        let deadlines = read_rows(
            c,
            "SELECT t.* FROM tasks t JOIN projects p ON p.id=t.project_id \
             WHERE p.workspace_id=?1 AND coalesce(t.archived_at,'')='' AND coalesce(p.archived_at,'')='' \
             AND coalesce(p.status,'')<>'archived' AND coalesce(t.due_date,'')<>'' \
             AND t.status NOT IN ('completed','cancelled') \
             ORDER BY t.due_date ASC, t.position ASC, t.number ASC, t.id ASC LIMIT 7",
            &[text(workspace_id.clone())],
        )?;
        let week_tasks = read_rows(
            c,
            "SELECT t.* FROM tasks t JOIN projects p ON p.id=t.project_id \
             WHERE p.workspace_id=?1 AND coalesce(t.archived_at,'')='' AND coalesce(p.archived_at,'')='' \
             AND coalesce(p.status,'')<>'archived' AND coalesce(t.due_date,'')<>'' \
             AND t.due_date >= ?2 AND t.due_date <= ?3 AND t.status NOT IN ('completed','cancelled') \
             ORDER BY t.due_date ASC, t.position ASC, t.number ASC, t.id ASC",
            &[text(workspace_id.clone()), text(week_start.clone()), text(week_end.clone())],
        )?;
        let cycles = grouped_stats(c, "cycles", "cycle_id", &workspace_id, &today)?;
        let milestones = grouped_stats(c, "milestones", "milestone_id", &workspace_id, &today)?;
        Ok(json!({
            "today": today,
            "week_start": week_start,
            "week_end": week_end,
            "projects": projects,
            "summary": summary,
            "status_counts": Value::Object(status_counts),
            "priority_counts": Value::Object(priority_counts),
            "assignees": assignees,
            "daily": daily,
            "deadlines": deadlines,
            "week_tasks": week_tasks,
            "cycles": cycles,
            "milestones": milestones,
        }))
    })
}

#[tauri::command]
pub fn tasks_page_cmd(
    db: tauri::State<'_, Database>,
    project_id: Option<String>,
    workspace_id: Option<String>,
    q: Option<String>,
    status: Option<String>,
    priority: Option<String>,
    kind: Option<String>,
    cycle_id: Option<String>,
    milestone_id: Option<String>,
    label_id: Option<String>,
    assignee_id: Option<String>,
    include_archived: Option<bool>,
    open_only: Option<bool>,
    active_projects: Option<bool>,
    due_state: Option<String>,
    due_to: Option<String>,
    today: Option<String>,
    sort: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> AppResult<Value> {
    tasks_page(
        db.inner(),
        project_id,
        workspace_id,
        q,
        status,
        priority,
        kind,
        cycle_id,
        milestone_id,
        label_id,
        assignee_id,
        include_archived,
        open_only,
        active_projects,
        due_state,
        due_to,
        today,
        sort,
        limit,
        offset,
    )
}

#[tauri::command]
pub fn activity_page_cmd(
    db: tauri::State<'_, Database>,
    workspace_id: String,
    source: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> AppResult<Value> {
    activity_page(db.inner(), workspace_id, source, limit, offset)
}

#[tauri::command]
pub fn metrics_cmd(
    db: tauri::State<'_, Database>,
    workspace_id: String,
    today: Option<String>,
    week_start: Option<String>,
    week_end: Option<String>,
) -> AppResult<Value> {
    metrics(db.inner(), workspace_id, today, week_start, week_end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn fixture() -> (Database, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!("formyx-paging-{}", domain::new_id()));
        let db = Database::open(&root.join("paging.sqlite3")).unwrap();
        let workspace = "33333333-3333-4333-8333-333333333333";
        let project = "11111111-1111-4111-8111-111111111111";
        db.with_connection(|c| {
            c.execute("INSERT INTO workspaces(id,name) VALUES (?1,'Large')", [workspace])?;
            c.execute(
                "INSERT INTO projects(id,workspace_id,name,prefix) VALUES (?1,?2,'Large','LRG')",
                [project, workspace],
            )?;
            c.execute("INSERT INTO project_sequences(project_id) VALUES (?1)", [project])?;
            for i in 0..12 {
                c.execute(
                    "INSERT INTO tasks(id,project_id,number,title,status,priority,due_date,position,completed_at,estimate,column_id) \
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,NULL)",
                    rusqlite::params![
                        format!("task-{i}"),
                        project,
                        i + 1,
                        format!("Task {i}"),
                        if i % 4 == 0 { "completed" } else { "pending" },
                        if i % 3 == 0 { "high" } else { "low" },
                        if i % 2 == 0 { format!("2026-01-{:02}", i + 10) } else { String::new() },
                        i,
                        if i % 4 == 0 { Some("2026-01-15T10:00:00.000Z") } else { None },
                        (i % 3) + 1,
                    ],
                )?;
            }
            c.execute(
                "INSERT INTO task_activity(id,task_id,project_id,event_type,summary,created_at) VALUES ('ta1','task-1',?1,'updated','Changed','2026-02-01T10:00:00.000Z')",
                [project],
            )?;
            c.execute(
                "INSERT INTO activity_logs(id,workspace_id,entity_type,entity_id,action,created_at) VALUES ('log1',?1,'task','task-1','updated','2026-02-01T10:00:00.500Z')",
                [workspace],
            )?;
            c.execute(
                "INSERT INTO activity_logs(id,workspace_id,entity_type,entity_id,action,created_at) VALUES ('log2',?1,'project',?2,'updated','2026-02-02T10:00:00.000Z')",
                [workspace, project],
            )?;
            c.execute(
                "INSERT INTO activity_logs(id,workspace_id,entity_type,entity_id,action,created_at) VALUES ('log3',?1,'project',?2,'updated','2026-02-02T10:00:30.000Z')",
                [workspace, project],
            )?;
            c.execute(
                "INSERT INTO github_commits(id,project_id,repo_full_name,sha,short_sha,branch,message,author_name,committed_at) \
                 VALUES ('c1',?1,'o/r','1234567890abcdef1234567890abcdef12345678','1234567','main','Commit','Dev','2026-02-03T10:00:00.000Z')",
                [project],
            )?;
            Ok(())
        })
        .unwrap();
        (db, root)
    }

    #[test]
    fn tasks_page_paginates_filters_and_sorts() {
        let (db, root) = fixture();
        let page = tasks_page(
            &db,
            Some("11111111-1111-4111-8111-111111111111".into()),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(5),
            Some(5),
        )
        .unwrap();
        assert_eq!(page["total"], 12);
        assert_eq!(page["items"].as_array().unwrap().len(), 5);
        assert_eq!(page["has_more"], true);
        assert_eq!(page["offset"], 5);
        let completed = tasks_page(
            &db,
            Some("11111111-1111-4111-8111-111111111111".into()),
            None,
            Some("lrg-002".into()),
            Some("pending".into()),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(true),
            Some(true),
            Some("overdue".into()),
            Some("2026-01-20".into()),
            Some("2026-01-20".into()),
            Some("due".into()),
            Some(10),
            Some(0),
        )
        .unwrap();
        assert_eq!(completed["total"], 0);
        let overdue = tasks_page(
            &db,
            Some("11111111-1111-4111-8111-111111111111".into()),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(true),
            None,
            Some("overdue".into()),
            None,
            Some("2026-01-20".into()),
            Some("due".into()),
            Some(50),
            Some(0),
        )
        .unwrap();
        assert!(overdue["total"].as_i64().unwrap() >= 1);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn activity_page_merges_sources_and_groups() {
        let (db, root) = fixture();
        let page = activity_page(
            &db,
            "33333333-3333-4333-8333-333333333333".into(),
            None,
            Some(20),
            Some(0),
        )
        .unwrap();
        let events = page["events"].as_array().unwrap();
        assert_eq!(page["total"], 4);
        assert_eq!(page["next_offset"], 4);
        assert_eq!(page["has_more"], false);
        assert_eq!(events.len(), 3);
        assert_eq!(events[0]["source"], "github");
        assert!(events
            .iter()
            .any(|event| event["action"] == "updated" && event["count"] == 2));
        let first = activity_page(
            &db,
            "33333333-3333-4333-8333-333333333333".into(),
            None,
            Some(2),
            Some(0),
        )
        .unwrap();
        assert_eq!(first["events"].as_array().unwrap().len(), 2);
        assert_eq!(first["next_offset"], 2);
        assert_eq!(first["has_more"], true);
        let second = activity_page(
            &db,
            "33333333-3333-4333-8333-333333333333".into(),
            None,
            Some(2),
            Some(first["next_offset"].as_u64().unwrap() as u32),
        )
        .unwrap();
        assert_eq!(second["next_offset"], 4);
        assert_eq!(second["has_more"], false);
        let local = activity_page(
            &db,
            "33333333-3333-4333-8333-333333333333".into(),
            Some("local".into()),
            None,
            None,
        )
        .unwrap();
        assert_eq!(local["total"], 3);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn activity_page_deduplicates_cycle_close_events() {
        let (db, root) = fixture();
        let workspace = "33333333-3333-4333-8333-333333333333";
        let project = "11111111-1111-4111-8111-111111111111";
        db.with_connection(|c| {
            c.execute(
                "INSERT INTO task_activity(id,task_id,project_id,event_type,summary,created_at) VALUES ('ta-cycle','task-2',?1,'cycle_changed','Trasladada al ciclo B','2026-02-04T10:00:00.000Z')",
                [project],
            )?;
            c.execute(
                "INSERT INTO activity_logs(id,workspace_id,entity_type,entity_id,action,created_at) VALUES ('log-cycle',?1,'tasks','task-2','moved','2026-02-04T10:00:00.500Z')",
                [workspace],
            )?;
            Ok(())
        })
        .unwrap();
        let page = activity_page(&db, workspace.into(), None, Some(20), Some(0)).unwrap();
        let events = page["events"].as_array().unwrap();
        assert!(events.iter().any(|event| {
            event["kind"] == "tasks"
                && event["action"] == "cycle_changed"
                && event["detail"] == "Trasladada al ciclo B"
        }));
        assert!(events
            .iter()
            .all(|event| !(event["entityId"] == "task-2" && event["action"] == "moved")));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn metrics_returns_aggregates() {
        let (db, root) = fixture();
        let data = metrics(
            &db,
            "33333333-3333-4333-8333-333333333333".into(),
            Some("2026-01-20".into()),
            Some("2026-01-19".into()),
            Some("2026-01-25".into()),
        )
        .unwrap();
        assert_eq!(data["projects"][0]["total"], 12);
        assert_eq!(data["projects"][0]["done"], 3);
        assert_eq!(data["summary"]["done"], 3);
        assert_eq!(data["daily"][0]["day"], "2026-01-15");
        assert_eq!(data["assignees"].as_array().unwrap().len(), 0);
        assert!(data["deadlines"].as_array().unwrap().len() <= 7);
        assert!(data["week_tasks"].is_array());
        assert!(data["cycles"].is_array());
        assert_eq!(data["status_counts"]["completed"], 3);
        let _ = std::fs::remove_dir_all(root);
    }

    fn large_fixture() -> (Database, std::path::PathBuf, String, String) {
        let root = std::env::temp_dir().join(format!("formyx-large-{}", domain::new_id()));
        let db = Database::open(&root.join("large.sqlite3")).unwrap();
        let workspace = "33333333-3333-4333-8333-333333333333".to_owned();
        let project = "11111111-1111-4111-8111-111111111111".to_owned();
        db.with_connection(|c| {
            c.execute("INSERT INTO workspaces(id,name) VALUES (?1,'Large')", [&workspace])?;
            c.execute(
                "INSERT INTO projects(id,workspace_id,name,prefix) VALUES (?1,?2,'Large','LRG')",
                [&project, &workspace],
            )?;
            c.execute("INSERT INTO project_sequences(project_id) VALUES (?1)", [&project])?;
            let tx = c.unchecked_transaction()?;
            for i in 0..3000 {
                let id = format!("task-{i}");
                tx.execute(
                    "INSERT INTO tasks(id,project_id,number,title,description,status,due_date,position) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                    rusqlite::params![id, &project, i + 1, format!("Task {i}"), "Detailed description of the large local task dataset", if i % 4 == 0 { "completed" } else { "pending" }, if i % 5 == 0 { "2026-12-01" } else { "" }, i],
                )?;
                tx.execute(
                    "INSERT INTO task_activity(id,task_id,project_id,event_type,summary,created_at) VALUES (?1,?2,?3,'created','Created',?4)",
                    rusqlite::params![format!("ta-{i}"), id, &project, format!("2026-01-{:02}T10:{:02}:00.000Z", (i % 28) + 1, i % 60)],
                )?;
            }
            for i in 0..2000 {
                tx.execute(
                    "INSERT INTO activity_logs(id,workspace_id,entity_type,entity_id,action,created_at) VALUES (?1,?2,'project',?3,'updated',?4)",
                    rusqlite::params![format!("log-{i}"), &workspace, &project, format!("2026-02-{:02}T10:{:02}:00.000Z", (i % 28) + 1, i % 60)],
                )?;
            }
            for i in 0..1000 {
                tx.execute(
                    "INSERT INTO github_commits(id,project_id,repo_full_name,sha,short_sha,branch,message,author_name,committed_at) VALUES (?1,?2,'o/r',?3,?4,'main','Commit message','Dev',?5)",
                    rusqlite::params![format!("commit-{i}"), &project, format!("{:040}", i), format!("{:07}", i), format!("2026-03-{:02}T10:{:02}:00.000Z", (i % 28) + 1, i % 60)],
                )?;
            }
            tx.commit()?;
            Ok(())
        })
        .unwrap();
        (db, root, workspace, project)
    }

    fn rss_kb() -> String {
        #[cfg(unix)]
        {
            let output = std::process::Command::new("ps")
                .args(["-o", "rss=", "-p", &std::process::id().to_string()])
                .output();
            if let Ok(output) = output {
                let value = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                if !value.is_empty() {
                    return value;
                }
            }
        }
        "n/d".to_owned()
    }

    /// Simula la instantánea anterior: tareas e historial sin límite ni paginación.
    fn legacy_snapshot(db: &Database) -> Value {
        db.with_connection(|c| {
            let mut data = Map::new();
            for (table, suffix) in [
                ("tasks", " ORDER BY position, number"),
                ("task_activity", " ORDER BY created_at ASC"),
                ("activity_logs", " ORDER BY created_at DESC LIMIT 500"),
                (
                    "github_commits",
                    " ORDER BY committed_at DESC, created_at DESC LIMIT 1000",
                ),
            ] {
                data.insert(
                    table.to_owned(),
                    Value::Array(read_rows(
                        c,
                        &format!("SELECT * FROM {table}{suffix}"),
                        &[],
                    )?),
                );
            }
            Ok(Value::Object(data))
        })
        .unwrap()
    }

    #[test]
    #[ignore]
    fn bench_snapshot_before() {
        let (db, root, _workspace, _project) = large_fixture();
        db.with_connection(|c| {
            c.execute_batch(
                "DROP INDEX IF EXISTS task_activity_project_date;
                 DROP INDEX IF EXISTS tasks_project_position;
                 DROP INDEX IF EXISTS tasks_project_updated;
                 DROP INDEX IF EXISTS tasks_project_completed;
                 DROP INDEX IF EXISTS tasks_updated;
                 DROP INDEX IF EXISTS task_activity_created;
                 DROP INDEX IF EXISTS activity_logs_created;
                 DROP INDEX IF EXISTS github_commits_date;",
            )?;
            Ok(())
        })
        .unwrap();
        let started = Instant::now();
        let value = legacy_snapshot(&db);
        let elapsed = started.elapsed();
        let serialized = serde_json::to_string(&value).unwrap();
        let rss = rss_kb();
        eprintln!(
            "before snapshot bytes={} elapsed_ms={:.2} rss_kb={rss} tasks={} task_activity={} logs={} commits={}",
            serialized.len(),
            elapsed.as_secs_f64() * 1000.0,
            value["tasks"].as_array().unwrap().len(),
            value["task_activity"].as_array().unwrap().len(),
            value["activity_logs"].as_array().unwrap().len(),
            value["github_commits"].as_array().unwrap().len(),
        );
        drop(serialized);
        drop(value);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    #[ignore]
    fn bench_snapshot_after() {
        let (db, root, workspace, project) = large_fixture();
        let started = Instant::now();
        let value = crate::product::snapshot(&db).unwrap();
        let elapsed = started.elapsed();
        let serialized = serde_json::to_string(&value).unwrap();
        let rss = rss_kb();
        eprintln!(
            "after snapshot bytes={} elapsed_ms={:.2} rss_kb={rss} tasks={} task_activity={} logs={} commits={}",
            serialized.len(),
            elapsed.as_secs_f64() * 1000.0,
            value["tasks"].as_array().unwrap().len(),
            value["task_activity"].as_array().unwrap().len(),
            value["activity_logs"].as_array().unwrap().len(),
            value["github_commits"].as_array().unwrap().len(),
        );
        drop(serialized);
        drop(value);
        let started = Instant::now();
        let page = tasks_page(
            &db,
            Some(project.clone()),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(50),
            Some(0),
        )
        .unwrap();
        eprintln!(
            "tasks_page items={} total={} elapsed_ms={:.2}",
            page["items"].as_array().unwrap().len(),
            page["total"],
            started.elapsed().as_secs_f64() * 1000.0
        );
        let started = Instant::now();
        let activity = activity_page(&db, workspace.clone(), None, Some(20), Some(0)).unwrap();
        eprintln!(
            "activity_page events={} total={} elapsed_ms={:.2}",
            activity["events"].as_array().unwrap().len(),
            activity["total"],
            started.elapsed().as_secs_f64() * 1000.0
        );
        let started = Instant::now();
        let aggregate = metrics(&db, workspace, None, None, None).unwrap();
        eprintln!(
            "metrics projects={} elapsed_ms={:.2}",
            aggregate["projects"].as_array().unwrap().len(),
            started.elapsed().as_secs_f64() * 1000.0
        );
        let _ = std::fs::remove_dir_all(root);
    }
}
