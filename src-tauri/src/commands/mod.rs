use crate::{
    database::Database,
    errors::AppResult,
    product,
    services::{self, DatabaseInfo},
};
use serde_json::Value;

#[tauri::command]
pub fn database_info(db: tauri::State<'_, Database>) -> AppResult<DatabaseInfo> {
    services::info(db.inner())
}

#[tauri::command]
pub fn snapshot(db: tauri::State<'_, Database>) -> AppResult<Value> {
    product::snapshot(db.inner())
}

#[tauri::command]
pub fn save_entity(
    db: tauri::State<'_, Database>,
    table: String,
    id: Option<String>,
    scope: Option<String>,
    values: Value,
    labels: Option<Vec<String>>,
    checklist: Option<product::ChecklistChange>,
) -> AppResult<String> {
    product::save_with_checklist(db.inner(), &table, id, scope, values, labels, checklist)
}

#[tauri::command]
pub fn delete_entity(
    db: tauri::State<'_, Database>,
    table: String,
    id: String,
) -> AppResult<()> {
    product::remove(db.inner(), &table, &id)
}

#[tauri::command]
pub fn create_project_with_template(
    db: tauri::State<'_, Database>,
    workspace: String,
    name: String,
    prefix: String,
    description: Option<String>,
    icon: Option<String>,
    color: Option<String>,
    repository_url: Option<String>,
    template: String,
) -> AppResult<String> {
    product::create_project_with_template(
        db.inner(),
        &workspace,
        &name,
        &prefix,
        description,
        icon,
        color,
        repository_url,
        &template,
    )
}

#[tauri::command]
pub fn duplicate_project(db: tauri::State<'_, Database>, id: String) -> AppResult<String> {
    product::duplicate_project(db.inner(), &id)
}

#[tauri::command]
pub fn toggle_project_favorite(
    db: tauri::State<'_, Database>,
    id: String,
    favorite: bool,
) -> AppResult<()> {
    product::toggle_project_favorite(db.inner(), &id, favorite)
}

#[tauri::command]
pub fn reorder_columns(
    db: tauri::State<'_, Database>,
    project_id: String,
    ordered_ids: Vec<String>,
) -> AppResult<()> {
    product::reorder_columns(db.inner(), &project_id, ordered_ids)
}

#[tauri::command]
pub fn duplicate_column(db: tauri::State<'_, Database>, id: String) -> AppResult<String> {
    product::duplicate_column(db.inner(), &id)
}

#[tauri::command]
pub fn delete_column_with_transfer(
    db: tauri::State<'_, Database>,
    id: String,
    target_column_id: Option<String>,
) -> AppResult<()> {
    product::delete_column_with_transfer(db.inner(), &id, target_column_id)
}

#[tauri::command]
pub fn move_task_to_column(
    db: tauri::State<'_, Database>,
    id: String,
    column_id: String,
    before: Option<String>,
) -> AppResult<()> {
    product::move_task_to_column(db.inner(), &id, &column_id, before)
}

#[tauri::command]
pub fn close_cycle(
    db: tauri::State<'_, Database>,
    id: String,
    target_cycle_id: Option<String>,
) -> AppResult<usize> {
    product::close_cycle(db.inner(), &id, target_cycle_id)
}

#[tauri::command]
pub fn move_task(
    db: tauri::State<'_, Database>,
    id: String,
    status: String,
    before: Option<String>,
) -> AppResult<()> {
    product::move_task(db.inner(), &id, &status, before)
}

#[tauri::command]
pub fn save_checklist_item(
    db: tauri::State<'_, Database>,
    id: Option<String>,
    task_id: String,
    title: Option<String>,
    completed: Option<bool>,
) -> AppResult<String> {
    product::save_checklist_item(db.inner(), id, task_id, title, completed)
}

#[tauri::command]
pub fn delete_checklist_item(db: tauri::State<'_, Database>, id: String) -> AppResult<()> {
    product::delete_checklist_item(db.inner(), &id)
}

#[tauri::command]
pub fn link_task_commit(
    db: tauri::State<'_, Database>,
    task_id: String,
    commit_id: String,
) -> AppResult<String> {
    product::link_task_commit(db.inner(), &task_id, &commit_id)
}

#[tauri::command]
pub fn unlink_task_commit(
    db: tauri::State<'_, Database>,
    task_id: String,
    commit_id: String,
) -> AppResult<()> {
    product::unlink_task_commit(db.inner(), &task_id, &commit_id)
}

#[tauri::command]
pub fn dismiss_commit_suggestion(
    db: tauri::State<'_, Database>,
    task_id: String,
    commit_id: String,
) -> AppResult<()> {
    product::dismiss_commit_suggestion(db.inner(), &task_id, &commit_id)
}

#[tauri::command]
pub fn set_labels(
    db: tauri::State<'_, Database>,
    id: String,
    labels: Vec<String>,
) -> AppResult<()> {
    product::set_labels(db.inner(), &id, labels)
}

#[tauri::command]
pub fn save_setting(
    db: tauri::State<'_, Database>,
    key: String,
    value: String,
) -> AppResult<()> {
    product::setting(db.inner(), &key, &value)
}

#[tauri::command]
pub fn create_backup(db: tauri::State<'_, Database>) -> AppResult<String> {
    product::backup(db.inner())
}

#[tauri::command]
pub fn list_backups(db: tauri::State<'_, Database>) -> AppResult<Value> {
    product::list_backups(db.inner())
}

#[tauri::command]
pub fn restore_backup(db: tauri::State<'_, Database>, name: String) -> AppResult<String> {
    product::restore(db.inner(), &name)
}

#[tauri::command]
pub fn import_issue(
    db: tauri::State<'_, Database>,
    project: String,
    key: String,
) -> AppResult<String> {
    product::import_issue(db.inner(), &project, &key)
}

#[tauri::command]
pub fn export_workspace(db: tauri::State<'_, Database>, id: String) -> AppResult<String> {
    product::export_workspace(db.inner(), &id)
}

#[tauri::command]
pub fn import_workspace(db: tauri::State<'_, Database>, content: String) -> AppResult<String> {
    product::import_workspace(db.inner(), &content)
}

#[tauri::command]
pub fn open_data_folder(db: tauri::State<'_, Database>, kind: String) -> AppResult<()> {
    product::open_data_folder(db.inner(), &kind)
}

#[tauri::command]
pub fn refresh_issue(
    db: tauri::State<'_, Database>,
    project: String,
    key: String,
) -> AppResult<String> {
    product::refresh_issue(db.inner(), &project, &key)
}

#[tauri::command]
pub fn open_repository(db: tauri::State<'_, Database>, id: String) -> AppResult<()> {
    product::open_repository(db.inner(), &id)
}
