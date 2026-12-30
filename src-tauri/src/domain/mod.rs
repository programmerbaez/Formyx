use crate::errors::{AppError, AppResult};
use serde::Serialize;
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: String,
    pub name: String,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub workspace_id: String,
    pub name: String,
    pub prefix: String,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub project_id: String,
    pub number: i64,
    pub title: String,
    pub position: i64,
}
pub fn required(value: &str, max: usize) -> AppResult<&str> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > max || value.contains('\0') {
        return Err(AppError::new(
            "validation",
            "Texto obligatorio vacío o demasiado largo.",
        ));
    }
    Ok(value)
}
pub fn id(value: &str) -> AppResult<()> {
    if uuid::Uuid::parse_str(value).is_err() {
        return Err(AppError::new("validation", "Identificador inválido."));
    }
    Ok(())
}
pub fn prefix(value: &str) -> AppResult<String> {
    let value = value.trim().to_ascii_uppercase();
    if !(2..=12).contains(&value.len())
        || !value
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    {
        return Err(AppError::new(
            "validation",
            "El prefijo debe tener entre 2 y 12 letras ASCII o números.",
        ));
    }
    Ok(value)
}
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
