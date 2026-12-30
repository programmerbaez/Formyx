use super::*;
use super::checklist::{save_with_checklist, write_checklist, ChecklistChange};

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

        if table == "cycles" {
            let (project_id, start_date, end_date, status): (String, String, String, String) = tx
                .query_row(
                    "SELECT project_id,start_date,end_date,status FROM cycles WHERE id=?1",
                    [&id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )?;
            if status == "active" {
                let overlap: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM cycles WHERE project_id=?1 AND id<>?2 AND status='active' AND start_date<=?3 AND end_date>=?4)",
                    params![project_id, &id, &end_date, &start_date],
                    |r| r.get(0),
                )?;
                if overlap {
                    return Err(invalid(
                        "No puede haber dos ciclos activos solapados en el mismo proyecto.",
                    ));
                }
            }
        }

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

pub fn close_cycle(
    db: &Database,
    id: &str,
    target_cycle_id: Option<String>,
) -> AppResult<usize> {
    domain::id(id)?;
    if let Some(ref target) = target_cycle_id {
        domain::id(target)?;
    }
    db.with_connection(|conn| {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (project_id, cycle_name, status): (String, String, String) = tx
            .query_row(
                "SELECT project_id,name,status FROM cycles WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(|_| missing())?;
        active_parent(&tx, "projects", &project_id)?;
        if status == "completed" {
            return Err(invalid("El ciclo ya está cerrado."));
        }

        let target_name: Option<String> = if let Some(ref target) = target_cycle_id {
            if target == id {
                return Err(invalid(
                    "El ciclo destino debe ser distinto del ciclo que se cierra.",
                ));
            }
            let target_row: Option<(String, String, String)> = tx
                .query_row(
                    "SELECT project_id,name,status FROM cycles WHERE id=?1",
                    [target],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            let (target_project, target_name, target_status) =
                target_row.ok_or_else(|| invalid("Ciclo de destino no encontrado."))?;
            if target_project != project_id {
                return Err(invalid("El ciclo destino pertenece a otro proyecto."));
            }
            if target_status == "completed" {
                return Err(invalid("El ciclo destino ya está cerrado."));
            }
            Some(target_name)
        } else {
            None
        };

        let task_ids: Vec<String> = {
            let mut stmt = tx.prepare(
                "SELECT id FROM tasks WHERE cycle_id=?1 AND status NOT IN ('completed','cancelled') ORDER BY position,number,id",
            )?;
            let ids = stmt
                .query_map([id], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            ids
        };
        let target_ref = target_cycle_id.as_deref();
        let summary = match &target_name {
            Some(name) => format!("Trasladada al ciclo {name} al cerrar {cycle_name}"),
            None => format!("Trasladada al backlog al cerrar {cycle_name}"),
        };
        for task_id in &task_ids {
            tx.execute(
                "UPDATE tasks SET cycle_id=?2 WHERE id=?1",
                params![task_id, target_ref],
            )?;
            log_task_activity(
                &tx,
                task_id,
                &project_id,
                "cycle_changed",
                &summary,
                json!({
                    "from_cycle_id": id,
                    "from_cycle": cycle_name,
                    "to_cycle_id": target_ref,
                    "to_cycle": target_name,
                    "reason": "cycle_closed"
                }),
            )?;
            let w = workspace_for(&tx, "tasks", task_id)?;
            log(&tx, &w, "tasks", task_id, "moved")?;
        }

        tx.execute(
            "UPDATE cycles SET status='completed' WHERE id=?1",
            [id],
        )?;
        let w = workspace_for(&tx, "cycles", id)?;
        log(&tx, &w, "cycles", id, "completed")?;
        tx.commit()?;
        Ok(task_ids.len())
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
