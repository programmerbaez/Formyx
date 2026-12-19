//! Explicit opt-in collaboration. Never writes to a public repository.
use crate::{database::Database, domain, errors::{AppError, AppResult}, github::Session};
use reqwest::{blocking::Client, Method};
use rusqlite::{params, params_from_iter, types::{Value as Sql, ValueRef}, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{io::Read, sync::Mutex, time::Duration};

static LOCK: Mutex<()> = Mutex::new(());
const LIMIT: usize = 5_000_000;
const PROJECT_FIELDS: &str = "name,description,icon,color,status,priority,version,start_date,target_date";
// Only these fields are transmitted; credentials, preferences, local paths and caches are excluded.
const TABLES: &[(&str, &str, &str)] = &[
    ("project_columns","board.md","id,name,description,color,position,category,collapsed,archived_at"),
    ("cycles","cycles.md","id,name,description,start_date,end_date,status"),
    ("milestones","milestones.md","id,name,description,target_date,status,version"),
    ("labels","labels.md","id,name,color"),
    ("rules","rules.md","id,name,trigger_status,action_priority,enabled"),
    ("documents","documents.md","id,parent_id,title,body"),
    ("team_members","collaborators.md","id,login"),
    ("tasks","tasks.md","id,number,title,description,status,priority,kind,estimate,due_date,position,external_id,column_id,cycle_id,milestone_id,assignee_id,created_at,archived_at"),
    ("task_checklist_items","checklists.md","id,task_id,title,completed,position"),
    ("task_labels","task-labels.md","task_id,label_id"),
];
fn error(message: &str) -> AppError { AppError::new("team_sync", message) }
fn read_rows(c: &Connection, query: &str, project: &str) -> AppResult<Vec<Value>> {
    let mut stmt = c.prepare(query)?;
    let keys: Vec<String> = stmt.column_names().iter().map(|v| v.to_string()).collect();
    let result = stmt.query_map([project], |r| {
        let mut obj = serde_json::Map::new();
        for (i, key) in keys.iter().enumerate() {
            let v = match r.get_ref(i)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(n) => json!(n),
                ValueRef::Text(s) => json!(String::from_utf8_lossy(s)),
                _ => Value::Null,
            };
            obj.insert(key.clone(), v);
        }
        Ok(Value::Object(obj))
    })?.collect::<Result<Vec<_>, _>>()?;
    Ok(result)
}
fn snapshot(c: &Connection, project: &str) -> AppResult<Value> {
    let source: i64 = c.query_row("SELECT github_id FROM github_repositories WHERE project_id=?1 AND github_id IS NOT NULL", [project], |r| r.get(0))
        .map_err(|_| error("Vincula e importa primero el repositorio de código."))?;
    let p = read_rows(c, &format!("SELECT {PROJECT_FIELDS} FROM projects WHERE id=?1"), project)?;
    let mut result = json!({"format":1,"source_repo_id":source,"project":p.first().ok_or_else(|| error("Proyecto inexistente."))?});
    for (table, _, fields) in TABLES {
        let order = if *table == "task_labels" { "task_id,label_id" } else { "id" };
        result[*table] = json!(read_rows(c, &format!("SELECT {fields} FROM {table} WHERE project_id=?1 ORDER BY {order}"), project)?);
    }
    result["assignees"] = json!(read_rows(c, "SELECT DISTINCT m.id,m.name,m.role FROM members m JOIN tasks t ON t.assignee_id=m.id WHERE t.project_id=?1 ORDER BY m.id", project)?);
    if result.to_string().len() > LIMIT { return Err(error("El proyecto supera 5 MB de datos compartidos.")); }
    Ok(result)
}
fn digest(data: &Value) -> String { format!("{:x}", Sha256::digest(data.to_string().as_bytes())) }
fn sql(value: &Value) -> AppResult<Sql> {
    match value {
        Value::Null => Ok(Sql::Null),
        Value::String(s) if !s.contains('\0') => Ok(Sql::Text(s.clone())),
        Value::Number(n) => n.as_i64().map(Sql::Integer).ok_or_else(|| error("Número inválido.")),
        _ => Err(error("Valor remoto inválido.")),
    }
}
fn field_values(row: &Value, fields: &str) -> AppResult<Vec<Sql>> {
    fields.split(',').map(|key| sql(row.get(key).ok_or_else(|| error("Campo remoto ausente."))?)).collect()
}
fn list<'a>(remote: &'a Value, table: &str) -> AppResult<&'a Vec<Value>> {
    remote[table].as_array().ok_or_else(|| error("Formato de datos compartidos inválido."))
}
// A snapshot is applied only after checking the local digest again inside a transaction.
fn apply(c: &Connection, project: &str, remote: &Value) -> AppResult<()> {
    let mut p = field_values(&remote["project"], PROJECT_FIELDS)?;
    p.push(Sql::Text(project.into()));
    let assignments = PROJECT_FIELDS.split(',').map(|k| format!("{k}=?")).collect::<Vec<_>>().join(",");
    c.execute(&format!("UPDATE projects SET {assignments} WHERE id=?"), params_from_iter(p))?;
    c.execute("DELETE FROM task_labels WHERE project_id=?1", [project])?;
    // Remove absent records in dependency order, preserving local-only metadata on unchanged rows.
    c.execute("UPDATE documents SET parent_id=NULL WHERE project_id=?1 AND parent_id IS NOT NULL", [project])?;
    for (table, _, _) in TABLES.iter().rev() {
        if *table == "task_labels" { continue; }
        let local = read_rows(c, &format!("SELECT id FROM {table} WHERE project_id=?1"), project)?;
        let ids: std::collections::HashSet<&str> = list(remote, table)?.iter().map(|row| row["id"].as_str().ok_or_else(|| error("ID remoto inválido."))).collect::<AppResult<_>>()?;
        for row in local {
            let id = row["id"].as_str().ok_or_else(|| error("ID local inválido."))?;
            if !ids.contains(id) {
                c.execute(&format!("DELETE FROM {table} WHERE project_id=?1 AND id=?2"), params![project,id])?;
            }
        }
    }
    // Reuse members in the same workspace, but never modify unrelated workspace members.
    let workspace: String = c.query_row("SELECT workspace_id FROM projects WHERE id=?1",[project],|r|r.get(0))?;
    for row in list(remote,"assignees")? {
        let id = row["id"].as_str().ok_or_else(||error("Responsable inválido."))?;
        domain::id(id)?;
        let values=field_values(row,"id,name,role")?;
        c.execute("INSERT INTO members(id,name,role,workspace_id) VALUES (?1,?2,?3,?4) ON CONFLICT(id) DO NOTHING",params![values[0],values[1],values[2],workspace])?;
        let valid: bool=c.query_row("SELECT EXISTS(SELECT 1 FROM members WHERE id=?1 AND workspace_id=?2 AND name=?3 AND role=?4)",params![values[0],workspace,values[1],values[2]],|r|r.get(0))?;
        if !valid {return Err(error("Responsable remoto incompatible con el miembro local."));}
    }
    for (table, _, fields) in TABLES {
        let rows = list(remote, table)?;
        for row in rows {
            let mut values = field_values(row, fields)?;
            if *table != "task_labels" {
                domain::id(row["id"].as_str().ok_or_else(|| error("ID remoto inválido."))?)?;
            }
            // Defer document parents until all documents exist.
            if *table == "documents" { values[1] = Sql::Null; }
            values.push(Sql::Text(project.into()));
            let marks = vec!["?"; values.len()].join(",");
            let updates = fields.split(',').filter(|k| *k != "id").map(|k| format!("{k}=excluded.{k}")).collect::<Vec<_>>().join(",");
            let conflict = if *table == "task_labels" { String::new() } else {
                format!(" ON CONFLICT(id) DO UPDATE SET {updates} WHERE {table}.project_id=excluded.project_id")
            };
            if c.execute(&format!("INSERT INTO {table}({fields},project_id) VALUES ({marks}){conflict}"), params_from_iter(values))? != 1 {
                return Err(error("El registro remoto pertenece a otro proyecto."));
            }
        }
    }
    for row in list(remote, "documents")? {
        if !row["parent_id"].is_null() {
            c.execute("UPDATE documents SET parent_id=?1 WHERE id=?2 AND project_id=?3", params![sql(&row["parent_id"])?,sql(&row["id"])?,project])?;
        }
    }
    // Never reuse numbers from existing local history.
    c.execute("UPDATE project_sequences SET next_number=max(next_number, (SELECT coalesce(max(number),0)+1 FROM tasks WHERE project_id=?1)) WHERE project_id=?1", [project])?;
    Ok(())
}

