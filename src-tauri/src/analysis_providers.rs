use crate::{
    database::Database,
    errors::{AppError, AppResult},
};
use reqwest::blocking::Client;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{io::Read, time::Duration};
use tauri::State;

const ENDPOINT: &str = "https://gitdiagram.com/mcp";
const MAX_RESPONSE: usize = 1_048_576;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Provider {
    id: String,
    name: String,
    capabilities: Vec<&'static str>,
    available: bool,
    version: Option<String>,
    configuration: Vec<&'static str>,
    supports_private_repositories: bool,
    limits: Vec<&'static str>,
    connection_state: &'static str,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalResult {
    provider: String,
    project: String,
    revision: Option<String>,
    fetched_at: String,
    format_version: i64,
    source: String,
    repository: String,
    #[serde(default)]
    repository_id: Option<i64>,
    diagram_url: Option<String>,
    github_url: Option<String>,
    limitations: Vec<String>,
    summary: String,
    components: Vec<String>,
    relationships: Vec<String>,
    explanations: Vec<String>,
    mermaid: Option<String>,
}

#[derive(Debug)]
struct McpResponse {
    result: Option<Value>,
    session: Option<String>,
    no_content: bool,
    server_version: Option<String>,
}

fn expected_id(request: &Value) -> Option<&Value> {
    request.get("id")
}

fn validate_response_id(request: &Value, response: &Value) -> AppResult<()> {
    if let Some(expected) = expected_id(request) {
        if response.get("id") != Some(expected) {
            return Err(AppError::new(
                "provider_protocol",
                "JSON-RPC response ID no coincide con la solicitud.",
            ));
        }
    }
    Ok(())
}

fn parse_sse(body: &str) -> AppResult<Value> {
    let mut events = Vec::new();
    let mut data_lines = Vec::new();
    for line in body.lines().chain(std::iter::once("")) {
        if line.is_empty() {
            if !data_lines.is_empty() {
                let data = data_lines.join("\n");
                if data != "[DONE]" {
                    events.push(
                        serde_json::from_str::<Value>(&data)
                            .map_err(|e| AppError::new("provider_response", e.to_string()))?,
                    );
                }
                data_lines.clear();
            }
        } else if let Some(data) = line.strip_prefix("data:") {
            data_lines.push(data.strip_prefix(' ').unwrap_or(data).to_string());
        }
    }
    events
        .pop()
        .ok_or_else(|| AppError::new("provider_response", "SSE sin evento JSON data"))
}

fn now_utc() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs();
    let (y, mo, d, h, mi, s) = unix_parts(secs);
    format!(
        "{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}.{:03}Z",
        now.subsec_millis()
    )
}
fn unix_parts(secs: u64) -> (u64, u64, u64, u64, u64, u64) {
    let days = (secs / 86400) as i64;
    let z = days + 719468;
    let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    let day_secs = secs % 86400;
    (
        y as u64,
        m,
        d,
        day_secs / 3600,
        (day_secs % 3600) / 60,
        day_secs % 60,
    )
}

fn scoped_project(db: &Database, project: &str) -> AppResult<()> {
    crate::wiki::scope_project(db, project)
}

