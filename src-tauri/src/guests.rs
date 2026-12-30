//! Invitados permitidos en el repositorio GitHub original del proyecto.
//! GitHub solo se consulta: Formyx no concede ni revoca permisos remotos aquí.
use crate::{
    database::Database,
    domain,
    errors::{AppError, AppResult},
    github::Session,
};
use rusqlite::{
    params,
    types::{ToSql, ValueRef},
    Connection, OptionalExtension, TransactionBehavior,
};
use serde_json::{json, Map, Value};
use std::{collections::HashSet, sync::Mutex};

const PAGE_SIZE: usize = 100;
const MAX_PAGES: usize = 10;
const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ','now')";

static LOCK: Mutex<()> = Mutex::new(());

fn error(message: &str) -> AppError {
    AppError::new("guests", message)
}

fn invalid(message: &str) -> AppError {
    AppError::new("validation", message)
}

pub(crate) fn valid_login(input: &str) -> AppResult<String> {
    let login = input.trim().trim_start_matches('@').to_ascii_lowercase();
    if login.is_empty()
        || login.len() > 39
        || login.starts_with('-')
        || login.ends_with('-')
        || login.contains("--")
        || !login
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err(invalid("Usuario GitHub inválido."));
    }
    Ok(login)
}

fn normalize_permission(value: &str) -> Option<&'static str> {
    match value.trim().to_ascii_lowercase().as_str() {
        "admin" => Some("admin"),
        "maintain" | "maintainer" => Some("maintain"),
        "write" | "push" => Some("push"),
        "triage" => Some("triage"),
        "read" | "pull" => Some("pull"),
        _ => None,
    }
}

fn role_for(permission: &str) -> &'static str {
    match permission {
        "admin" => "admin",
        "maintain" => "maintainer",
        "push" => "developer",
        "triage" => "tester",
        _ => "viewer",
    }
}

fn permission_from_collaborator(item: &Value) -> Option<&'static str> {
    let permissions = &item["permissions"];
    for permission in ["admin", "maintain", "push", "triage", "pull"] {
        if permissions[permission].as_bool() == Some(true) {
            return normalize_permission(permission);
        }
    }
    item["role_name"].as_str().and_then(normalize_permission)
}

fn clean_actor(value: &str) -> String {
    let trimmed: String = value.trim().chars().take(120).collect();
    if trimmed.is_empty() {
        "github".to_owned()
    } else {
        trimmed
    }
}

struct Repo {
    full_name: String,
    url: String,
    is_private: bool,
}

fn linked_repo(c: &Connection, project: &str) -> AppResult<Option<Repo>> {
    Ok(c.query_row(
        "SELECT full_name,url,is_private FROM github_repositories WHERE project_id=?1",
        [project],
        |r| {
            Ok(Repo {
                full_name: r.get(0)?,
                url: r.get(1)?,
                is_private: r.get::<_, i64>(2)? != 0,
            })
        },
    )
    .optional()?)
}

fn project_workspace(c: &Connection, project: &str) -> AppResult<String> {
    domain::id(project)?;
    c.query_row(
        "SELECT workspace_id FROM projects WHERE id=?1",
        [project],
        |r| r.get(0),
    )
    .optional()?
    .ok_or_else(|| AppError::new("not_found", "Proyecto no encontrado."))
}

fn read_rows(c: &Connection, query: &str, args: &[&dyn ToSql]) -> AppResult<Vec<Value>> {
    let mut stmt = c.prepare(query)?;
    let columns: Vec<String> = stmt
        .column_names()
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    let mut rows = stmt.query(args)?;
    let mut result = Vec::new();
    while let Some(row) = rows.next()? {
        let mut map = Map::new();
        for (i, name) in columns.iter().enumerate() {
            let value = match row.get_ref(i)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(n) => json!(n),
                ValueRef::Real(f) => json!(f),
                ValueRef::Text(t) => Value::String(String::from_utf8_lossy(t).into_owned()),
                ValueRef::Blob(_) => Value::Null,
            };
            map.insert(name.clone(), value);
        }
        result.push(Value::Object(map));
    }
    Ok(result)
}

