use crate::{
    database::Database,
    domain::{Project, Task, Workspace},
    errors::AppResult,
    repositories,
};
use serde::Serialize;
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseInfo {
    pub path: String,
    pub bytes: u64,
    pub schema_version: i64,
    pub journal_mode: String,
    pub foreign_keys: bool,
}
pub fn info(db: &Database) -> AppResult<DatabaseInfo> {
    db.with_connection(|conn| {
        Ok(DatabaseInfo {
            path: db.path().to_string_lossy().into_owned(),
            bytes: std::fs::metadata(db.path())?.len(),
            schema_version: conn.query_row(
                "SELECT max(version) FROM schema_migrations",
                [],
                |r| r.get(0),
            )?,
            journal_mode: conn.query_row("PRAGMA journal_mode", [], |r| r.get(0))?,
            foreign_keys: conn.query_row("PRAGMA foreign_keys", [], |r| r.get::<_, i64>(0))? == 1,
        })
    })
}
pub fn create_workspace(db: &Database, name: &str) -> AppResult<Workspace> {
    db.with_connection(|c| repositories::create_workspace(c, name))
}
pub fn create_project(
    db: &Database,
    workspace: &str,
    name: &str,
    prefix: &str,
) -> AppResult<Project> {
    db.with_connection(|c| repositories::create_project(c, workspace, name, prefix))
}
pub fn create_task(db: &Database, project: &str, title: &str) -> AppResult<Task> {
    db.with_connection(|c| repositories::create_task(c, project, title))
}