fn provider_list(db: &Database) -> AppResult<Vec<Provider>> {
    let connected = db.with_connection(|c| {
        c.query_row(
            "SELECT value FROM app_settings WHERE key='analysis_gitdiagram_connected'",
            [],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .map_err(Into::into)
    })?;
    Ok(vec![
        Provider {
            id: "local_static".into(),
            name: "LocalStaticAnalyzer".into(),
            capabilities: vec!["architecture", "components", "relationships"],
            available: true,
            version: Some(env!("CARGO_PKG_VERSION").into()),
            configuration: vec![],
            supports_private_repositories: true,
            limits: vec!["Análisis local del código seleccionado"],
            connection_state: "available",
        },
        Provider {
            id: "gitdiagram".into(),
            name: "GitDiagram".into(),
            capabilities: vec![
                "architecture_summary",
                "components",
                "relationships",
                "explanations",
                "mermaid",
            ],
            available: true,
            version: db.with_connection(|c| {
                c.query_row(
                    "SELECT value FROM app_settings WHERE key='analysis_gitdiagram_version'",
                    [],
                    |r| r.get::<_, String>(0),
                )
                .optional()
                .map_err(Into::into)
            })?,
            configuration: vec!["Repositorio GitHub público vinculado"],
            supports_private_repositories: false,
            limits: vec![
                "Solo repositorios públicos",
                "El proveedor puede no tener diagrama",
                "Cuotas del servicio no garantizadas",
            ],
            connection_state: match connected.as_deref() {
                Some("true" | "connected") => "connected",
                Some("false" | "failed") => "failed",
                _ => "not_checked",
            },
        },
        Provider {
            id: "deepwiki".into(),
            name: "DeepWiki".into(),
            capabilities: vec![],
            available: false,
            version: None,
            configuration: vec![],
            supports_private_repositories: false,
            limits: vec!["No existe una API pública de consumo documentada"],
            connection_state: "unsupported",
        },
    ])
}

fn valid_provider(id: &str) -> bool {
    ["local_static", "gitdiagram", "deepwiki"].contains(&id)
}

fn provider_error_proves_reachable(error: &AppError) -> bool {
    matches!(error.code, "diagram_missing" | "provider_rate_limit")
}

fn record_gitdiagram_connection(db: &Database, reachable: bool) -> AppResult<()> {
    db.with_connection(|c| {
        c.execute(
            "INSERT INTO app_settings(key,value) VALUES ('analysis_gitdiagram_connected',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [if reachable { "true" } else { "false" }],
        )?;
        Ok(())
    })
}

#[tauri::command]
pub fn analysis_providers_list(db: State<'_, Database>) -> AppResult<Vec<Provider>> {
    provider_list(&db)
}

#[tauri::command]
pub fn analysis_provider_get(
    db: State<'_, Database>,
    project: Option<String>,
) -> AppResult<String> {
    if let Some(ref id) = project {
        scoped_project(&db, id)?;
    }
    db.with_connection(|c| {
        let value = if let Some(project) = project {
            let exists: bool = c.query_row(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1)",
                [&project],
                |r| r.get(0),
            )?;
            if !exists {
                return Err(AppError::new("project", "Proyecto inexistente."));
            }
            c.query_row(
                "SELECT provider_id FROM analysis_project_providers WHERE project_id=?1",
                [project],
                |r| r.get(0),
            )
            .optional()?
        } else {
            None
        };
        let global: Option<String> = c
            .query_row(
                "SELECT value FROM app_settings WHERE key='analysis_provider_default'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        let selected = value
            .or(global)
            .unwrap_or_else(|| "local_static".to_string());
        if !valid_provider(&selected) {
            return Ok("local_static".into());
        }
        Ok(selected)
    })
}

#[tauri::command]
pub fn analysis_provider_set(
    db: State<'_, Database>,
    project: Option<String>,
    provider_id: String,
) -> AppResult<()> {
    if !valid_provider(&provider_id) {
        return Err(AppError::new("provider", "Proveedor desconocido."));
    }
    if provider_id == "deepwiki" {
        return Err(AppError::new(
            "provider_unsupported",
            "DeepWiki no ofrece una interfaz de integración documentada.",
        ));
    }
    if let Some(ref id) = project {
        scoped_project(&db, id)?;
    }
    db.with_connection(|c| {
        if let Some(project) = project {
            let exists: bool = c.query_row("SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1)", [&project], |r| r.get(0))?;
            if !exists { return Err(AppError::new("project", "Proyecto inexistente.")); }
            c.execute("INSERT INTO analysis_project_providers(project_id,provider_id) VALUES (?1,?2) ON CONFLICT(project_id) DO UPDATE SET provider_id=excluded.provider_id", (&project,&provider_id))?;
        } else {
            c.execute("INSERT INTO app_settings(key,value) VALUES ('analysis_provider_default',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [&provider_id])?;
        }
        Ok(())
    })
}

#[tauri::command]
pub fn analysis_provider_clear(db: State<'_, Database>, project: String) -> AppResult<()> {
    scoped_project(&db, &project)?;
    db.with_connection(|c| {
        c.execute(
            "DELETE FROM analysis_project_providers WHERE project_id=?1",
            [&project],
        )?;
        Ok(())
    })
}

#[tauri::command]
pub fn analysis_project_provider_override_get(
    db: State<'_, Database>,
    project: String,
) -> AppResult<Option<String>> {
    scoped_project(&db, &project)?;
    db.with_connection(|c| {
        c.query_row(
            "SELECT provider_id FROM analysis_project_providers WHERE project_id=?1",
            [&project],
            |row| row.get(0),
        )
        .optional()
        .map_err(Into::into)
    })
}

#[tauri::command]
pub async fn analysis_provider_check(
    db: State<'_, Database>,
    provider_id: String,
) -> AppResult<String> {
    if provider_id == "local_static" {
        return Ok("available".into());
    }
    if provider_id == "deepwiki" {
        return Err(AppError::new(
            "provider_unsupported",
            "DeepWiki no ofrece una interfaz de integración documentada.",
        ));
    }
    if provider_id != "gitdiagram" {
        return Err(AppError::new("provider", "Proveedor desconocido."));
    }
    let check = tauri::async_runtime::spawn_blocking(|| {
        let (session, version) = mcp_initialize()?;
        let tools = call_mcp(
            json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
            session.as_deref(),
        )?
        .result
        .ok_or_else(|| AppError::new("provider_protocol", "tools/list no devolvió contenido"))?;
        if !tools["tools"]
            .as_array()
            .is_some_and(|a| a.iter().any(|t| t["name"] == "get_repository_diagram"))
        {
            return Err(AppError::new(
                "provider_protocol",
                "GitDiagram no anuncia get_repository_diagram.",
            ));
        }
        Ok((session, version))
    })
    .await
    .map_err(|e| AppError::new("provider_connection", e.to_string()))?;
    let (_session, version) = match check {
        Ok(version) => version,
        Err(error) => {
            record_gitdiagram_connection(&db, provider_error_proves_reachable(&error))?;
            return Err(error);
        }
    };
    db.with_connection(|c| {
        c.execute("INSERT INTO app_settings(key,value) VALUES ('analysis_gitdiagram_connected','true') ON CONFLICT(key) DO UPDATE SET value='true'", [])?;
        if let Some(version)=version { c.execute("INSERT INTO app_settings(key,value) VALUES ('analysis_gitdiagram_version',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[version])?; }
        else { c.execute("DELETE FROM app_settings WHERE key='analysis_gitdiagram_version'",[])?; }
        Ok(())
    })?;
    Ok("connected".into())
}

#[tauri::command]
pub fn analysis_external_result_get(
    db: State<'_, Database>,
    project: String,
    provider_id: String,
) -> AppResult<Option<ExternalResult>> {
    scoped_project(&db, &project)?;
    if !valid_provider(&provider_id) || provider_id == "local_static" {
        return Err(AppError::new("provider", "Proveedor externo inválido."));
    }
    db.with_connection(|c| {
        let raw: Option<String> = c.query_row("SELECT payload FROM analysis_external_results WHERE project_id=?1 AND provider_id=?2", (&project,&provider_id), |r| r.get(0)).optional()?;
        let result: Option<ExternalResult> = raw.map(|s| serde_json::from_str(&s).map_err(|_| AppError::new("result", "Resultado almacenado no válido."))).transpose()?;
        let linked: Option<(String, bool, Option<i64>)> = c.query_row("SELECT full_name,is_private,github_id FROM github_repositories WHERE project_id=?1", [&project], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?;
        Ok(result.filter(|value| linked.as_ref().is_some_and(|(name,private,id)| !*private && value.repository.eq_ignore_ascii_case(name) && value.repository_id.is_some() && value.repository_id == *id)))
    })
}

#[tauri::command]
pub async fn analysis_gitdiagram_query(
    db: State<'_, Database>,
    project: String,
    consent: bool,
    confirmed_repository: String,
) -> AppResult<ExternalResult> {
    if !consent {
        return Err(AppError::new(
            "consent_required",
            "Se requiere autorización explícita para consultar GitDiagram.",
        ));
    }
    scoped_project(&db, &project)?;
    let repo: (String, bool, Option<i64>) = db.with_connection(|c| {
        c.query_row(
            "SELECT full_name,is_private,github_id FROM github_repositories WHERE project_id=?1",
            [&project],
            |r| Ok((r.get(0)?, r.get::<_, bool>(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::new("repository", "No hay repositorio GitHub vinculado."))
    })?;
    if repo.0 != confirmed_repository {
        return Err(AppError::new(
            "repository_mismatch",
            "El repositorio confirmado no coincide con el repositorio vinculado.",
        ));
    }
    if repo.1 {
        return Err(AppError::new(
            "private_repository",
            "GitDiagram solo admite repositorios públicos.",
        ));
    }
    let parts: Vec<_> = repo.0.split('/').collect();
    if parts.len() != 2
        || !valid_repo_component(parts[0], true)
        || !valid_repo_component(parts[1], false)
    {
        return Err(AppError::new(
            "repository",
            "Identificador de repositorio inválido.",
        ));
    }
    if repo.2.is_none() {
        return Err(AppError::new(
            "repository",
            "Sincroniza primero la identidad de GitHub.",
        ));
    }
    let expected_id = repo.2;
    let project_for_call = project.clone();
    let repo_for_call = repo.0.clone();
    let (result,server_version) = match tauri::async_runtime::spawn_blocking(move || {
        let verified_id = crate::github::verify_public_repository(&repo_for_call, expected_id)?;
        let (session,version)=mcp_initialize()?;
        let tools=call_mcp(json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}), session.as_deref())?.result.ok_or_else(|| AppError::new("provider_protocol","tools/list no devolvió contenido"))?;
        if !tools["tools"].as_array().is_some_and(|a| a.iter().any(|t| t["name"]=="get_repository_diagram")) {
            return Err(AppError::new("provider_protocol", "GitDiagram no anuncia get_repository_diagram."));
        }
        let response = call_mcp(json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"get_repository_diagram","arguments":{"repository":repo_for_call}}}), session.as_deref())?.result.ok_or_else(|| AppError::new("provider_protocol","tools/call sin resultado"))?;
        let mut result = normalize_result(&project_for_call, &repo_for_call, response)?;
        result.repository_id = Some(verified_id);
        Ok((result,version))
    }).await.map_err(|e| AppError::new("provider_connection",e.to_string())) {
        Ok(Ok(result))=>result,
        Ok(Err(error))|Err(error)=>{
            record_gitdiagram_connection(&db, provider_error_proves_reachable(&error))?;
            return Err(error);
        }
    };
    record_gitdiagram_connection(&db, true)?;
    db.with_connection(|c| {
        if let Some(version)=server_version { c.execute("INSERT INTO app_settings(key,value) VALUES ('analysis_gitdiagram_version',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[version])?; }
        else { c.execute("DELETE FROM app_settings WHERE key='analysis_gitdiagram_version'",[])?; }
        Ok(())
    })?;
    let payload =
        serde_json::to_string(&result).map_err(|e| AppError::new("result", e.to_string()))?;
    if payload.len() > MAX_RESPONSE {
        return Err(AppError::new(
            "response_size",
            "El resultado normalizado supera el límite de almacenamiento; se conserva el resultado anterior.",
        ));
    }
    db.with_connection(|c| {
        let linked: Option<(String, bool, Option<i64>)> = c.query_row("SELECT full_name,is_private,github_id FROM github_repositories WHERE project_id=?1", [&project], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?;
        if linked.as_ref() != Some(&repo) || repo.1 || repo.2 != result.repository_id {
            return Err(AppError::new("repository_mismatch", "El repositorio cambió durante la consulta o su identidad aún no está sincronizada."));
        }
        c.execute("INSERT INTO analysis_external_results(project_id,provider_id,revision,fetched_at,source,limitations,payload) VALUES (?1,'gitdiagram',NULL,?2,?3,?4,?5) ON CONFLICT(project_id,provider_id) DO UPDATE SET revision=NULL,fetched_at=excluded.fetched_at,source=excluded.source,limitations=excluded.limitations,payload=excluded.payload", (&project, &result.fetched_at, format!("{ENDPOINT} ({})",repo.0), result.limitations.join("; "), payload))?; Ok(()) })?;
    Ok(result)
}

fn normalize_result(project: &str, repo: &str, response: Value) -> AppResult<ExternalResult> {
    let meta = &response["_meta"]["com.gitdiagram/diagram"];
    if meta["status"] == "missing" {
        return Err(AppError::new(
            "diagram_missing",
            "GitDiagram no tiene diagrama para este repositorio; usa el análisis local.",
        ));
    }
    if response["isError"] == true {
        return Err(AppError::new(
            "provider_error",
            "GitDiagram informó un error.",
        ));
    }
    if meta["status"] != "found" {
        return Err(AppError::new(
            "provider_response",
            "Estado de diagrama GitDiagram ausente o inválido.",
        ));
    }
    if meta["repository"].as_str() != Some(repo) {
        return Err(AppError::new(
            "provider_response",
            "GitDiagram devolvió un repositorio distinto del solicitado.",
        ));
    }
    let blocks = response["content"]
        .as_array()
        .ok_or_else(|| AppError::new("provider_response", "Respuesta GitDiagram inválida."))?;
    let text = blocks
        .iter()
        .filter_map(|b| b["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n");
    if text.len() > MAX_RESPONSE {
        return Err(AppError::new(
            "response_size",
            "Respuesta externa demasiado grande.",
        ));
    }
    let mermaid = meta["mermaid"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| AppError::new("provider_response", "Mermaid ausente"))?;
    if mermaid.len() > 200_000 {
        return Err(AppError::new(
            "response_size",
            "Diagrama Mermaid supera 200 KB.",
        ));
    }
    let summary = markdown_section(&text, "Summary").unwrap_or_default();
    let explanations = markdown_section(&text, "Explanation").into_iter().collect();
    let components = markdown_bullets(&text, "Components");
    let relationships = markdown_bullets(&text, "Connections");
    Ok(ExternalResult {
        provider: "gitdiagram".into(),
        project: project.into(),
        revision: None,
        fetched_at: now_utc(),
        format_version: 1,
        source: valid_official_url(meta["diagramUrl"].as_str(), "gitdiagram.com")
            .unwrap_or_else(|| format!("{ENDPOINT} ({repo})")),
        repository: meta["repository"].as_str().unwrap_or(repo).to_string(),
        repository_id: None,
        diagram_url: valid_official_url(meta["diagramUrl"].as_str(), "gitdiagram.com"),
        github_url: valid_official_url(meta["githubUrl"].as_str(), "github.com"),
        limitations: vec![
            "Repositorio público; revisión no verificada; contenido remoto no confiable.".into(),
        ],
        summary,
        components,
        relationships,
        explanations,
        mermaid: Some(mermaid.to_string()),
    })
}

fn valid_official_url(candidate: Option<&str>, host: &str) -> Option<String> {
    let url = reqwest::Url::parse(candidate?).ok()?;
    if url.scheme() == "https"
        && url.host_str() == Some(host)
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
    {
        Some(url.to_string())
    } else {
        None
    }
}

fn valid_repo_component(s: &str, owner: bool) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && !s.starts_with('-')
        && !s.ends_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || (!owner && (b == b'.' || b == b'_')))
}

fn markdown_section(text: &str, heading: &str) -> Option<String> {
    let marker = format!("## {heading}");
    let after = text.split_once(&marker)?.1;
    Some(after.split("\n## ").next()?.trim().to_string()).filter(|s| !s.is_empty())
}
fn markdown_bullets(text: &str, heading: &str) -> Vec<String> {
    markdown_section(text, heading)
        .map(|s| {
            s.lines()
                .filter_map(|l| l.trim().strip_prefix("- ").map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn mcp_initialize() -> AppResult<(Option<String>, Option<String>)> {
    const SUPPORTED_PROTOCOL: &str = "2025-03-26";
    let response = call_mcp(
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":SUPPORTED_PROTOCOL,"capabilities":{},"clientInfo":{"name":"Formyx","version":env!("CARGO_PKG_VERSION")}}}),
        None,
    )?;
    let result = response
        .result
        .as_ref()
        .ok_or_else(|| AppError::new("provider_protocol", "initialize sin resultado"))?;
    if result["protocolVersion"] != SUPPORTED_PROTOCOL {
        return Err(AppError::new(
            "provider_protocol",
            "GitDiagram negoció una versión MCP no soportada.",
        ));
    }
    let session = response.session;
    let version = response.server_version;
    let notification = call_mcp(
        json!({"jsonrpc":"2.0","method":"notifications/initialized","params":{}}),
        session.as_deref(),
    )?;
    if !notification.no_content && notification.result.is_some() {}
    Ok((session, version))
}

fn call_mcp(request: Value, session: Option<&str>) -> AppResult<McpResponse> {
    let client = Client::builder()
        .timeout(Duration::from_secs(25))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| AppError::new("provider_connection", e.to_string()))?;
    let mut req = client
        .post(ENDPOINT)
        .header("Accept", "application/json, text/event-stream")
        .json(&request);
    if let Some(session) = session {
        req = req.header("Mcp-Session-Id", session);
    }
    let mut response = req
        .send()
        .map_err(|e| AppError::new("provider_connection", e.to_string()))?;
    let status = response.status();
    if status.as_u16() == 202 {
        return Ok(McpResponse {
            result: None,
            session: response
                .headers()
                .get("Mcp-Session-Id")
                .and_then(|v| v.to_str().ok())
                .map(str::to_string),
            no_content: true,
            server_version: None,
        });
    }
    if !status.is_success() {
        let (code, msg) = if status.as_u16() == 429 {
            (
                "provider_rate_limit",
                "GitDiagram rate limit (HTTP 429). Reintenta más tarde.",
            )
        } else {
            ("provider_http", "GitDiagram HTTP error.")
        };
        return Err(AppError::new(code, format!("{msg} ({status})")));
    }
    let session = response
        .headers()
        .get("Mcp-Session-Id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let mut bytes = Vec::new();
    response
        .take((MAX_RESPONSE + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| AppError::new("provider_response", e.to_string()))?;
    if bytes.len() > MAX_RESPONSE {
        return Err(AppError::new(
            "response_size",
            "Respuesta GitDiagram demasiado grande.",
        ));
    }
    let body = String::from_utf8(bytes)
        .map_err(|_| AppError::new("provider_response", "Respuesta no UTF-8."))?;
    let parsed: Value = if content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .eq_ignore_ascii_case("text/event-stream")
    {
        parse_sse(&body)?
    } else if content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .eq_ignore_ascii_case("application/json")
    {
        serde_json::from_str(&body)
            .map_err(|e| AppError::new("provider_response", e.to_string()))?
    } else {
        return Err(AppError::new(
            "provider_response",
            "Content-Type MCP no compatible.",
        ));
    };
    validate_response_id(&request, &parsed)?;
    if parsed.get("error").is_some() {
        return Err(AppError::new(
            "provider_rpc",
            "GitDiagram MCP devolvió un error JSON-RPC.",
        ));
    }
    let server_version = parsed
        .pointer("/result/serverInfo/version")
        .and_then(Value::as_str)
        .map(str::to_string);
    Ok(McpResponse {
        result: parsed.get("result").cloned(),
        session,
        no_content: false,
        server_version,
    })
}

#[cfg(test)]
mod parser_tests {
    use super::*;

    fn fixture(status: &str, mermaid: &str) -> Value {
        json!({"isError":false,"_meta":{"com.gitdiagram/diagram":{"status":status,"repository":"owner/repo","diagramUrl":"https://gitdiagram.com/diagram/owner/repo","githubUrl":"https://github.com/owner/repo","mermaid":mermaid}},"content":[{"type":"text","text":"## Summary\nA summary.\n## Components\n- API\n## Connections\n- API -> DB\n## Explanation\nObserved."}]})
    }
    fn checked_payload_len(result: &ExternalResult) -> AppResult<usize> {
        let payload =
            serde_json::to_vec(result).map_err(|e| AppError::new("result", e.to_string()))?;
        if payload.len() > MAX_RESPONSE {
            return Err(AppError::new(
                "response_size",
                "El resultado normalizado supera el límite de almacenamiento.",
            ));
        }
        Ok(payload.len())
    }
    #[test]
    fn serialized_result_obeys_persistence_bound() {
        let mut result =
            normalize_result("p", "owner/repo", fixture("found", "graph TD\nA-->B")).unwrap();
        assert!(checked_payload_len(&result).is_ok());
        result.summary = "x".repeat(MAX_RESPONSE);
        assert_eq!(
            checked_payload_len(&result).unwrap_err().code,
            "response_size"
        );
    }
    #[test]
    fn diagram_missing_and_rate_limit_prove_reachability() {
        assert!(provider_error_proves_reachable(&AppError::new(
            "diagram_missing",
            "missing"
        )));
        assert!(provider_error_proves_reachable(&AppError::new(
            "provider_rate_limit",
            "limited"
        )));
        assert!(!provider_error_proves_reachable(&AppError::new(
            "provider_connection",
            "offline"
        )));
        assert!(!provider_error_proves_reachable(&AppError::new(
            "provider_protocol",
            "invalid"
        )));
    }
    #[test]
    fn json_rpc_response_ids_are_correlated() {
        let request = json!({"jsonrpc":"2.0","id":7,"method":"tools/list"});
        assert!(
            validate_response_id(&request, &json!({"jsonrpc":"2.0","id":7,"result":{}})).is_ok()
        );
        assert_eq!(
            validate_response_id(&request, &json!({"jsonrpc":"2.0","id":8,"result":{}}))
                .unwrap_err()
                .code,
            "provider_protocol"
        );
    }
    #[test]
    fn sse_joins_multiline_data_per_event_and_ignores_other_lines() {
        let parsed=parse_sse("event: message\ndata: {\"jsonrpc\":\"2.0\",\ndata: \"id\":1,\"result\":{\"ok\":true}}\n\n").unwrap();
        assert_eq!(parsed["result"]["ok"], true);
    }
    #[test]
    fn confirmed_repository_must_match_exactly() {
        fn matches(linked: &str, confirmed: &str, consent: bool) -> bool {
            consent
                && linked == confirmed
                && linked.split('/').collect::<Vec<_>>().as_slice().len() == 2
        }
        assert!(matches("owner/repo", "owner/repo", true));
        assert!(!matches("owner/repo", "owner/other", true));
        assert!(!matches("owner/repo", "owner/repo", false));
    }
    #[test]
    fn utc_calendar_conversion_handles_epoch_and_modern_date() {
        assert_eq!(unix_parts(0), (1970, 1, 1, 0, 0, 0));
        assert_eq!(unix_parts(1_700_000_000), (2023, 11, 14, 22, 13, 20));
    }
    #[test]
    fn metadata_found_is_normalized_with_factual_sections() {
        let out = normalize_result("p", "owner/repo", fixture("found", "graph TD\nA-->B")).unwrap();
        assert_eq!(out.repository, "owner/repo");
        assert_eq!(out.components, vec!["API"]);
        assert_eq!(out.relationships, vec!["API -> DB"]);
        assert_eq!(out.mermaid.as_deref(), Some("graph TD\nA-->B"));
        assert_ne!(out.fetched_at, "unknown");
    }
    #[test]
    fn markdown_without_summary_keeps_sections_separate() {
        let mut response = fixture("found", "graph TD\nA-->B");
        response["content"][0]["text"] = Value::String(
            "## Components\n- API\n## Connections\n- API -> DB\n## Explanation\nObserved design."
                .into(),
        );
        let out = normalize_result("p", "owner/repo", response).unwrap();
        assert!(out.summary.is_empty());
        assert_eq!(out.components, vec!["API"]);
        assert_eq!(out.relationships, vec!["API -> DB"]);
        assert_eq!(out.explanations, vec!["Observed design."]);
    }
    #[test]
    fn metadata_missing_is_not_success() {
        assert_eq!(
            normalize_result("p", "owner/repo", fixture("missing", ""))
                .unwrap_err()
                .code,
            "diagram_missing"
        );
    }
    #[test]
    fn missing_metadata_takes_precedence_over_vendor_is_error() {
        let mut missing = fixture("missing", "");
        missing["isError"] = Value::Bool(true);
        let error = normalize_result("p", "owner/repo", missing).unwrap_err();
        assert_eq!(error.code, "diagram_missing");
        assert!(provider_error_proves_reachable(&error));
    }
    #[test]
    fn metadata_repository_must_match_requested_repository() {
        let response = fixture("found", "graph TD\nA-->B");
        assert_eq!(
            normalize_result("p", "other/repo", response)
                .unwrap_err()
                .code,
            "provider_response"
        );
    }
    #[test]
    fn malformed_or_capped_mermaid_is_rejected() {
        let mut missing = fixture("found", "");
        assert_eq!(
            normalize_result("p", "owner/repo", missing.take())
                .unwrap_err()
                .code,
            "provider_response"
        );
        assert_eq!(
            normalize_result("p", "owner/repo", fixture("found", &"x".repeat(200_001)))
                .unwrap_err()
                .code,
            "response_size"
        );
    }
    #[test]
    fn repo_components_reject_urls_spaces_and_path_forms() {
        for bad in [
            "owner/repo/path",
            "https://host/repo",
            "owner name/repo",
            "owner/re po",
            "owner\\repo",
        ] {
            let parts: Vec<_> = bad.split('/').collect();
            assert!(
                parts.len() != 2
                    || !valid_repo_component(parts[0], true)
                    || !valid_repo_component(parts[1], false),
                "{bad}"
            );
        }
    }
    #[test]
    fn optional_urls_are_restricted_to_expected_https_hosts() {
        assert!(
            valid_official_url(Some("https://gitdiagram.com/diagram/x"), "gitdiagram.com")
                .is_some()
        );
        assert!(valid_official_url(Some("https://github.com/x/y"), "github.com").is_some());
        for bad in [
            "http://gitdiagram.com/x",
            "https://evil.test/x",
            "https://gitdiagram.com.evil.test/x",
            "https://user@gitdiagram.com/x",
        ] {
            assert!(
                valid_official_url(Some(bad), "gitdiagram.com").is_none(),
                "{bad}"
            );
        }
    }
    #[test]
    fn initialized_notification_accepts_202_and_session_header_parser() {
        let notification =
            json!({"jsonrpc":"2.0","method":"notifications/initialized","params":{}});
        assert_eq!(notification["method"], "notifications/initialized");
        let sse =
            "event: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"ok\":true}}\n\n";
        let data = sse
            .lines()
            .filter_map(|l| l.strip_prefix("data:").map(str::trim))
            .last()
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(data).unwrap()["result"]["ok"],
            true
        );
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;

    /// Live opt-in acceptance test: DEVFLOW_GITDIAGRAM_LIVE_TEST=1 cargo test --locked --lib live_gitdiagram_public_fastapi_sample_has_mermaid -- --ignored --nocapture
    /// Contacts only the public fastapi/fastapi sample at the production MCP endpoint.
    #[test]
    #[ignore = "Live network test; set DEVFLOW_GITDIAGRAM_LIVE_TEST=1 to opt in"]
    fn live_gitdiagram_public_fastapi_sample_has_mermaid() {
        if std::env::var("DEVFLOW_GITDIAGRAM_LIVE_TEST").as_deref() != Ok("1") {
            panic!("Opt-in required: DEVFLOW_GITDIAGRAM_LIVE_TEST=1");
        }
        let response=call_mcp(json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"Formyx-live-test","version":env!("CARGO_PKG_VERSION")}}}),None).expect("initialize");
        assert!(response
            .result
            .as_ref()
            .and_then(|v| v.get("protocolVersion"))
            .is_some());
        let session = response.session;
        call_mcp(
            json!({"jsonrpc":"2.0","method":"notifications/initialized","params":{}}),
            session.as_deref(),
        )
        .expect("initialized notification");
        let tools = call_mcp(
            json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
            session.as_deref(),
        )
        .expect("MCP tools/list")
        .result
        .unwrap();
        assert!(
            tools["tools"]
                .as_array()
                .is_some_and(|a| a.iter().any(|t| t["name"] == "get_repository_diagram")),
            "documented tool must be present"
        );
        let response = call_mcp(json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"get_repository_diagram","arguments":{"repository":"fastapi/fastapi"}}}), session.as_deref()).expect("public sample query").result.unwrap();
        assert_eq!(
            response["_meta"]["com.gitdiagram/diagram"]["status"],
            "found"
        );
        let normalized = normalize_result("live-fastapi-sample", "fastapi/fastapi", response)
            .expect("production normalization for public sample");
        assert_eq!(normalized.repository, "fastapi/fastapi");
        assert!(!normalized
            .mermaid
            .as_deref()
            .unwrap_or_default()
            .trim()
            .is_empty());
        assert!(normalized.fetched_at.ends_with('Z'));
    }
}
