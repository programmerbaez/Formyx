use crate::{
    domain::{self, Project, Task, Workspace},
    errors::{AppError, AppResult},
};
use rusqlite::{params, Connection, TransactionBehavior};

fn activity(conn: &Connection, workspace: &str, kind: &str, entity: &str) -> AppResult<()> {
    conn.execute("INSERT INTO activity_logs(id,workspace_id,entity_type,entity_id,action) VALUES (?1,?2,?3,?4,'created')", params![domain::new_id(),workspace,kind,entity])?;
    Ok(())
}
pub fn create_workspace(conn: &mut Connection, name: &str) -> AppResult<Workspace> {
    let item = Workspace {
        id: domain::new_id(),
        name: domain::required(name, 120)?.to_owned(),
    };
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute(
        "INSERT INTO workspaces(id,name) VALUES (?1,?2)",
        params![item.id, item.name],
    )?;
    activity(&tx, &item.id, "workspace", &item.id)?;
    tx.commit()?;
    Ok(item)
}
pub fn create_project(
    conn: &mut Connection,
    workspace: &str,
    name: &str,
    prefix: &str,
) -> AppResult<Project> {
    domain::id(workspace)?;
    let item = Project {
        id: domain::new_id(),
        workspace_id: workspace.to_owned(),
        name: domain::required(name, 120)?.to_owned(),
        prefix: domain::prefix(prefix)?,
    };
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let count = tx.execute("INSERT INTO projects(id,workspace_id,name,prefix) SELECT ?1,id,?3,?4 FROM workspaces WHERE id=?2 AND archived_at IS NULL",params![item.id,workspace,item.name,item.prefix])?;
    if count != 1 {
        return Err(AppError::new("not_found", "Espacio activo no encontrado."));
    }
    tx.execute(
        "INSERT INTO project_sequences(project_id) VALUES (?1)",
        [&item.id],
    )?;
    activity(&tx, workspace, "project", &item.id)?;
    tx.commit()?;
    Ok(item)
}
pub fn create_task(conn: &mut Connection, project: &str, title: &str) -> AppResult<Task> {
    domain::id(project)?;
    let title = domain::required(title, 240)?.to_owned();
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let workspace: String = tx.query_row("SELECT p.workspace_id FROM projects p JOIN workspaces w ON w.id=p.workspace_id WHERE p.id=?1 AND p.archived_at IS NULL AND p.status!='archived' AND w.archived_at IS NULL",[project],|r| r.get(0)).map_err(|e| if matches!(&e,rusqlite::Error::QueryReturnedNoRows) { AppError::new("not_found","Proyecto activo no encontrado.") } else { e.into() })?;
    let number: i64 = tx.query_row(
        "SELECT next_number FROM project_sequences WHERE project_id=?1",
        [project],
        |r| r.get(0),
    )?;
    let next = number
        .checked_add(1)
        .ok_or_else(|| AppError::new("sequence", "Secuencia agotada."))?;
    let position: i64 = tx.query_row(
        "SELECT coalesce(max(position),-1) FROM tasks WHERE project_id=?1 AND status='backlog'",
        [project],
        |r| r.get(0),
    )?;
    let position = position
        .checked_add(1)
        .ok_or_else(|| AppError::new("position", "Posición agotada."))?;
    let item = Task {
        id: domain::new_id(),
        project_id: project.to_owned(),
        number,
        title,
        position,
    };
    tx.execute(
        "UPDATE project_sequences SET next_number=?2 WHERE project_id=?1",
        params![project, next],
    )?;
    tx.execute(
        "INSERT INTO tasks(id,project_id,number,title,position) VALUES (?1,?2,?3,?4,?5)",
        params![item.id, project, number, item.title, position],
    )?;
    activity(&tx, &workspace, "task", &item.id)?;
    tx.commit()?;
    Ok(item)
}