pub(crate) fn state(db: &Database, project: &str) -> AppResult<Value> {
    domain::id(project)?;
    db.with_connection(|c| {
        project_workspace(c, project)?;
        let repository = linked_repo(c, project)?.map(|r| {
            json!({
                "full_name": r.full_name,
                "url": r.url,
                "is_private": r.is_private,
            })
        });
        let guests = read_rows(
            c,
            "SELECT g.id,g.member_id,g.login,g.permission,g.role,g.status,g.source,\
             g.last_synced_at,g.created_at,g.updated_at,\
             m.name AS member_name,m.github_login AS member_login \
             FROM project_guests g JOIN members m ON m.id=g.member_id \
             WHERE g.project_id=?1 \
             ORDER BY CASE g.status WHEN 'active' THEN 0 ELSE 1 END, lower(g.login), g.id",
            &[&project],
        )?;
        let history = read_rows(
            c,
            "SELECT id,guest_id,login,action,previous_permission,permission,\
             previous_role,role,actor,source,created_at \
             FROM project_guest_history WHERE project_id=?1 \
             ORDER BY created_at DESC, id DESC LIMIT 300",
            &[&project],
        )?;
        Ok(json!({
            "repository": repository,
            "guests": guests,
            "history": history,
        }))
    })
}

pub(crate) fn fetch_collaborators(
    token: &str,
    full_name: &str,
) -> AppResult<Vec<(String, String)>> {
    let (owner, name) = crate::github::parse_repo(full_name)?;
    let mut collaborators = Vec::new();
    let mut seen = HashSet::new();
    for page in 1..=MAX_PAGES {
        let path = format!(
            "/repos/{owner}/{name}/collaborators?affiliation=all&per_page={PAGE_SIZE}&page={page}"
        );
        let data = crate::github::api_get(token, &path).map_err(|e| {
            if e.code == "remote_unavailable" {
                error("El repositorio original no está disponible o la sesión no tiene acceso para consultar colaboradores.")
            } else {
                e
            }
        })?;
        let items = data
            .as_array()
            .ok_or_else(|| error("Respuesta de colaboradores inválida."))?;
        for item in items {
            if item["type"].as_str() == Some("Bot") {
                continue;
            }
            let login = item["login"]
                .as_str()
                .ok_or_else(|| error("Colaborador remoto inválido."))?;
            if login.ends_with("[bot]") {
                continue;
            }
            let login = valid_login(login)?;
            let permission = permission_from_collaborator(item)
                .ok_or_else(|| error("No se pudieron leer los permisos de un colaborador."))?;
            if seen.insert(login.clone()) {
                collaborators.push((login, permission.to_owned()));
            }
        }
        if items.len() < PAGE_SIZE {
            return Ok(collaborators);
        }
    }
    Err(error(
        "El repositorio tiene más de 1000 colaboradores; no se modificaron los invitados locales.",
    ))
}

fn log_history(
    c: &Connection,
    project: &str,
    guest_id: Option<&str>,
    login: &str,
    action: &str,
    previous_permission: Option<&str>,
    permission: Option<&str>,
    previous_role: Option<&str>,
    role: Option<&str>,
    actor: &str,
    source: &str,
) -> AppResult<()> {
    c.execute(
        "INSERT INTO project_guest_history(id,project_id,guest_id,login,action,\
         previous_permission,permission,previous_role,role,actor,source) \
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![
            domain::new_id(),
            project,
            guest_id,
            login,
            action,
            previous_permission,
            permission,
            previous_role,
            role,
            actor,
            source
        ],
    )?;
    Ok(())
}

