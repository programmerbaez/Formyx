use super::crud::save_with_checklist_tx;
use super::*;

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

// The editor sends a before/after snapshot only when the checklist changed.
// Refuse stale edits so a background team sync cannot be silently overwritten.
pub(super) fn write_checklist(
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
            Ok(ChecklistEntry {
                id: Some(r.get(0)?),
                title: r.get(1)?,
                completed: r.get::<_, i64>(2)? == 1,
                item_type: r.get(3)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    if current != change.before {
        return Err(invalid("Los ítems cambiaron desde que abriste la tarea. Cierra y vuelve a abrir para revisar los cambios."));
    }
    if change.after.len() > 1000 {
        return Err(invalid(
            "Se permiten como máximo 1000 ítems y criterios por tarea.",
        ));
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
            conn.execute(
                "DELETE FROM task_checklist_items WHERE id=?1 AND task_id=?2 AND project_id=?3",
                params![id, task, project],
            )?;
            log_task_activity(
                conn,
                task,
                project,
                "checklist_removed",
                &format!("Elemento eliminado: {}", old.title),
                json!({"item_type":old.item_type}),
            )?;
        }
    }
    for (index, entry) in after.iter().enumerate() {
        let position = index as i64;
        let completed = if entry.completed { 1_i64 } else { 0_i64 };
        if let Some(id) = &entry.id {
            let old = current
                .iter()
                .find(|r| r.id.as_ref() == Some(id))
                .ok_or_else(missing)?;
            if old != entry {
                conn.execute("UPDATE task_checklist_items SET title=?2,completed=?3,item_type=?4,position=?5 WHERE id=?1 AND task_id=?6 AND project_id=?7",
                    params![id,entry.title,completed,entry.item_type,position,task,project])?;
                let event = if old.completed != entry.completed {
                    "checklist_toggled"
                } else {
                    "checklist_updated"
                };
                log_task_activity(
                    conn,
                    task,
                    project,
                    event,
                    &format!(
                        "{}: {}",
                        if entry.completed {
                            "Elemento completado"
                        } else {
                            "Elemento pendiente"
                        },
                        entry.title
                    ),
                    json!({"item_type":entry.item_type,"completed":entry.completed}),
                )?;
            } else {
                conn.execute("UPDATE task_checklist_items SET position=?2 WHERE id=?1 AND task_id=?3 AND project_id=?4 AND position!=?2",params![id,position,task,project])?;
            }
        } else {
            conn.execute("INSERT INTO task_checklist_items(id,task_id,project_id,title,completed,position,item_type) VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![domain::new_id(),task,project,entry.title,completed,position,entry.item_type])?;
            log_task_activity(
                conn,
                task,
                project,
                "checklist_added",
                &format!("Elemento añadido: {}", entry.title),
                json!({"item_type":entry.item_type,"completed":entry.completed}),
            )?;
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