struct Remote { client: Client, token: String }
impl Remote {
    fn new(token: String) -> AppResult<Self> {
        let client = Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(25)).user_agent("Formyx/1.0").build().map_err(|_| error("No se pudo preparar la conexión."))?;
        Ok(Self { client, token })
    }
    fn request(&self, method: Method, path: &str, body: Option<Value>, raw: bool) -> AppResult<String> {
        let mut req = self.client.request(method, format!("https://api.github.com{path}")).bearer_auth(&self.token)
            .header("Accept", if raw { "application/vnd.github.raw+json" } else { "application/vnd.github+json" });
        if let Some(value) = body { req = req.json(&value); }
        let response = req.send().map_err(|_| error("Sin conexión con GitHub; se conservaron los datos locales."))?;
        if !response.status().is_success() {
            return Err(AppError::new("team_sync", format!("GitHub HTTP {}. Comprueba permisos, acceso y protección de rama.", response.status().as_u16())));
        }
        let mut bytes = Vec::new();
        response.take((LIMIT + 1) as u64).read_to_end(&mut bytes)?;
        if bytes.len() > LIMIT { return Err(error("Respuesta de GitHub demasiado grande.")); }
        String::from_utf8(bytes).map_err(|_| error("Respuesta UTF-8 inválida."))
    }
    fn json(&self, method: Method, path: &str, body: Option<Value>) -> AppResult<Value> {
        serde_json::from_str(&self.request(method,path,body,false)?).map_err(|_| error("Respuesta de GitHub inválida."))
    }
    fn private_repo(&self, id: i64) -> AppResult<Value> {
        let meta = self.json(Method::GET, &format!("/repositories/{id}"), None)?;
        if meta["id"].as_i64() != Some(id) || meta["private"] != true || meta["visibility"] != "private" {
            return Err(error("Sincronización bloqueada: el destino debe ser privado."));
        }
        Ok(meta)
    }
}
fn sha(value: &Value) -> AppResult<&str> {
    value.as_str().filter(|s| s.len()==40 && s.bytes().all(|b| b.is_ascii_hexdigit())).ok_or_else(|| error("SHA remoto inválido."))
}
fn markdown(title: &str, value: &Value) -> String {
    format!("# Formyx — {title}\n\n````json\n{}\n````\n", serde_json::to_string_pretty(value).unwrap_or_default())
}
fn parse_markdown(content: &str) -> AppResult<Value> {
    let (_, body) = content.split_once("\n````json\n").ok_or_else(|| error("Markdown de Formyx inválido."))?;
    let body = body.strip_suffix("\n````\n").ok_or_else(|| error("Markdown de Formyx incompleto."))?;
    serde_json::from_str(body).map_err(|_| error("JSON de Formyx inválido."))
}
fn files(data: &Value) -> Vec<(&'static str, String)> {
    let mut result = vec![("project.md", markdown("Proyecto", &json!({"format":1,"source_repo_id":data["source_repo_id"],"project":data["project"]})))];
    for (table,file,_) in TABLES { result.push((*file, markdown(table,&data[*table]))); }
    result.push(("assignees.md", markdown("Responsables", &data["assignees"])));
    let tasks=data["tasks"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let columns=data["project_columns"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let category=|task:&Value| columns.iter().find(|c| c["id"]==task["column_id"]).and_then(|c| c["category"].as_str()).unwrap_or_else(|| match task["status"].as_str(){Some("completed")=>"completed",Some("cancelled")=>"cancelled",Some("in_progress"|"review"|"testing")=>"active",_=>"pending"});
    let total=tasks.iter().filter(|t|t["archived_at"].is_null() && category(t)!="cancelled").count();
    let done=tasks.iter().filter(|t|t["archived_at"].is_null() && category(t)=="completed").count();
    let percent=if total==0{0}else{done*100/total};
    result.push(("progress.md",format!("# Avance del proyecto\n\n- Tareas completadas: {done}/{total}\n- Progreso: {percent}%\n\nGenerado por Formyx a partir del tablero.\n")));
    result
}
fn entries(tree: &Value) -> AppResult<&Vec<Value>> {
    if tree["truncated"] == true { return Err(error("Árbol remoto incompleto.")); }
    tree["tree"].as_array().ok_or_else(|| error("Árbol remoto inválido."))
}
fn remote_snapshot(remote: &Remote, base: &str, tree: &Value) -> AppResult<Option<Value>> {
    let Some(folder) = entries(tree)?.iter().find(|entry| entry["path"]=="formyx") else { return Ok(None); };
    if folder["type"]!="tree" { return Err(error("formyx/ no es una carpeta.")); }
    let folder_tree = remote.json(Method::GET,&format!("{base}/git/trees/{}",sha(&folder["sha"])?),None)?;
    let entries = entries(&folder_tree)?;
    let read = |filename: &str| -> AppResult<Value> {
        let entry = entries.iter().find(|e| e["path"]==filename && e["type"]=="blob" && e["mode"]=="100644").ok_or_else(|| error("Falta un documento de sincronización."))?;
        parse_markdown(&remote.request(Method::GET,&format!("{base}/git/blobs/{}",sha(&entry["sha"])?),None,true)?)
    };
    let mut data = read("project.md")?;
    if data["format"] != 1 || !data.is_object() { return Err(error("Versión de sincronización incompatible.")); }
    for (table,file,_) in TABLES { data[*table] = read(file)?; }
    data["assignees"] = read("assignees.md")?;
    if data.to_string().len()>LIMIT { return Err(error("Datos compartidos demasiado grandes.")); }
    Ok(Some(data))
}
fn choose(local: &str, remote: Option<&str>, base: Option<&str>, resolution: &str) -> &'static str {
    match remote {
        None if base.is_none() => "push",
        None => "conflict",
        Some(r) if r == local => "equal",
        Some(_) if resolution == "local" => "push",
        Some(_) if resolution == "remote" => "pull",
        Some(r) if Some(local) == base => if Some(r) == base { "equal" } else { "pull" },
        Some(r) if Some(r) == base => "push",
        _ => "conflict",
    }
}
#[derive(Clone)]
struct Config { id: i64, base: Option<String>, enabled: bool, last_commit: Option<String>, conflict_local: Option<String>, conflict_remote: Option<String> }
fn config(c: &Connection, project: &str) -> AppResult<Config> {
    Ok(c.query_row("SELECT repository_id,base,enabled,last_commit,conflict_local,conflict_remote FROM team_sync WHERE project_id=?1",[project],|r| Ok(Config{id:r.get(0)?,base:r.get(1)?,enabled:r.get(2)?,last_commit:r.get(3)?,conflict_local:r.get(4)?,conflict_remote:r.get(5)?}))?)
}
fn run(db: &Database, remote: &Remote, project: &str, resolution: &str) -> AppResult<Value> {
    let (cfg, local) = db.with_connection(|c| Ok((config(c,project)?,snapshot(c,project)?)))?;
    if !cfg.enabled { return Err(error("Sincronización pausada.")); }
    let meta = remote.private_repo(cfg.id)?;
    let full = meta["full_name"].as_str().ok_or_else(|| error("Repositorio inválido."))?;
    let (owner,name) = crate::github::parse_repo(full)?;
    let path = format!("/repos/{owner}/{name}");
    let branch = meta["default_branch"].as_str().ok_or_else(|| error("Rama no disponible."))?;
    // URL encoding of branch (including slashes).
    let branch_url: String = branch.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    let reference = format!("{path}/git/ref/heads/{branch_url}");
    let head_response = remote.json(Method::GET,&reference,None)?;
    let head = sha(&head_response["object"]["sha"])?;
    let local_hash = digest(&local);
    // No changes since the last successful sync: avoid downloading all Markdown blobs.
    if resolution == "auto" && cfg.last_commit.as_deref() == Some(head) && cfg.base.as_deref() == Some(local_hash.as_str()) {
        db.with_connection(|c| {c.execute("UPDATE team_sync SET last_status='ok',last_error=NULL,last_synced_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'),full_name=?1 WHERE project_id=?2",params![full,project])?;Ok(())})?;
        return Ok(json!({"action":"equal","commit":head}));
    }
    let commit = remote.json(Method::GET,&format!("{path}/git/commits/{head}"),None)?;
    let tree_sha = sha(&commit["tree"]["sha"])?;
    let tree = remote.json(Method::GET,&format!("{path}/git/trees/{tree_sha}"),None)?;
    let shared = remote_snapshot(remote,&path,&tree)?;
    if let Some(data) = &shared {
        if data["source_repo_id"] != local["source_repo_id"] { return Err(error("Este destino pertenece a otro repositorio de código.")); }
    }
    let shared_hash = shared.as_ref().map(digest);
    let action = choose(&local_hash, shared_hash.as_deref(), cfg.base.as_deref(), resolution);
    let stale_choice = resolution != "auto" && (cfg.conflict_local.as_deref() != Some(local_hash.as_str()) || cfg.conflict_remote != shared_hash);
    if action == "conflict" || stale_choice {
        db.with_connection(|c| {c.execute("UPDATE team_sync SET conflict_local=?1,conflict_remote=?2 WHERE project_id=?3",params![local_hash,shared_hash,project])?;Ok(())})?;
        return Err(AppError::new("team_conflict","Cambios divergentes o primera conexión a un proyecto existente. Revisa qué versión conservar; no se sobrescribió nada."));
    }
    let mut last_commit = head.to_string();
    let mut base_hash = local_hash.clone();
    if action == "push" {
        if resolution == "local" && db.with_connection(|c| Ok(digest(&snapshot(c,project)?)))? != local_hash {
            return Err(error("El proyecto cambió desde la confirmación; vuelve a sincronizar."));
        }
        if remote.private_repo(cfg.id)?["full_name"] != full { return Err(error("El destino cambió; vuelve a intentar.")); }
        let tree_entries: Vec<Value> = files(&local).into_iter().map(|(file,content)| json!({"path":format!("formyx/{file}"),"mode":"100644","type":"blob","content":content})).collect();
        let tree = remote.json(Method::POST,&format!("{path}/git/trees"),Some(json!({"base_tree":tree_sha,"tree":tree_entries})))?;
        let commit = remote.json(Method::POST,&format!("{path}/git/commits"),Some(json!({"message":"formyx: sincronizar proyecto","tree":sha(&tree["sha"])?,"parents":[head]})))?;
        last_commit = sha(&commit["sha"])?.to_string();
        if remote.private_repo(cfg.id)?["full_name"] != full { return Err(error("El destino cambió; no se actualizó la rama.")); }
        remote.json(Method::PATCH,&format!("{path}/git/refs/heads/{branch_url}"),Some(json!({"sha":last_commit,"force":false})))?;
    }
    db.with_connection(|c| {
        if action == "pull" {
            let backup = crate::product::backup_dir(db)?.join(format!("devflow-{}.sqlite3",domain::new_id()));
            c.execute("VACUUM INTO ?1",[backup.to_string_lossy().as_ref()])?;
        }
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if action == "pull" {
            if digest(&snapshot(&tx,project)?) != local_hash { return Err(error("El proyecto cambió durante la descarga. Intenta nuevamente.")); }
            let data = shared.as_ref().ok_or_else(|| error("Datos compartidos ausentes."))?;
            apply(&tx,project,data)?;
            if snapshot(&tx,project)? != *data { return Err(error("La copia remota no pudo reproducirse exactamente; se conservaron los datos locales.")); }
            base_hash = digest(data);
            tx.execute("INSERT INTO activity_logs(id,workspace_id,entity_type,entity_id,action) SELECT ?1,workspace_id,'projects',id,'updated' FROM projects WHERE id=?2",params![domain::new_id(),project])?;
        }
        tx.execute("UPDATE team_sync SET base=?1,last_commit=?2,conflict_local=NULL,conflict_remote=NULL,last_status='ok',last_error=NULL,last_synced_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'),full_name=?3 WHERE project_id=?4",params![base_hash,last_commit,full,project])?;
        tx.commit()?;
        Ok(json!({"action":action,"commit":last_commit}))
    })
}

fn guarded<T>(f: impl FnOnce()->AppResult<T>) -> AppResult<T> {
    let _guard=LOCK.try_lock().map_err(|_| error("Ya hay una sincronización de equipo en curso."))?;
    f()
}
async fn blocking<T: Send+'static>(f: impl FnOnce()->AppResult<T>+Send+'static)->AppResult<T>{
    tauri::async_runtime::spawn_blocking(f).await.map_err(|_| error("Operación interrumpida."))?
}
#[tauri::command]
pub async fn team_configure(db: tauri::State<'_,Database>, session: tauri::State<'_,Session>, project:String, repository:String)->AppResult<()>{
    domain::id(&project)?;
    let (owner,name)=crate::github::parse_repo(&repository)?;
    let token=session.token()?.ok_or_else(||error("Conecta GitHub primero."))?;
    let path=db.path().to_owned();
    blocking(move || guarded(|| {
        let db=Database::deferred(&path);
        let r=Remote::new(token)?;
        let meta=r.json(Method::GET,&format!("/repos/{owner}/{name}"),None)?;
        let id=meta["id"].as_i64().ok_or_else(||error("ID remoto inválido."))?;
        let verified=r.private_repo(id)?;
        let full=verified["full_name"].as_str().ok_or_else(||error("Repositorio inválido."))?;
        db.with_connection(|c|{
            snapshot(c,&project)?;
            if let Ok(existing)=config(c,&project) { if existing.id!=id { return Err(error("El proyecto ya tiene otro destino. No se cambiará automáticamente.")); } }
            c.execute("INSERT INTO team_sync(project_id,repository_id,full_name) VALUES (?1,?2,?3) ON CONFLICT(project_id) DO UPDATE SET enabled=1,full_name=excluded.full_name",params![project,id,full])?;
            Ok(())
        })
    })).await
}
#[tauri::command]
pub fn team_status(db:tauri::State<'_,Database>,project:String)->AppResult<Value>{
    db.with_connection(|c|{
        let cfg=c.query_row("SELECT full_name,enabled,last_status,last_error,last_commit,last_synced_at FROM team_sync WHERE project_id=?1",[&project],|r|Ok(json!({"repository":r.get::<_,String>(0)?,"enabled":r.get::<_,bool>(1)?,"status":r.get::<_,String>(2)?,"error":r.get::<_,Option<String>>(3)?,"commit":r.get::<_,Option<String>>(4)?,"synced_at":r.get::<_,Option<String>>(5)?}))).optional()?;
        let members=read_rows(c,"SELECT id,login FROM team_members WHERE project_id=?1 ORDER BY login",&project)?;
        Ok(json!({"config":cfg,"members":members}))
    })
}
#[tauri::command]
pub fn team_toggle(db:tauri::State<'_,Database>,project:String,enabled:bool)->AppResult<()>{
    guarded(||db.with_connection(|c|{c.execute("UPDATE team_sync SET enabled=?1 WHERE project_id=?2",params![enabled,project])?;Ok(())}))
}
#[tauri::command]
pub fn team_member(db:tauri::State<'_,Database>,project:String,login:String,remove:bool)->AppResult<()>{
    let login=login.trim().to_ascii_lowercase();
    if login.is_empty() || login.len()>39 || !login.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-') {return Err(error("Usuario GitHub inválido."));}
    db.with_connection(|c|{
        if remove {c.execute("DELETE FROM team_members WHERE project_id=?1 AND login=?2",params![project,login])?;}
        else {c.execute("INSERT INTO team_members(id,project_id,login) VALUES (?1,?2,?3) ON CONFLICT(project_id,login) DO NOTHING",params![domain::new_id(),project,login])?;}
        Ok(())
    })
}
fn sync_one(db:&Database,r:&Remote,project:&str,resolution:&str)->AppResult<Value>{
    let result=run(db,r,project,resolution);
    if let Err(ref e)=result {
        db.with_connection(|c|{c.execute("UPDATE team_sync SET last_status=?1,last_error=?2 WHERE project_id=?3",params![if e.code=="team_conflict"{"conflict"}else{"error"},e.message,project])?;Ok(())})?;
    }
    result
}
#[tauri::command]
pub async fn team_sync_now(db:tauri::State<'_,Database>,session:tauri::State<'_,Session>,project:String,resolution:String)->AppResult<Value>{
    if !["auto","local","remote"].contains(&resolution.as_str()){return Err(error("Resolución inválida."));}
    let token=session.token()?.ok_or_else(||error("Conecta GitHub primero."))?;
    let path=db.path().to_owned();
    blocking(move||guarded(||sync_one(&Database::deferred(&path),&Remote::new(token)?,&project,&resolution))).await
}
#[tauri::command]
pub async fn team_sync_all(db:tauri::State<'_,Database>,session:tauri::State<'_,Session>)->AppResult<usize>{
    let path=db.path().to_owned();
    let token=session.token()?.ok_or_else(||error("Conecta GitHub primero."))?;
    blocking(move||guarded(||{
        let db=Database::deferred(&path);
        let ids=db.with_connection(|c|{
            let mut q=c.prepare("SELECT project_id FROM team_sync WHERE enabled=1 AND last_status!='conflict' ORDER BY project_id")?;
            let ids=q.query_map([],|r|r.get::<_,String>(0))?.collect::<Result<Vec<_>,_>>()?;
            Ok(ids)
        })?;
        let r=Remote::new(token)?;
        let mut changed=0;
        for id in ids { if let Ok(v)=sync_one(&db,&r,&id,"auto"){if v["action"]=="pull"{changed+=1;}} }
        Ok(changed)
    })).await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn conflict_policy(){
        assert_eq!(choose("a",None,None,"auto"),"push");
        assert_eq!(choose("a",Some("b"),None,"auto"),"conflict");
        assert_eq!(choose("a",Some("b"),Some("a"),"auto"),"pull");
        assert_eq!(choose("a",Some("b"),Some("b"),"auto"),"push");
        assert_eq!(choose("a",Some("b"),Some("c"),"auto"),"conflict");
        assert_eq!(choose("a",None,Some("a"),"local"),"conflict");
    }
    #[test] fn project_snapshot_roundtrip() {
        let root=std::env::temp_dir().join(format!("formyx-team-{}",domain::new_id()));
        let first=Database::open(&root.join("first.sqlite3")).unwrap();
        let second=Database::open(&root.join("second.sqlite3")).unwrap();
        for (db,project) in [(&first,"p"),(&second,"q")] {
            db.with_connection(|c|{
                c.execute("INSERT INTO workspaces(id,name) VALUES ('w','Workspace')",[])?;
                c.execute("INSERT INTO projects(id,workspace_id,name,prefix) VALUES (?1,'w','Project','PRO')",[project])?;
                c.execute("INSERT INTO project_sequences(project_id) VALUES (?1)",[project])?;
                c.execute("INSERT INTO github_repositories(id,project_id,owner,name,full_name,url,github_id) VALUES ('repo',?1,'owner','code','owner/code','https://github.com/owner/code',123)",[project])?;
                Ok(())
            }).unwrap();
        }
        let id=domain::new_id();
        let column=domain::new_id();
        first.with_connection(|c|{
            c.execute("INSERT INTO project_columns(id,project_id,name) VALUES (?1,'p','Pending')",[&column])?;
            c.execute("INSERT INTO tasks(id,project_id,number,title,column_id) VALUES (?1,'p',7,'Build',?2)",params![id,column])?;
            Ok(())
        }).unwrap();
        let source=first.with_connection(|c|snapshot(c,"p")).unwrap();
        second.with_connection(|c|{
            let tx=c.transaction()?;
            apply(&tx,"q",&source)?;
            assert_eq!(snapshot(&tx,"q")?,source);
            let n:i64=tx.query_row("SELECT next_number FROM project_sequences WHERE project_id='q'",[],|r|r.get(0))?;
            assert_eq!(n,8);
            tx.commit()?;
            Ok(())
        }).unwrap();
        drop(first);drop(second);
        let _=std::fs::remove_dir_all(root);
    }
    #[test] fn markdown_roundtrip(){
        let v=json!({"body":"\n````\n<script>not executed</script>"});
        assert_eq!(parse_markdown(&markdown("Example",&v)).unwrap(),v);
    }
}

#[tauri::command]
pub fn team_open(db:tauri::State<'_,Database>,project:String,kind:String)->AppResult<()>{
    let (full,commit):(String,Option<String>)=db.with_connection(|c|Ok(c.query_row("SELECT full_name,last_commit FROM team_sync WHERE project_id=?1",[project],|r|Ok((r.get(0)?,r.get(1)?)))?))?;
    let (owner,name)=crate::github::parse_repo(&full)?;
    let url=match kind.as_str(){
        "access"=>format!("https://github.com/{owner}/{name}/settings/access"),
        "history"=>format!("https://github.com/{owner}/{name}/commits/{}/formyx",sha(&json!(commit))?),
        _=>return Err(error("Acción inválida.")),
    };
    open::that(url).map_err(|_|error("No se pudo abrir GitHub."))?;
    Ok(())
}