fn resolve_member(c: &Connection, workspace: &str, login: &str, role: &str) -> AppResult<String> {
    if let Some(id) = c
        .query_row(
            "SELECT id FROM members WHERE workspace_id=?1 AND github_login=?2 COLLATE NOCASE",
            params![workspace, login],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    {
        c.execute("UPDATE members SET role=?1 WHERE id=?2", params![role, id])?;
        return Ok(id);
    }
    if let Some(id) = c
        .query_row(
            "SELECT id FROM members WHERE workspace_id=?1 AND github_login IS NULL \
             AND lower(trim(name))=lower(?2) ORDER BY id LIMIT 1",
            params![workspace, login],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    {
        c.execute(
            "UPDATE members SET github_login=?1, role=?2 WHERE id=?3",
            params![login, role, id],
        )?;
        return Ok(id);
    }
    let id = domain::new_id();
    c.execute(
        "INSERT INTO members(id,workspace_id,name,role,github_login) VALUES(?1,?2,?3,?4,?5)",
        params![id, workspace, login, role, login],
    )?;
    Ok(id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    Added,
    Updated,
    Restored,
    Unchanged,
}

impl Change {
    fn label(self) -> &'static str {
        match self {
            Change::Added => "added",
            Change::Updated => "updated",
            Change::Restored => "restored",
            Change::Unchanged => "unchanged",
        }
    }
}

fn upsert_guest(
    c: &Connection,
    project: &str,
    workspace: &str,
    login: &str,
    permission: &str,
    source: &str,
    actor: &str,
) -> AppResult<Change> {
    let role = role_for(permission);
    let existing = c
        .query_row(
            "SELECT id,member_id,permission,role,status FROM project_guests \
             WHERE project_id=?1 AND login=?2",
            params![project, login],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            },
        )
        .optional()?;
    if let Some((id, member_id, old_permission, old_role, status)) = existing {
        c.execute(
            "UPDATE members SET role=?1 WHERE id=?2",
            params![role, member_id],
        )?;
        if status == "removed" {
            c.execute(
                &format!(
                    "UPDATE project_guests SET permission=?1, role=?2, status='active', \
                     source=?3, last_synced_at={NOW} WHERE id=?4"
                ),
                params![permission, role, source, id],
            )?;
            log_history(
                c,
                project,
                Some(&id),
                login,
                "restored",
                Some(&old_permission),
                Some(permission),
                Some(&old_role),
                Some(role),
                actor,
                source,
            )?;
            Ok(Change::Restored)
        } else if old_permission != permission || old_role != role {
            c.execute(
                &format!(
                    "UPDATE project_guests SET permission=?1, role=?2, source=?3, \
                     last_synced_at={NOW} WHERE id=?4"
                ),
                params![permission, role, source, id],
            )?;
            log_history(
                c,
                project,
                Some(&id),
                login,
                "updated",
                Some(&old_permission),
                Some(permission),
                Some(&old_role),
                Some(role),
                actor,
                source,
            )?;
            Ok(Change::Updated)
        } else {
            c.execute(
                &format!("UPDATE project_guests SET last_synced_at={NOW} WHERE id=?1"),
                [&id],
            )?;
            Ok(Change::Unchanged)
        }
    } else {
        let member_id = resolve_member(c, workspace, login, role)?;
        let id = domain::new_id();
        c.execute(
            &format!(
                "INSERT INTO project_guests(id,project_id,member_id,login,permission,role,\
                 status,source,last_synced_at) VALUES(?1,?2,?3,?4,?5,?6,'active',?7,{NOW})"
            ),
            params![id, project, member_id, login, permission, role, source],
        )?;
        log_history(
            c,
            project,
            Some(&id),
            login,
            "added",
            None,
            Some(permission),
            None,
            Some(role),
            actor,
            source,
        )?;
        Ok(Change::Added)
    }
}

fn mark_removed(
    c: &Connection,
    project: &str,
    guest_id: &str,
    login: &str,
    permission: &str,
    role: &str,
    actor: &str,
    source: &str,
) -> AppResult<()> {
    let changed = c.execute(
        "UPDATE project_guests SET status='removed', source=?1 WHERE id=?2 AND status='active'",
        params![source, guest_id],
    )?;
    if changed == 0 {
        return Ok(());
    }
    log_history(
        c,
        project,
        Some(guest_id),
        login,
        "removed",
        Some(permission),
        None,
        Some(role),
        None,
        actor,
        source,
    )
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Summary {
    pub added: usize,
    pub updated: usize,
    pub restored: usize,
    pub removed: usize,
    pub unchanged: usize,
}

pub(crate) fn apply_collaborators(
    db: &Database,
    project: &str,
    collaborators: &[(String, String)],
    actor: &str,
) -> AppResult<Summary> {
    domain::id(project)?;
    let actor = clean_actor(actor);
    db.with_connection(|c| {
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let workspace = project_workspace(&tx, project)?;
        let mut seen = HashSet::new();
        let mut summary = Summary::default();
        for (raw_login, raw_permission) in collaborators {
            let login = valid_login(raw_login)?;
            let permission = normalize_permission(raw_permission)
                .ok_or_else(|| error("Permiso de GitHub no reconocido."))?;
            if !seen.insert(login.clone()) {
                continue;
            }
            match upsert_guest(&tx, project, &workspace, &login, permission, "sync", &actor)? {
                Change::Added => summary.added += 1,
                Change::Updated => summary.updated += 1,
                Change::Restored => summary.restored += 1,
                Change::Unchanged => summary.unchanged += 1,
            }
        }
        let active: Vec<(String, String, String, String)> = {
            let mut stmt = tx.prepare(
                "SELECT id,login,permission,role FROM project_guests \
                 WHERE project_id=?1 AND status='active' ORDER BY login",
            )?;
            let rows = stmt.query_map([project], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        for (id, login, permission, role) in active {
            if !seen.contains(&login.to_ascii_lowercase()) {
                mark_removed(
                    &tx,
                    project,
                    &id,
                    &login,
                    &permission,
                    &role,
                    &actor,
                    "sync",
                )?;
                summary.removed += 1;
            }
        }
        tx.commit()?;
        Ok(summary)
    })
}

pub(crate) fn find_collaborator_permission<'a>(
    collaborators: &'a [(String, String)],
    login: &str,
) -> Option<&'a str> {
    collaborators
        .iter()
        .find(|(candidate, _)| candidate == login)
        .map(|(_, permission)| permission.as_str())
}

pub(crate) fn add_collaborator(
    db: &Database,
    project: &str,
    login: &str,
    permission: &str,
    actor: &str,
) -> AppResult<&'static str> {
    let login = valid_login(login)?;
    let permission = normalize_permission(permission)
        .ok_or_else(|| error("Permiso de GitHub no reconocido."))?;
    let actor = clean_actor(actor);
    let change = db.with_connection(|c| {
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let workspace = project_workspace(&tx, project)?;
        let change = upsert_guest(
            &tx, project, &workspace, &login, permission, "manual", &actor,
        )?;
        tx.commit()?;
        Ok(change)
    })?;
    Ok(change.label())
}

pub(crate) fn remove_guest(
    db: &Database,
    project: &str,
    login: &str,
    actor: &str,
) -> AppResult<bool> {
    let login = valid_login(login)?;
    let actor = clean_actor(actor);
    db.with_connection(|c| {
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
        project_workspace(&tx, project)?;
        let row = tx
            .query_row(
                "SELECT id,login,permission,role FROM project_guests \
                 WHERE project_id=?1 AND login=?2 AND status='active'",
                params![project, login],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()?;
        let Some((id, stored_login, permission, role)) = row else {
            tx.commit()?;
            return Ok(false);
        };
        mark_removed(
            &tx,
            project,
            &id,
            &stored_login,
            &permission,
            &role,
            &actor,
            "manual",
        )?;
        tx.commit()?;
        Ok(true)
    })
}

fn guarded<T>(f: impl FnOnce() -> AppResult<T>) -> AppResult<T> {
    let _guard = LOCK
        .try_lock()
        .map_err(|_| error("Ya hay una operación de invitados en curso."))?;
    f()
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| error("Operación interrumpida."))?
}

#[tauri::command]
pub fn guests_state(db: tauri::State<'_, Database>, project: String) -> AppResult<Value> {
    state(db.inner(), &project)
}

#[tauri::command]
pub async fn guests_sync(
    db: tauri::State<'_, Database>,
    session: tauri::State<'_, Session>,
    project: String,
) -> AppResult<Value> {
    domain::id(&project)?;
    let token = session
        .token()?
        .ok_or_else(|| error("Conecta GitHub primero."))?;
    let actor = session.login()?.unwrap_or_else(|| "github".to_owned());
    let path = db.path().to_owned();
    blocking(move || {
        guarded(|| {
            let db = Database::deferred(&path);
            let repo = db
                .with_connection(|c| linked_repo(c, &project))?
                .ok_or_else(|| {
                    error(
                        "Vincula el proyecto a un repositorio de GitHub antes de sincronizar invitados.",
                    )
                })?;
            let collaborators = fetch_collaborators(&token, &repo.full_name)?;
            let summary = apply_collaborators(&db, &project, &collaborators, &actor)?;
            Ok(json!({
                "added": summary.added,
                "updated": summary.updated,
                "restored": summary.restored,
                "removed": summary.removed,
                "unchanged": summary.unchanged,
                "total": collaborators.len(),
            }))
        })
    })
    .await
}

#[tauri::command]
pub async fn guests_add(
    db: tauri::State<'_, Database>,
    session: tauri::State<'_, Session>,
    project: String,
    login: String,
) -> AppResult<Value> {
    domain::id(&project)?;
    let login = valid_login(&login)?;
    let token = session
        .token()?
        .ok_or_else(|| error("Conecta GitHub primero."))?;
    let actor = session.login()?.unwrap_or_else(|| "github".to_owned());
    let path = db.path().to_owned();
    blocking(move || {
        guarded(|| {
            let db = Database::deferred(&path);
            let repo = db
                .with_connection(|c| linked_repo(c, &project))?
                .ok_or_else(|| {
                    error(
                        "Vincula el proyecto a un repositorio de GitHub antes de agregar invitados.",
                    )
                })?;
            let collaborators = fetch_collaborators(&token, &repo.full_name)?;
            let permission = find_collaborator_permission(&collaborators, &login)
                .ok_or_else(|| {
                    error("El usuario no está permitido en el repositorio original de GitHub.")
                })?
                .to_owned();
            let status = add_collaborator(&db, &project, &login, &permission, &actor)?;
            Ok(json!({
                "login": login,
                "permission": permission,
                "role": role_for(&permission),
                "status": status,
            }))
        })
    })
    .await
}

#[tauri::command]
pub fn guests_remove(
    db: tauri::State<'_, Database>,
    session: tauri::State<'_, Session>,
    project: String,
    login: String,
) -> AppResult<Value> {
    let login = valid_login(&login)?;
    let actor = session
        .login()
        .ok()
        .flatten()
        .unwrap_or_else(|| "local".to_owned());
    let removed = remove_guest(db.inner(), &project, &login, &actor)?;
    Ok(json!({"login": login, "removed": removed}))
}

#[tauri::command]
pub fn guests_open(db: tauri::State<'_, Database>, project: String, kind: String) -> AppResult<()> {
    let repo = db
        .with_connection(|c| linked_repo(c, &project))?
        .ok_or_else(|| error("Vincula el proyecto a un repositorio de GitHub primero."))?;
    let (owner, name) = crate::github::parse_repo(&repo.full_name)?;
    let url = match kind.as_str() {
        "access" => format!("https://github.com/{owner}/{name}/settings/access"),
        "repo" => format!("https://github.com/{owner}/{name}"),
        _ => return Err(error("Acción inválida.")),
    };
    open::that(url).map_err(|_| error("No se pudo abrir GitHub."))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORKSPACE: &str = "33333333-3333-4333-8333-333333333333";
    const OTHER_WORKSPACE: &str = "44444444-4444-4444-8444-444444444444";
    const PROJECT: &str = "11111111-1111-4111-8111-111111111111";
    const OTHER_PROJECT: &str = "22222222-2222-4222-8222-222222222222";

    fn setup() -> (Database, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!("formyx-guests-{}", domain::new_id()));
        let db = Database::open(&root.join("guests.sqlite3")).unwrap();
        db.with_connection(|c| {
            c.execute_batch(&format!(
                "INSERT INTO workspaces(id,name) VALUES ('{WORKSPACE}','Workspace'),('{OTHER_WORKSPACE}','Other');
                 INSERT INTO projects(id,workspace_id,name,prefix) VALUES ('{PROJECT}','{WORKSPACE}','Project','PRO'),('{OTHER_PROJECT}','{OTHER_WORKSPACE}','Other','ALT');
                 INSERT INTO project_sequences(project_id) VALUES ('{PROJECT}'),('{OTHER_PROJECT}');
                 INSERT INTO github_repositories(id,project_id,owner,name,full_name,url,github_id) VALUES ('repo','{PROJECT}','owner','code','owner/code','https://github.com/owner/code',123);"
            ))?;
            Ok(())
        })
        .unwrap();
        (db, root)
    }

    fn cleanup(root: &std::path::Path) {
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn permission_mapping_and_login_validation() {
        assert_eq!(normalize_permission("write"), Some("push"));
        assert_eq!(normalize_permission("read"), Some("pull"));
        assert_eq!(normalize_permission("maintainer"), Some("maintain"));
        assert_eq!(normalize_permission("unknown"), None);
        assert_eq!(role_for("admin"), "admin");
        assert_eq!(role_for("maintain"), "maintainer");
        assert_eq!(role_for("push"), "developer");
        assert_eq!(role_for("triage"), "tester");
        assert_eq!(role_for("pull"), "viewer");
        assert_eq!(
            permission_from_collaborator(&json!({"permissions": {"admin": true, "push": true}})),
            Some("admin")
        );
        assert_eq!(
            permission_from_collaborator(&json!({"permissions": {"push": true}})),
            Some("push")
        );
        assert_eq!(
            permission_from_collaborator(&json!({"permissions": {"pull": true}})),
            Some("pull")
        );
        assert_eq!(
            permission_from_collaborator(&json!({"role_name": "triage"})),
            Some("triage")
        );
        assert_eq!(
            permission_from_collaborator(&json!({"permissions": {}})),
            None
        );
        assert_eq!(valid_login(" @Alice ").unwrap(), "alice");
        assert!(valid_login("bad--name").is_err());
        assert!(valid_login("-bad").is_err());
        assert!(valid_login("bad-").is_err());
        assert!(valid_login("bad_name").is_err());
        assert!(valid_login("").is_err());
    }

    #[test]
    fn sync_imports_members_and_tracks_history() {
        let (db, root) = setup();
        let summary = apply_collaborators(
            &db,
            PROJECT,
            &[
                ("alice".into(), "push".into()),
                ("Bob".into(), "admin".into()),
            ],
            "octocat",
        )
        .unwrap();
        assert_eq!(
            summary,
            Summary {
                added: 2,
                ..Summary::default()
            }
        );

        let data = state(&db, PROJECT).unwrap();
        assert_eq!(data["repository"]["full_name"], "owner/code");
        assert_eq!(data["guests"].as_array().unwrap().len(), 2);
        assert_eq!(data["guests"][0]["login"], "alice");
        assert_eq!(data["guests"][0]["role"], "developer");
        assert_eq!(data["guests"][1]["login"], "bob");
        assert_eq!(data["guests"][1]["permission"], "admin");
        assert_eq!(data["guests"][1]["role"], "admin");
        assert_eq!(data["history"].as_array().unwrap().len(), 2);
        assert_eq!(data["history"][0]["action"], "added");
        assert_eq!(data["history"][0]["actor"], "octocat");
        assert_eq!(data["history"][0]["source"], "sync");

        let alice_member: String = db
            .with_connection(|c| {
                Ok(c.query_row(
                    "SELECT id FROM members WHERE github_login='alice' AND workspace_id=?1",
                    [WORKSPACE],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        let task = crate::product::save(
            &db,
            "tasks",
            None,
            Some(PROJECT.to_owned()),
            json!({"title": "Asignada a invitada", "assignee_id": alice_member}),
        )
        .unwrap();
        let assignee: Option<String> = db
            .with_connection(|c| {
                Ok(c.query_row(
                    "SELECT assignee_id FROM tasks WHERE id=?1",
                    [task.as_str()],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(assignee.as_deref(), Some(alice_member.as_str()));

        let second = apply_collaborators(
            &db,
            PROJECT,
            &[
                ("alice".into(), "push".into()),
                ("bob".into(), "admin".into()),
            ],
            "octocat",
        )
        .unwrap();
        assert_eq!(
            second,
            Summary {
                unchanged: 2,
                ..Summary::default()
            }
        );
        let history_count: i64 = db
            .with_connection(|c| {
                Ok(c.query_row(
                    "SELECT count(*) FROM project_guest_history WHERE project_id=?1",
                    [PROJECT],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(history_count, 2);

        let changed = apply_collaborators(
            &db,
            PROJECT,
            &[
                ("alice".into(), "push".into()),
                ("bob".into(), "maintain".into()),
            ],
            "octocat",
        )
        .unwrap();
        assert_eq!(changed.updated, 1);
        let data = state(&db, PROJECT).unwrap();
        let bob = data["guests"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["login"] == "bob")
            .unwrap();
        assert_eq!(bob["permission"], "maintain");
        assert_eq!(bob["role"], "maintainer");
        let bob_role: String = db
            .with_connection(|c| {
                Ok(c.query_row(
                    "SELECT role FROM members WHERE github_login='bob' AND workspace_id=?1",
                    [WORKSPACE],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(bob_role, "maintainer");
        let updated = &data["history"][0];
        assert_eq!(updated["action"], "updated");
        assert_eq!(updated["login"], "bob");
        assert_eq!(updated["previous_permission"], "admin");
        assert_eq!(updated["permission"], "maintain");
        assert_eq!(updated["previous_role"], "admin");
        assert_eq!(updated["role"], "maintainer");

        let removed = apply_collaborators(
            &db,
            PROJECT,
            &[("bob".into(), "maintain".into())],
            "octocat",
        )
        .unwrap();
        assert_eq!(removed.removed, 1);
        let data = state(&db, PROJECT).unwrap();
        let alice = data["guests"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["login"] == "alice")
            .unwrap();
        assert_eq!(alice["status"], "removed");
        assert_eq!(data["history"][0]["action"], "removed");
        assert_eq!(data["history"][0]["login"], "alice");
        assert_eq!(data["history"][0]["previous_permission"], "push");
        assert!(data["history"][0]["permission"].is_null());
        let still_assigned: String = db
            .with_connection(|c| {
                Ok(c.query_row(
                    "SELECT assignee_id FROM tasks WHERE id=?1",
                    [task.as_str()],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(still_assigned, alice_member);

        let restored = apply_collaborators(
            &db,
            PROJECT,
            &[
                ("alice".into(), "triage".into()),
                ("bob".into(), "maintain".into()),
            ],
            "octocat",
        )
        .unwrap();
        assert_eq!(restored.restored, 1);
        let data = state(&db, PROJECT).unwrap();
        let alice = data["guests"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["login"] == "alice")
            .unwrap();
        assert_eq!(alice["status"], "active");
        assert_eq!(alice["member_id"], alice_member);
        assert_eq!(alice["role"], "tester");
        assert_eq!(data["history"][0]["action"], "restored");
        cleanup(&root);
    }

    #[test]
    fn manual_add_adopts_local_member_and_remove_keeps_task() {
        let (db, root) = setup();
        let local_id = domain::new_id();
        let task_id = domain::new_id();
        db.with_connection(|c| {
            c.execute(
                "INSERT INTO members(id,workspace_id,name,role) VALUES (?1,?2,'Alice','developer')",
                params![local_id, WORKSPACE],
            )?;
            c.execute(
                "INSERT INTO tasks(id,project_id,number,title,assignee_id) VALUES (?1,?2,1,'Tarea local',?3)",
                params![task_id, PROJECT, local_id],
            )?;
            Ok(())
        })
        .unwrap();
        let status = add_collaborator(&db, PROJECT, "alice", "triage", "octocat").unwrap();
        assert_eq!(status, "added");
        let data = state(&db, PROJECT).unwrap();
        assert_eq!(data["guests"][0]["member_id"], local_id);
        assert_eq!(data["guests"][0]["role"], "tester");
        assert_eq!(data["guests"][0]["source"], "manual");
        assert_eq!(data["history"][0]["action"], "added");
        assert_eq!(data["history"][0]["actor"], "octocat");
        let (login, role): (String, String) = db
            .with_connection(|c| {
                Ok(c.query_row(
                    "SELECT github_login,role FROM members WHERE id=?1",
                    [&local_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?)
            })
            .unwrap();
        assert_eq!(login, "alice");
        assert_eq!(role, "tester");

        assert!(remove_guest(&db, PROJECT, "alice", "local").is_ok_and(|removed| removed));
        assert!(!remove_guest(&db, PROJECT, "alice", "local").unwrap());
        let data = state(&db, PROJECT).unwrap();
        assert_eq!(data["guests"][0]["status"], "removed");
        assert_eq!(data["history"][0]["action"], "removed");
        assert_eq!(data["history"][0]["actor"], "local");
        assert_eq!(data["history"][0]["source"], "manual");
        let assignee: String = db
            .with_connection(|c| {
                Ok(c.query_row(
                    "SELECT assignee_id FROM tasks WHERE id=?1",
                    [&task_id],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(assignee, local_id);
        let member_count: i64 = db
            .with_connection(|c| {
                Ok(c.query_row(
                    "SELECT count(*) FROM members WHERE workspace_id=?1",
                    [WORKSPACE],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(member_count, 1);

        let restored = add_collaborator(&db, PROJECT, "alice", "write", "local").unwrap();
        assert_eq!(restored, "restored");
        let data = state(&db, PROJECT).unwrap();
        assert_eq!(data["guests"][0]["status"], "active");
        assert_eq!(data["guests"][0]["permission"], "push");
        assert_eq!(data["guests"][0]["role"], "developer");
        assert_eq!(data["history"][0]["action"], "restored");
        cleanup(&root);
    }

    #[test]
    fn scope_trigger_rejects_member_from_other_workspace() {
        let (db, root) = setup();
        let foreign = domain::new_id();
        db.with_connection(|c| {
            c.execute(
                "INSERT INTO members(id,workspace_id,name,role,github_login) VALUES (?1,?2,'eve','developer','eve')",
                params![foreign, OTHER_WORKSPACE],
            )?;
            let result = c.execute(
                "INSERT INTO project_guests(id,project_id,member_id,login,permission,role) VALUES (?1,?2,?3,'eve','push','developer')",
                params![domain::new_id(), PROJECT, foreign],
            );
            assert!(result.is_err());
            let mismatch = c.execute(
                "INSERT INTO members(id,workspace_id,name,role,github_login) VALUES (?1,?2,'frank','developer','frank')",
                params![domain::new_id(), WORKSPACE],
            );
            assert!(mismatch.is_ok());
            let wrong_login = c.execute(
                "INSERT INTO project_guests(id,project_id,member_id,login,permission,role) VALUES (?1,?2,(SELECT id FROM members WHERE github_login='frank'),'other','push','developer')",
                params![domain::new_id(), PROJECT],
            );
            assert!(wrong_login.is_err());
            Ok(())
        })
        .unwrap();
        cleanup(&root);
    }
}
