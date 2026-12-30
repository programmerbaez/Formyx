//! Bounded, deterministic local repository analysis. Repository files are data only.
use crate::{
    database::Database,
    domain,
    errors::{AppError, AppResult},
    wiki_parser,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::{SystemTime, UNIX_EPOCH},
};

const ANALYZER_VERSION: &str = "0.6";
const MAX_FILES: usize = 1200;
const MAX_FILE: u64 = 262144;
const MAX_BYTES: u64 = 12 * 1024 * 1024;
const MAX_DEPTH: usize = 12;
const EXCLUDED_DIRS: &[&str] = &[
    "node_modules",
    "target",
    "vendor",
    "dist",
    "build",
    ".git",
    ".venv",
    "venv",
    "__pycache__",
    ".next",
    ".cache",
];
const SECRET_NAMES: &[&str] = &[
    ".env",
    ".env.local",
    ".env.production",
    "id_rsa",
    "id_ed25519",
    "credentials",
    "secrets",
];
pub(crate) const RETENTION_SETTING: &str = "analysis_retention_generations";
const DEFAULT_RETENTION_GENERATIONS: i64 = 10;
const MAX_RETENTION_GENERATIONS: i64 = 100;

fn err(s: &str) -> AppError {
    AppError::new("wiki", s)
}
fn save_run_state(
    c: &rusqlite::Connection,
    project: &str,
    status: &str,
    files: usize,
    total: Option<usize>,
    error: Option<&str>,
) -> rusqlite::Result<()> {
    c.execute("INSERT INTO wiki_run_state(project_id,status,files_processed,files_total,error,started_at) VALUES(?1,?2,?3,?4,?5,CASE WHEN ?2='analyzing' THEN strftime('%Y-%m-%dT%H:%M:%fZ','now') ELSE NULL END) ON CONFLICT(project_id) DO UPDATE SET status=excluded.status,files_processed=excluded.files_processed,files_total=coalesce(excluded.files_total,wiki_run_state.files_total),error=excluded.error,started_at=CASE WHEN excluded.status='analyzing' AND wiki_run_state.status!='analyzing' THEN strftime('%Y-%m-%dT%H:%M:%fZ','now') ELSE wiki_run_state.started_at END,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')", params![project,status,files as i64,total.map(|n|n as i64),error])?;
    Ok(())
}
fn retention_limit(c: &rusqlite::Connection) -> rusqlite::Result<i64> {
    let stored: Option<String> = c
        .query_row(
            "SELECT value FROM app_settings WHERE key=?1",
            [RETENTION_SETTING],
            |row| row.get(0),
        )
        .optional()?;
    Ok(stored
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|value| (1..=MAX_RETENTION_GENERATIONS).contains(value))
        .unwrap_or(DEFAULT_RETENTION_GENERATIONS))
}

// Keeps the active generation (always) plus the newest inactive generations
// within the configured limit, and removes the Architecture cache tied to
// pruned or nonexistent Wiki generations. Callers own the transaction.
pub(crate) fn prune_generations(c: &rusqlite::Connection, project: &str) -> rusqlite::Result<()> {
    let limit = retention_limit(c)?;
    let active: Option<i64> = c
        .query_row(
            "SELECT id FROM wiki_generations WHERE project_id=?1 AND active=1",
            [project],
            |row| row.get(0),
        )
        .optional()?;
    let mut keep = HashSet::new();
    if let Some(id) = active {
        keep.insert(id);
    }
    let inactive_capacity = if active.is_some() { limit - 1 } else { limit };
    if inactive_capacity > 0 {
        let mut statement = c.prepare(
            "SELECT id FROM wiki_generations WHERE project_id=?1 AND active=0 ORDER BY id DESC LIMIT ?2",
        )?;
        let ids = statement
            .query_map(params![project, inactive_capacity], |row| {
                row.get::<_, i64>(0)
            })?
            .collect::<Result<Vec<_>, _>>()?;
        keep.extend(ids);
    }
    let rows = {
        let mut statement =
            c.prepare("SELECT id,payload FROM wiki_generations WHERE project_id=?1")?;
        let rows = statement
            .query_map([project], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    for (id, payload) in rows {
        if keep.contains(&id) {
            continue;
        }
        if let Ok(generation) = serde_json::from_str::<Generation>(&payload) {
            c.execute(
                "DELETE FROM architecture_generations WHERE project_id=?1 AND revision=?2",
                params![project, format!("{}:generation:{id}", generation.revision)],
            )?;
        }
        c.execute(
            "DELETE FROM wiki_generations WHERE project_id=?1 AND id=?2 AND active=0",
            params![project, id],
        )?;
    }
    let remaining = {
        let mut statement = c.prepare("SELECT id FROM wiki_generations WHERE project_id=?1")?;
        let remaining = statement
            .query_map([project], |row| row.get::<_, i64>(0))?
            .collect::<Result<HashSet<_>, _>>()?;
        remaining
    };
    let cached_revisions = {
        let mut statement =
            c.prepare("SELECT revision FROM architecture_generations WHERE project_id=?1")?;
        let revisions = statement
            .query_map([project], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        revisions
    };
    for revision in cached_revisions {
        let orphan = revision
            .rsplit_once(":generation:")
            .and_then(|(_, suffix)| suffix.parse::<i64>().ok())
            .is_some_and(|id| !remaining.contains(&id));
        if orphan {
            c.execute(
                "DELETE FROM architecture_generations WHERE project_id=?1 AND revision=?2",
                params![project, revision],
            )?;
        }
    }
    Ok(())
}

fn publish_generation(
    c: &mut rusqlite::Connection,
    project: &str,
    generation: &Generation,
) -> rusqlite::Result<()> {
    let tx = c.transaction()?;
    tx.execute(
        "INSERT INTO wiki_generations(project_id,active,payload) VALUES(?1,0,?2)",
        params![
            project,
            serde_json::to_string(generation)
                .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?
        ],
    )?;
    let id = tx.last_insert_rowid();
    tx.execute(
        "UPDATE wiki_generations SET active=0 WHERE project_id=?1 AND active=1",
        [project],
    )?;
    tx.execute("UPDATE wiki_generations SET active=1 WHERE id=?1", [id])?;
    prune_generations(&tx, project)?;
    tx.commit()
}
#[derive(Default)]
struct Run {
    cancel: Arc<AtomicBool>,
    status: String,
    files: usize,
    total: Option<usize>,
    error: Option<String>,
}
#[derive(Default)]
struct Runs(Mutex<HashMap<String, Run>>);
static RUNS: OnceLock<Runs> = OnceLock::new();

#[derive(Serialize, Deserialize, Clone)]
pub struct Symbol {
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) line: usize,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct TreeFile {
    pub(crate) path: String,
    pub(crate) language: String,
    pub(crate) symbols: Vec<Symbol>,
    #[serde(default)]
    content_sha256: String,
    #[serde(skip)]
    source_text: String,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Generation {
    id: String,
    pub(crate) revision: String,
    #[serde(default)]
    source_identity: String,
    generated_at: String,
    analyzer_version: String,
    files_processed: usize,
    markdown: String,
    pub(crate) tree: Vec<TreeFile>,
    errors: Vec<String>,
    limitations: Vec<String>,
}
#[derive(Serialize)]
pub struct Progress {
    files_processed: usize,
    files_total: Option<usize>,
}
#[derive(Serialize)]
pub struct State {
    source: Option<serde_json::Value>,
    status: String,
    progress: Progress,
    stale: bool,
    current: Option<Generation>,
    error: Option<String>,
}

fn source_stale(kind: &str, path: Option<&str>, current: Option<&Generation>) -> Option<bool> {
    if kind != "local" {
        return None;
    }
    let generation = current?;
    let root = std::fs::canonicalize(path?).ok()?;
    if !root.is_dir() {
        return Some(true);
    }
    if generation.source_identity != format!("local:{}", root.to_string_lossy()) {
        return Some(true);
    }
    let mut files = Vec::new();
    let mut bytes = 0;
    let mut hash = Sha256::new();
    let cancel = AtomicBool::new(false);
    let mut limitations = Vec::new();
    let previous = if generation.analyzer_version == ANALYZER_VERSION {
        generation
            .tree
            .iter()
            .cloned()
            .map(|file| (file.path.clone(), file))
            .collect()
    } else {
        HashMap::new()
    };
    if scan(
        &root,
        &root,
        0,
        &cancel,
        &mut files,
        &mut bytes,
        None,
        &mut hash,
        &previous,
        &mut limitations,
    )
    .is_err()
    {
        return None;
    }
    let revision = format!("local:sha256:{:x}", hash.finalize());
    Some(generation.revision != revision || generation.analyzer_version != ANALYZER_VERSION)
}

pub(crate) fn scope_project(db: &Database, p: &str) -> AppResult<()> {
    domain::id(p)?;
    db.with_connection(|c| {
        if c.query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1)",
            [p],
            |r| r.get::<_, bool>(0),
        )? {
            Ok(())
        } else {
            Err(err("Proyecto inexistente."))
        }
    })
}
fn scope(db: &Database, p: &str) -> AppResult<()> {
    scope_project(db, p)
}
fn excluded(p: &Path) -> bool {
    if p.components()
        .any(|c| EXCLUDED_DIRS.contains(&c.as_os_str().to_string_lossy().as_ref()))
    {
        return true;
    }
    let name = p.file_name().and_then(|x| x.to_str()).unwrap_or("");
    SECRET_NAMES.contains(&name)
        || name.starts_with(".env.")
        || name.ends_with(".pem")
        || name.ends_with(".key")
        || name.ends_with(".p12")
        || name.ends_with(".pfx")
}
fn push_limitation(limitations: &mut Vec<String>, text: String) {
    if !limitations.contains(&text) {
        limitations.push(text);
    }
}
fn scan(
    root: &Path,
    here: &Path,
    depth: usize,
    cancel: &AtomicBool,
    out: &mut Vec<TreeFile>,
    bytes: &mut u64,
    progress: Option<(&str, &rusqlite::Connection)>,
    revision: &mut Sha256,
    previous: &HashMap<String, TreeFile>,
    limitations: &mut Vec<String>,
) -> AppResult<()> {
    if cancel.load(Ordering::SeqCst) {
        return Err(err("Análisis cancelado."));
    }
    if depth > MAX_DEPTH {
        push_limitation(
            limitations,
            format!("Se alcanzó el límite de profundidad ({MAX_DEPTH})."),
        );
        return Ok(());
    }
    if out.len() >= MAX_FILES {
        push_limitation(
            limitations,
            format!("Se alcanzó el límite de archivos ({MAX_FILES})."),
        );
        return Ok(());
    }
    if *bytes >= MAX_BYTES {
        push_limitation(
            limitations,
            format!("Se alcanzó el límite total de contenido ({MAX_BYTES} bytes)."),
        );
        return Ok(());
    }
    let mut entries = std::fs::read_dir(here)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        if cancel.load(Ordering::SeqCst) {
            return Err(err("Análisis cancelado."));
        }
        let p = e.path();
        if excluded(&p) {
            continue;
        }
        let meta = std::fs::symlink_metadata(&p)?;
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            scan(
                root,
                &p,
                depth + 1,
                cancel,
                out,
                bytes,
                progress,
                revision,
                previous,
                limitations,
            )?;
        } else if meta.is_file()
            && meta.len() <= MAX_FILE
            && bytes.saturating_add(meta.len()) <= MAX_BYTES
            && out.len() < MAX_FILES
        {
            let canonical = std::fs::canonicalize(&p)?;
            if !canonical.starts_with(root) {
                push_limitation(
                    limitations,
                    "Se omitió un archivo que resuelve fuera de la carpeta seleccionada.".into(),
                );
                continue;
            }
            let data = std::fs::read(&canonical)?;
            if data.contains(&0) {
                continue;
            }
            let Ok(text) = std::str::from_utf8(&data) else {
                continue;
            };
            *bytes += data.len() as u64;
            let path = p
                .strip_prefix(root)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/");
            let content_sha256 = format!("{:x}", Sha256::digest(&data));
            revision.update((path.len() as u64).to_be_bytes());
            revision.update(path.as_bytes());
            revision.update(content_sha256.as_bytes());
            let (language, found) = if let Some(cached) = previous
                .get(&path)
                .filter(|f| f.content_sha256 == content_sha256 && !f.content_sha256.is_empty())
            {
                (cached.language.clone(), cached.symbols.clone())
            } else if progress.is_none() {
                (String::new(), Vec::new())
            } else {
                let parsed = wiki_parser::analyze(&path, text);
                if let Some(limitation) = parsed.limitation {
                    push_limitation(limitations, format!("{path}: {limitation}"));
                }
                (
                    parsed.language,
                    parsed
                        .symbols
                        .into_iter()
                        .map(|s| Symbol {
                            name: s.name,
                            kind: s.kind,
                            line: s.line,
                        })
                        .collect(),
                )
            };
            out.push(TreeFile {
                path,
                language,
                symbols: found,
                content_sha256,
                source_text: text.to_owned(),
            });
            if out.len() % 10 == 0 {
                if let Some((project, db)) = progress {
                    save_run_state(db, project, "analyzing", out.len(), None, None)
                        .map_err(|e| err(&format!("No se pudo guardar el progreso: {e}")))?;
                }
            }
        } else if meta.is_file() && meta.len() > MAX_FILE {
            push_limitation(
                limitations,
                format!("Se omitió un archivo mayor a {MAX_FILE} bytes."),
            );
        } else if meta.is_file() && bytes.saturating_add(meta.len()) > MAX_BYTES {
            push_limitation(
                limitations,
                format!("Se alcanzó el límite total de contenido ({MAX_BYTES} bytes)."),
            );
        }
    }
    Ok(())
}

fn safe_md(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('`', "\\`")
        .replace('[', "\\[")
        .replace(']', "\\]")
}
fn render_markdown(
    project: &str,
    description: &str,
    source: &str,
    revision: &str,
    files: &[TreeFile],
) -> String {
    use std::collections::{BTreeMap, BTreeSet};
    let mut languages = BTreeMap::<String, usize>::new();
    let mut roots = BTreeSet::new();
    let mut dependencies = BTreeSet::new();
    let mut entrypoints = Vec::new();
    let mut routes = Vec::new();
    let mut tauri_commands = Vec::new();
    let mut database = Vec::new();
    let mut symbols = Vec::new();
    let mut install_build = Vec::new();
    let mut purpose = None;
    let mut frameworks = BTreeSet::new();
    for file in files {
        *languages.entry(file.language.clone()).or_default() += 1;
        if let Some(root) = file.path.split('/').next() {
            roots.insert(root.to_owned());
        }
        let name = file.path.rsplit('/').next().unwrap_or(&file.path);
        if matches!(
            name,
            "main.rs"
                | "lib.rs"
                | "main.py"
                | "index.js"
                | "index.ts"
                | "index.tsx"
                | "main.ts"
                | "main.tsx"
                | "index.php"
                | "App.swift"
        ) {
            entrypoints.push(format!("- Detectado: `{}`", safe_md(&file.path)));
        }
        if name == "README.md" && purpose.is_none() {
            purpose = file
                .source_text
                .lines()
                .find(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
                .map(|line| line.trim().to_owned())
                .or_else(|| {
                    file.source_text
                        .lines()
                        .find(|line| line.starts_with("# "))
                        .map(|line| line.trim_start_matches("# ").trim().to_owned())
                });
        }
        if name == "package.json" {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&file.source_text) {
                for section in ["dependencies", "devDependencies", "peerDependencies"] {
                    if let Some(map) = json[section].as_object() {
                        for (dep, version) in map {
                            dependencies
                                .insert(format!("`{dep}` {}", version.as_str().unwrap_or("")));
                            if matches!(
                                dep.as_str(),
                                "react" | "next" | "vite" | "express" | "@tauri-apps/api"
                            ) {
                                frameworks.insert(dep.clone());
                            }
                        }
                    }
                }
                if let Some(scripts) = json["scripts"].as_object() {
                    for name in ["install", "build"] {
                        if let Some(command) = scripts.get(name).and_then(|v| v.as_str()) {
                            install_build.push(format!(
                                "- Detectado en `{}`: `{name}` → `{}`",
                                safe_md(&file.path),
                                safe_md(command)
                            ));
                        }
                    }
                }
            }
        } else if name == "composer.json" {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&file.source_text) {
                if let Some(map) = json["require"].as_object() {
                    for (dep, version) in map {
                        dependencies.insert(format!("`{dep}` {}", version.as_str().unwrap_or("")));
                        if dep == "laravel/framework" {
                            frameworks.insert("Laravel".into());
                        }
                    }
                }
            }
        } else if name == "Cargo.toml" {
            for (line_no, line) in file.source_text.lines().enumerate() {
                let trimmed = line.trim();
                if trimmed == "[dependencies]" || trimmed == "[dev-dependencies]" {
                    continue;
                }
                if trimmed.starts_with("tauri ") {
                    frameworks.insert("Tauri".into());
                }
                if ["axum", "actix-web", "rocket"]
                    .iter()
                    .any(|fw| trimmed.starts_with(&format!("{fw} ")))
                {
                    frameworks.insert(trimmed.split_whitespace().next().unwrap_or("").into());
                }
                if trimmed.contains(" = ") && !trimmed.starts_with('[') && !trimmed.starts_with('#')
                {
                    dependencies.insert(format!(
                        "`{}` — `{}:{}`",
                        safe_md(trimmed.split('=').next().unwrap_or("").trim()),
                        safe_md(&file.path),
                        line_no + 1
                    ));
                }
            }
        } else if name == "requirements.txt" || name == "pyproject.toml" {
            for (line_no, line) in file.source_text.lines().enumerate() {
                let dep = line
                    .trim()
                    .split(['=', '<', '>', '['])
                    .next()
                    .unwrap_or("")
                    .trim();
                if !dep.is_empty() && !dep.starts_with('#') {
                    dependencies.insert(format!(
                        "`{dep}` — `{}:{}`",
                        safe_md(&file.path),
                        line_no + 1
                    ));
                    if matches!(
                        dep.to_ascii_lowercase().as_str(),
                        "django" | "fastapi" | "flask"
                    ) {
                        frameworks.insert(dep.into());
                    }
                }
            }
        }
        for (index, line) in file.source_text.lines().enumerate() {
            let line_no = index + 1;
            let trimmed = line.trim();
            if file.path.to_ascii_lowercase().contains("migration")
                && (trimmed.to_ascii_uppercase().starts_with("CREATE TABLE")
                    || trimmed.to_ascii_uppercase().starts_with("ALTER TABLE"))
            {
                database.push(format!(
                    "- Detectado: `{}` — `{}:{}`",
                    safe_md(trimmed),
                    safe_md(&file.path),
                    line_no
                ));
            }
            if [
                "Route::get",
                "Route::post",
                "Route::put",
                "Route::delete",
                "router.get",
                "router.post",
                "app.get(",
                "app.post(",
                "#[get(",
                "#[post(",
                "#[put(",
                "#[delete(",
            ]
            .iter()
            .any(|needle| trimmed.contains(needle))
            {
                routes.push(format!(
                    "- Inferido por sintaxis de ruta: `{}` — `{}:{}`",
                    safe_md(trimmed),
                    safe_md(&file.path),
                    line_no
                ));
            }
            if trimmed.contains("#[tauri::command]") {
                let next = file.source_text.lines().skip(index + 1).find(|candidate| {
                    candidate.trim_start().starts_with("pub ")
                        || candidate.trim_start().starts_with("fn ")
                });
                tauri_commands.push(format!(
                    "- Detectada anotación `{}` — `{}:{}`",
                    safe_md(next.unwrap_or("función no resuelta")),
                    safe_md(&file.path),
                    line_no
                ));
            }
        }
        for symbol in &file.symbols {
            symbols.push(format!(
                "- Detectado: {} `{}` — `{}:{}`",
                symbol.kind,
                safe_md(&symbol.name),
                safe_md(&file.path),
                symbol.line
            ));
        }
    }
    let section = |items: &[String]| {
        if items.is_empty() {
            "- Desconocido: no detectado en los archivos analizados.".to_owned()
        } else {
            items.join("\n")
        }
    };
    let languages = languages
        .into_iter()
        .map(|(language, count)| format!("- Detectado: {language} ({count} archivos)"))
        .collect::<Vec<_>>();
    let dirs = roots
        .into_iter()
        .map(|path| format!("- Detectado: `{}`", safe_md(&path)))
        .collect::<Vec<_>>();
    let frameworks = frameworks
        .into_iter()
        .map(|framework| format!("- Inferido por manifiesto: {framework}"))
        .collect::<Vec<_>>();
    let purpose = purpose
        .map(|text| format!("- Detectado en README: {}", safe_md(&text)))
        .or_else(|| {
            (!description.trim().is_empty()).then(|| {
                format!(
                    "- Detectado en metadatos del proyecto: {}",
                    safe_md(description)
                )
            })
        })
        .unwrap_or_else(|| {
            "- Desconocido: el propósito no se pudo determinar a partir de metadatos fiables."
                .into()
        });
    let mut markdown=format!("# {}\n\nGenerado estáticamente desde `{}` en la revisión `{}`. Se analizaron datos sin ejecutar código del repositorio.\n\n## Propósito\n{}\n\n## Stack tecnológico\n{}\n\n## Frameworks\n{}\n\n## Arquitectura y estructura\n{}",
        safe_md(project),safe_md(source),revision,purpose,section(&languages),section(&frameworks),section(&dirs));
    for (heading, items) in [
        ("Módulos, clases y funciones", section(&symbols)),
        ("Rutas y endpoints", section(&routes)),
        ("Comandos Tauri", section(&tauri_commands)),
        ("Base de datos y migraciones", section(&database)),
        (
            "Dependencias",
            section(&dependencies.into_iter().collect::<Vec<_>>()),
        ),
        ("Puntos de entrada", section(&entrypoints)),
        ("Instalación y compilación", section(&install_build)),
    ] {
        markdown.push_str(&format!("\n\n## {heading}\n{items}"));
    }
    markdown
}
fn db_state_files(dbpath: &Path, project: &str) -> AppResult<usize> {
    let conn = rusqlite::Connection::open(dbpath).map_err(|e| err(&e.to_string()))?;
    conn.query_row(
        "SELECT files_processed FROM wiki_run_state WHERE project_id=?1",
        [project],
        |r| r.get(0),
    )
    .map_err(|e| err(&e.to_string()))
}

#[tauri::command]
pub async fn wiki_pick_local(
    app: tauri::AppHandle,
    db: tauri::State<'_, Database>,
    project: String,
) -> AppResult<Option<serde_json::Value>> {
    scope(db.inner(), &project)?;
    use tauri_plugin_dialog::DialogExt;
    let Some(f) = app.dialog().file().blocking_pick_folder() else {
        return Ok(None);
    };
    let p = std::fs::canonicalize(f.into_path().map_err(|_| err("Ruta inválida."))?)
        .map_err(|_| err("No se pudo acceder."))?;
    if !p.is_dir() {
        return Err(err("No es un directorio."));
    }
    let label = p
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Repositorio")
        .to_owned();
    db.with_connection(|c| { c.execute("INSERT INTO wiki_sources(project_id,source_kind,local_path) VALUES(?1,'local',?2) ON CONFLICT(project_id) DO UPDATE SET source_kind='local',local_path=excluded.local_path", params![project, p.to_string_lossy()])?; Ok(()) })?;
    Ok(Some(serde_json::json!({"label":label})))
}
#[tauri::command]
pub fn wiki_set_source(
    db: tauri::State<'_, Database>,
    project: String,
    source_kind: String,
) -> AppResult<()> {
    scope(db.inner(), &project)?;
    if source_kind != "local" && source_kind != "github" {
        return Err(err("Tipo de fuente inválido."));
    }
    db.with_connection(|c| {
        if source_kind == "github" {
            let linked: Option<i64> = c
                .query_row(
                    "SELECT github_id FROM github_repositories WHERE project_id=?1",
                    [&project],
                    |r| r.get(0),
                )
                .optional()?
                .flatten();
            if !linked.is_some_and(|id| id > 0) {
                return Err(err("Vincula un repositorio GitHub permanente primero."));
            }
        }
        let changed = c.execute(
            "UPDATE wiki_sources SET source_kind=?2 WHERE project_id=?1",
            params![project, source_kind],
        )?;
        if changed == 0 {
            c.execute(
                "INSERT INTO wiki_sources(project_id,source_kind) VALUES(?1,?2)",
                params![project, source_kind],
            )?;
        }
        Ok(())
    })
}
#[tauri::command]
pub async fn wiki_get_state(
    app: tauri::AppHandle,
    db: tauri::State<'_, Database>,
    project: String,
) -> AppResult<State> {
    scope(db.inner(), &project)?;
    let (source, payload) = db.with_connection(|c| {
        let source: Option<(String, Option<String>)> = c
            .query_row(
                "SELECT source_kind,local_path FROM wiki_sources WHERE project_id=?1",
                [&project],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let payload: Option<String> = c
            .query_row(
                "SELECT payload FROM wiki_generations WHERE project_id=?1 AND active=1",
                [&project],
                |r| r.get(0),
            )
            .optional()?;
        Ok((source, payload))
    })?;
    let current: Option<Generation> = payload
        .map(|x| serde_json::from_str(&x).map_err(|_| err("La generación guardada está dañada.")))
        .transpose()?;
    let run = db.with_connection(|c| Ok(c.query_row("SELECT status,files_processed,files_total,error FROM wiki_run_state WHERE project_id=?1", [&project], |r| Ok((r.get::<_,String>(0)?,r.get::<_,usize>(1)?,r.get::<_,Option<usize>>(2)?,r.get::<_,Option<String>>(3)?))).optional()?))?;
    let (status, files, total, error) = run.unwrap_or(("idle".into(), 0, None, None));
    let stale = if status == "analyzing" || status == "running" {
        None
    } else if source.as_ref().is_some_and(|(kind, _)| kind == "github") {
        let repository: Option<i64> = db.with_connection(|c| {
            Ok(c.query_row(
                "SELECT github_id FROM github_repositories WHERE project_id=?1",
                [&project],
                |r| r.get::<_, Option<i64>>(0),
            )
            .optional()?
            .flatten())
        })?;
        match (repository, current.as_ref()) {
            (Some(id), Some(generation))
                if generation.source_identity != format!("github:{id}")
                    || generation.analyzer_version != ANALYZER_VERSION =>
            {
                Some(true)
            }
            (Some(id), Some(generation)) => {
                let previous = generation.revision.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    use tauri::Manager;
                    let token = app.state::<crate::github::Session>().token().ok().flatten();
                    crate::github::wiki_current_revision(id, token.as_deref())
                        .ok()
                        .map(|sha| sha != previous)
                })
                .await
                .map_err(|e| err(&e.to_string()))?
            }
            (None, Some(_)) => Some(true),
            _ => None,
        }
    } else {
        let source = source.clone();
        let current = current.clone();
        tauri::async_runtime::spawn_blocking(move || {
            source
                .as_ref()
                .and_then(|(kind, path)| source_stale(kind, path.as_deref(), current.as_ref()))
        })
        .await
        .map_err(|e| err(&e.to_string()))?
    };
    let (status, stale) = if status == "analyzing" || status == "running" {
        (status, stale.unwrap_or(false))
    } else if status == "failed" {
        ("error".into(), stale.unwrap_or(false))
    } else if status == "cancelled" {
        ("pending".into(), stale.unwrap_or(false))
    } else if current.is_none() {
        ("pending".into(), false)
    } else if stale == Some(true) {
        ("outdated".into(), true)
    } else if current
        .as_ref()
        .is_some_and(|generation| !generation.limitations.is_empty())
    {
        ("partial".into(), false)
    } else if stale.is_none() {
        ("unknown".into(), false)
    } else {
        ("updated".into(), false)
    };
    let source = source.map(|(kind,path)| serde_json::json!({"kind":kind,"label":path.as_deref().and_then(|p|Path::new(p).file_name().map(|n|n.to_string_lossy().to_string())),"revision":current.as_ref().map(|generation|generation.revision.clone())}));
    Ok(State {
        source,
        status,
        progress: Progress {
            files_processed: files,
            files_total: total,
        },
        stale,
        current,
        error,
    })
}
#[tauri::command]
pub async fn wiki_generate(
    db: tauri::State<'_, Database>,
    session: tauri::State<'_, crate::github::Session>,
    project: String,
) -> AppResult<serde_json::Value> {
    scope(db.inner(), &project)?;
    let (kind,path,repo,project_name,project_description,repo_name) = db.with_connection(|c| Ok(c.query_row("SELECT ws.source_kind,ws.local_path,gr.github_id,p.name,p.description,gr.full_name FROM wiki_sources ws JOIN projects p ON p.id=ws.project_id LEFT JOIN github_repositories gr ON gr.project_id=ws.project_id WHERE ws.project_id=?1", [&project], |r| Ok((r.get::<_,String>(0)?,r.get::<_,Option<String>>(1)?,r.get::<_,Option<i64>>(2)?,r.get::<_,String>(3)?,r.get::<_,String>(4)?,r.get::<_,Option<String>>(5)?)))?))?;
    let root = if kind == "local" {
        let root = std::fs::canonicalize(PathBuf::from(
            path.as_deref()
                .ok_or_else(|| err("Selecciona una carpeta."))?,
        ))
        .map_err(|_| err("No se pudo acceder a la carpeta."))?;
        if !root.is_dir() {
            return Err(err("La fuente no es un directorio."));
        }
        Some(root)
    } else {
        None
    };
    let remote_token = if kind == "github" {
        Some(
            session
                .token()?
                .ok_or_else(|| err("Conecta GitHub para analizar esta fuente."))?,
        )
    } else {
        None
    };
    let repository_id = if kind == "github" {
        Some(
            repo.filter(|v| *v > 0)
                .ok_or_else(|| err("Repositorio GitHub permanente no vinculado."))?,
        )
    } else {
        None
    };
    let id = uuid::Uuid::new_v4().to_string();
    let flag = Arc::new(AtomicBool::new(false));
    {
        let mut runs = RUNS
            .get_or_init(Runs::default)
            .0
            .lock()
            .map_err(|_| err("Estado no disponible."))?;
        if runs
            .get(&project)
            .is_some_and(|r| r.status == "analyzing" || r.status == "running")
        {
            return Err(err("Ya hay un análisis activo para el proyecto."));
        }
        runs.insert(
            project.clone(),
            Run {
                cancel: flag.clone(),
                status: "analyzing".into(),
                files: 0,
                total: None,
                error: None,
            },
        );
    }
    let result_id = id.clone();
    let proj = project.clone();
    let dbpath = db.path().to_path_buf();
    rusqlite::Connection::open(&dbpath)
        .and_then(|c| save_run_state(&c, &project, "analyzing", 0, None, None))
        .map_err(|e| err(&e.to_string()))?;
    tauri::async_runtime::spawn(async move {
        let remote = if let (Some(token), Some(repository_id)) = (remote_token, repository_id) {
            crate::github::wiki_source_snapshot(
                token,
                repository_id,
                MAX_FILES,
                MAX_BYTES as usize,
                flag.clone(),
            )
            .await
            .map(Some)
        } else {
            Ok(None)
        };
        let remote = match remote {
            Ok(snapshot) => snapshot,
            Err(error) => {
                let message = error.to_string();
                let status = if flag.load(Ordering::SeqCst) {
                    "cancelled"
                } else {
                    "failed"
                };
                if let Ok(connection) = rusqlite::Connection::open(&dbpath) {
                    let _ = save_run_state(&connection, &proj, status, 0, None, Some(&message));
                }
                if let Ok(mut runs) = RUNS.get_or_init(Runs::default).0.lock() {
                    if let Some(run) = runs.get_mut(&proj) {
                        run.status = status.into();
                        run.error = Some(message);
                    }
                }
                return;
            }
        };
        let total = remote.as_ref().map(|snapshot| snapshot.files.len());
        if let Ok(connection) = rusqlite::Connection::open(&dbpath) {
            let _ = save_run_state(&connection, &proj, "analyzing", 0, total, None);
        }
        if let Ok(mut runs) = RUNS.get_or_init(Runs::default).0.lock() {
            if let Some(run) = runs.get_mut(&proj) {
                run.total = total;
            }
        }
        let work_flag = flag.clone();
        let work_project = proj.clone();
        let work_id = result_id.clone();
        let worker_dbpath = dbpath.clone();
        let worker_project_name = project_name.clone();
        let worker_project_description = project_description.clone();
        let previous: Option<Generation> = rusqlite::Connection::open(&dbpath)
            .ok()
            .and_then(|connection| {
                connection
                    .query_row(
                        "SELECT payload FROM wiki_generations WHERE project_id=?1 AND active=1",
                        [&work_project],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()
                    .ok()
                    .flatten()
            })
            .and_then(|payload| serde_json::from_str(&payload).ok());
        let previous_files: HashMap<String, TreeFile> = previous
            .filter(|generation| generation.analyzer_version == ANALYZER_VERSION)
            .map(|generation| {
                generation
                    .tree
                    .into_iter()
                    .map(|file| (file.path.clone(), file))
                    .collect()
            })
            .unwrap_or_default();
        let worker_source_name = repo_name.unwrap_or_else(|| {
            path.as_ref()
                .and_then(|p| Path::new(p).file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("carpeta local")
                .to_owned()
        });
        let worker = tauri::async_runtime::spawn_blocking(move || -> AppResult<Generation> {
            let connection =
                rusqlite::Connection::open(&worker_dbpath).map_err(|e| err(&e.to_string()))?;
            let mut tree = Vec::new();
            let mut bytes = 0;
            let mut limitations = Vec::new();
            let revision;
            if let Some(snapshot) = remote {
                revision = snapshot.revision;
                limitations = snapshot.limitations;
                let total = snapshot.files.len();
                for (index, file) in snapshot.files.into_iter().enumerate() {
                    if work_flag.load(Ordering::SeqCst) {
                        return Err(err("Análisis cancelado."));
                    }
                    let digest = format!("{:x}", Sha256::digest(file.text.as_bytes()));
                    let (language, symbols) = if let Some(cached) =
                        previous_files.get(&file.path).filter(|cached| {
                            cached.content_sha256 == digest && !cached.content_sha256.is_empty()
                        }) {
                        (cached.language.clone(), cached.symbols.clone())
                    } else {
                        let parsed = wiki_parser::analyze(&file.path, &file.text);
                        if let Some(limitation) = parsed.limitation {
                            limitations.push(format!("{}: {}", file.path, limitation));
                        }
                        (
                            parsed.language,
                            parsed
                                .symbols
                                .into_iter()
                                .map(|s| Symbol {
                                    name: s.name,
                                    kind: s.kind,
                                    line: s.line,
                                })
                                .collect(),
                        )
                    };
                    tree.push(TreeFile {
                        path: file.path,
                        language,
                        symbols,
                        content_sha256: digest,
                        source_text: file.text,
                    });
                    if (index + 1) % 10 == 0 {
                        save_run_state(
                            &connection,
                            &work_project,
                            "analyzing",
                            index + 1,
                            Some(total),
                            None,
                        )
                        .map_err(|e| err(&format!("No se pudo guardar el progreso: {e}")))?;
                    }
                }
            } else {
                let root = root.as_ref().ok_or_else(|| err("Fuente local ausente."))?;
                let mut hash = Sha256::new();
                scan(
                    &root,
                    &root,
                    0,
                    &work_flag,
                    &mut tree,
                    &mut bytes,
                    Some((&work_project, &connection)),
                    &mut hash,
                    &previous_files,
                    &mut limitations,
                )?;
                revision = format!("local:sha256:{:x}", hash.finalize());
            }
            if work_flag.load(Ordering::SeqCst) {
                return Err(err("Análisis cancelado."));
            }
            let markdown = render_markdown(
                &worker_project_name,
                &worker_project_description,
                &worker_source_name,
                &revision,
                &tree,
            );
            let source_identity = if let Some(root) = root.as_ref() {
                format!("local:{}", root.to_string_lossy())
            } else {
                format!("github:{}", repository_id.unwrap_or_default())
            };
            Ok(Generation {
                id: work_id,
                revision,
                source_identity,
                generated_at: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs()
                    .to_string(),
                analyzer_version: ANALYZER_VERSION.into(),
                files_processed: tree.len(),
                markdown,
                tree,
                errors: vec![],
                limitations,
            })
        })
        .await;
        let final_result = match worker {
            Ok(Ok(generation)) if !flag.load(Ordering::SeqCst) => {
                let partial = !generation.limitations.is_empty() || !generation.errors.is_empty();
                match rusqlite::Connection::open(&dbpath).and_then(|mut connection| {
                    publish_generation(&mut connection, &proj, &generation)
                }) {
                    Ok(()) => Ok(partial),
                    Err(e) => Err(err(&format!("No se pudo publicar la Wiki: {e}"))),
                }
            }
            Ok(Ok(_)) => Err(err("Análisis cancelado.")),
            Ok(Err(e)) => Err(e),
            Err(e) => Err(err(&format!("El analizador terminó inesperadamente: {e}"))),
        };
        let status = match final_result {
            Ok(true) => "partial",
            Ok(false) => "complete",
            Err(_) if flag.load(Ordering::SeqCst) => "cancelled",
            Err(_) => "failed",
        };
        let message = final_result.as_ref().err().map(|e| e.to_string());
        let processed = db_state_files(&dbpath, &proj).unwrap_or(0);
        if let Ok(connection) = rusqlite::Connection::open(&dbpath) {
            let _ = save_run_state(
                &connection,
                &proj,
                status,
                processed,
                total,
                message.as_deref(),
            );
        }
        if let Ok(mut runs) = RUNS.get_or_init(Runs::default).0.lock() {
            if let Some(run) = runs.get_mut(&proj) {
                run.status = status.into();
                run.error = message;
            }
        }
    });
    Ok(serde_json::json!({"run_id":id}))
}
#[tauri::command]
pub fn wiki_cancel(db: tauri::State<'_, Database>, project: String) -> AppResult<()> {
    scope(db.inner(), &project)?;
    if let Some(run) = RUNS
        .get()
        .and_then(|r| r.0.lock().ok())
        .and_then(|mut r| r.get_mut(&project).map(|x| x.cancel.clone()))
    {
        run.store(true, Ordering::SeqCst);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn remote_freshness_is_unknown_and_missing_local_generation_is_pending() {
        assert_eq!(source_stale("github", None, None), None);
        assert_eq!(
            source_stale("local", Some("/missing/devflow-wiki"), None),
            None
        );
    }

    fn test_connection() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE wiki_run_state(
                    project_id TEXT PRIMARY KEY, status TEXT, files_processed INTEGER,
                    files_total INTEGER, error TEXT, started_at TEXT,
                    updated_at TEXT DEFAULT ''
                );
                CREATE TABLE wiki_generations(
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    project_id TEXT NOT NULL, active INTEGER NOT NULL, payload TEXT NOT NULL
                );
                CREATE UNIQUE INDEX wiki_generations_one_active
                    ON wiki_generations(project_id) WHERE active=1;
                CREATE TABLE app_settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
                CREATE TABLE architecture_generations(
                    project_id TEXT NOT NULL, revision TEXT NOT NULL, engine TEXT NOT NULL,
                    json_payload TEXT NOT NULL, mermaid TEXT NOT NULL,
                    PRIMARY KEY(project_id, revision, engine)
                );",
            )
            .unwrap();
        connection
    }

    fn generation(id: &str, markdown: &str) -> Generation {
        Generation {
            id: id.into(),
            revision: format!("local:{id}"),
            source_identity: "local:test".into(),
            generated_at: "2026-12-18T00:00:00Z".into(),
            analyzer_version: "test".into(),
            files_processed: 1,
            markdown: markdown.into(),
            tree: vec![],
            errors: vec![],
            limitations: vec![],
        }
    }

    fn scan_dir(
        root: &Path,
        db: &Connection,
        cancel: &AtomicBool,
    ) -> (Vec<TreeFile>, String, Vec<String>) {
        let root = std::fs::canonicalize(root).unwrap();
        let mut files = Vec::new();
        let mut bytes = 0;
        let mut revision = Sha256::new();
        let mut limitations = Vec::new();
        scan(
            &root,
            &root,
            0,
            cancel,
            &mut files,
            &mut bytes,
            Some(("project", db)),
            &mut revision,
            &HashMap::new(),
            &mut limitations,
        )
        .unwrap();
        (files, format!("{:x}", revision.finalize()), limitations)
    }

    #[test]
    fn freshness_checks_more_than_ten_files_without_writing_progress() {
        let root = std::env::temp_dir().join(format!("wiki-freshness-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        for i in 0..12 {
            std::fs::write(root.join(format!("src{i}.rs")), "fn sample() {}").unwrap();
        }
        let (tree, revision, _) = scan_dir(&root, &test_connection(), &AtomicBool::new(false));
        let mut current = generation("test", "# Test");
        current.tree = tree;
        current.analyzer_version = ANALYZER_VERSION.into();
        current.revision = format!("local:sha256:{revision}");
        current.source_identity =
            format!("local:{}", root.canonicalize().unwrap().to_string_lossy());
        assert_eq!(
            source_stale("local", root.to_str(), Some(&current)),
            Some(false)
        );
        std::fs::write(root.join("src11.rs"), "fn changed() {}").unwrap();
        assert_eq!(
            source_stale("local", root.to_str(), Some(&current)),
            Some(true)
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn parser_finds_devflow_symbols_with_real_lines() {
        let source =
            std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/wiki.rs"))
                .unwrap();
        let parsed = wiki_parser::analyze("src/wiki.rs", &source);
        assert!(parsed
            .symbols
            .iter()
            .any(|symbol| symbol.name == "wiki_generate"));
        assert!(parsed
            .symbols
            .iter()
            .any(|symbol| symbol.name == "wiki_cancel"));
        assert!(parsed.symbols.iter().all(|symbol| symbol.line > 0));
    }

    #[test]
    fn scan_excludes_secrets_generated_paths_and_symlinks() {
        let root = std::env::temp_dir().join(format!("wiki-scan-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("target")).unwrap();
        std::fs::write(root.join("src.rs"), "pub fn visible() {}").unwrap();
        std::fs::write(root.join(".env.local"), "TOKEN=must-not-read").unwrap();
        std::fs::write(root.join("target/generated.rs"), "pub fn generated() {}").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("src.rs"), root.join("linked.rs")).unwrap();

        let connection = test_connection();
        let (files, _, _) = scan_dir(&root, &connection, &AtomicBool::new(false));
        assert_eq!(
            files
                .iter()
                .map(|file| file.path.as_str())
                .collect::<Vec<_>>(),
            vec!["src.rs"]
        );
        assert!(!serde_json::to_string(&files)
            .unwrap()
            .contains("TOKEN=must-not-read"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn scan_reports_file_limit_and_hashes_source_contents() {
        let root = std::env::temp_dir().join(format!("wiki-size-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("large.txt"), vec![b'x'; MAX_FILE as usize + 1]).unwrap();
        std::fs::write(root.join("source.rs"), "pub fn first() {}").unwrap();
        let connection = test_connection();
        let (files, first_hash, limitations) =
            scan_dir(&root, &connection, &AtomicBool::new(false));
        assert_eq!(files.len(), 1);
        assert!(limitations.iter().any(|item| item.contains("mayor")));

        std::fs::write(root.join("source.rs"), "pub fn changed() {}").unwrap();
        let (_, second_hash, _) = scan_dir(&root, &connection, &AtomicBool::new(false));
        assert_ne!(first_hash, second_hash);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn incremental_scan_reuses_matching_hash_and_only_publishes_current_paths() {
        let root = std::env::temp_dir().join(format!("wiki-incremental-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let source = "pub fn actual() {}";
        std::fs::write(root.join("new.rs"), source).unwrap();
        let cached = TreeFile {
            path: "new.rs".into(),
            language: "Rust".into(),
            symbols: vec![Symbol {
                name: "reused".into(),
                kind: "function_item".into(),
                line: 1,
            }],
            content_sha256: format!("{:x}", Sha256::digest(source.as_bytes())),
            source_text: String::new(),
        };
        let mut prior = HashMap::new();
        prior.insert(cached.path.clone(), cached.clone());
        let canonical = std::fs::canonicalize(&root).unwrap();
        let mut files = Vec::new();
        let mut bytes = 0;
        let mut revision = Sha256::new();
        scan(
            &canonical,
            &canonical,
            0,
            &AtomicBool::new(false),
            &mut files,
            &mut bytes,
            Some(("project", &test_connection())),
            &mut revision,
            &prior,
            &mut Vec::new(),
        )
        .unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "new.rs");
        assert_eq!(files[0].symbols[0].name, "reused");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cancellation_stops_before_reading_sources() {
        let root = std::env::temp_dir().join(format!("wiki-cancel-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("source.rs"), "pub fn ignored() {}").unwrap();
        let connection = test_connection();
        let mut files = Vec::new();
        let mut bytes = 0;
        let mut revision = Sha256::new();
        let error = scan(
            &root,
            &root,
            0,
            &AtomicBool::new(true),
            &mut files,
            &mut bytes,
            Some(("project", &connection)),
            &mut revision,
            &HashMap::new(),
            &mut Vec::new(),
        )
        .unwrap_err();
        assert!(error.to_string().contains("cancel"));
        assert!(files.is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_publish_preserves_previous_active_generation_and_run_state() {
        let mut connection = test_connection();
        publish_generation(&mut connection, "project", &generation("old", "# Old")).unwrap();
        connection
            .execute_batch(
                "CREATE TRIGGER reject_new_active BEFORE UPDATE OF active ON wiki_generations
                 WHEN NEW.active=1 BEGIN SELECT RAISE(ABORT,'forced publication failure'); END;",
            )
            .unwrap();
        assert!(
            publish_generation(&mut connection, "project", &generation("new", "# New")).is_err()
        );
        let active: String = connection
            .query_row(
                "SELECT payload FROM wiki_generations WHERE project_id='project' AND active=1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(active.contains("# Old"));
        assert_eq!(
            connection
                .query_row(
                    "SELECT count(*) FROM wiki_generations WHERE project_id='project' AND active=1",
                    [],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap(),
            1
        );
        save_run_state(&connection, "project", "analyzing", 3, Some(10), None).unwrap();
        save_run_state(&connection, "project", "failed", 3, Some(10), Some("error")).unwrap();
        let (status, processed, total, error): (String, i64, i64, String) = connection
            .query_row(
                "SELECT status,files_processed,files_total,error FROM wiki_run_state WHERE project_id='project'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap();
        assert_eq!(
            (status.as_str(), processed, total, error.as_str()),
            ("failed", 3, 10, "error")
        );
    }

    fn insert_generation_row(
        c: &rusqlite::Connection,
        project: &str,
        id: i64,
        active: bool,
        label: &str,
    ) {
        let payload = serde_json::to_string(&generation(label, &format!("# {label}"))).unwrap();
        c.execute(
            "INSERT INTO wiki_generations(id,project_id,active,payload) VALUES(?1,?2,?3,?4)",
            params![id, project, active, payload],
        )
        .unwrap();
        c.execute(
            "INSERT INTO architecture_generations(project_id,revision,engine,json_payload,mermaid) VALUES(?1,?2,'static-tree-v2','{}','graph TD')",
            params![project, format!("local:{label}:generation:{id}")],
        ).unwrap();
    }

    fn architecture_revisions(c: &rusqlite::Connection, project: &str) -> Vec<String> {
        let mut statement = c
            .prepare("SELECT revision FROM architecture_generations WHERE project_id=?1 ORDER BY revision")
            .unwrap();
        statement
            .query_map([project], |row| row.get::<_, String>(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
    }

    #[test]
    fn publication_limits_generations_and_prunes_their_architecture_cache() {
        let mut connection = test_connection();
        connection
            .execute(
                "INSERT INTO app_settings(key,value) VALUES (?1,'3')",
                [RETENTION_SETTING],
            )
            .unwrap();
        for index in 1..=5 {
            publish_generation(
                &mut connection,
                "project",
                &generation(&format!("g{index}"), &format!("# Gen {index}")),
            )
            .unwrap();
            let id: i64 = connection
                .query_row(
                    "SELECT max(id) FROM wiki_generations WHERE project_id='project'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            connection
                .execute(
                    "INSERT INTO architecture_generations(project_id,revision,engine,json_payload,mermaid) VALUES('project',?1,'static-tree-v2','{}','graph TD')",
                    [format!("local:g{index}:generation:{id}")],
                )
                .unwrap();
        }
        let rows: Vec<(i64, i64, String)> = connection
            .prepare("SELECT id,active,payload FROM wiki_generations WHERE project_id='project' ORDER BY id")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows.iter()
                .map(|(_, active, _)| *active)
                .collect::<Vec<_>>(),
            vec![0, 0, 1]
        );
        assert!(rows[0].2.contains("# Gen 3"));
        assert!(rows[1].2.contains("# Gen 4"));
        assert!(rows[2].2.contains("# Gen 5"));
        let ids: Vec<i64> = rows.iter().map(|(id, _, _)| *id).collect();
        let expected = ids
            .iter()
            .map(|id| format!("local:g{id}:generation:{id}"))
            .collect::<Vec<_>>();
        assert_eq!(architecture_revisions(&connection, "project"), expected);
    }

    #[test]
    fn pruning_keeps_old_active_generation_and_its_architecture_row() {
        let connection = test_connection();
        connection
            .execute(
                "INSERT INTO app_settings(key,value) VALUES (?1,'3')",
                [RETENTION_SETTING],
            )
            .unwrap();
        for id in 1..=5 {
            insert_generation_row(&connection, "project", id, id == 1, &format!("h{id}"));
        }
        insert_generation_row(&connection, "other", 9, true, "other");
        connection
            .execute(
                "INSERT INTO architecture_generations(project_id,revision,engine,json_payload,mermaid) VALUES('project','orphan:generation:999','static-tree-v2','{}','graph TD')",
                [],
            )
            .unwrap();
        prune_generations(&connection, "project").unwrap();
        let ids: Vec<(i64, i64)> = connection
            .prepare(
                "SELECT id,active FROM wiki_generations WHERE project_id='project' ORDER BY id",
            )
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(ids, vec![(1, 1), (4, 0), (5, 0)]);
        assert_eq!(
            architecture_revisions(&connection, "project"),
            vec![
                "local:h1:generation:1".to_string(),
                "local:h4:generation:4".to_string(),
                "local:h5:generation:5".to_string(),
            ]
        );
        assert_eq!(
            architecture_revisions(&connection, "other"),
            vec!["local:other:generation:9".to_string()]
        );
        assert_eq!(
            connection
                .query_row(
                    "SELECT count(*) FROM wiki_generations WHERE project_id='other'",
                    [],
                    |row| row.get::<_, i64>(0)
                )
                .unwrap(),
            1
        );
    }

    #[test]
    fn failed_pruning_rolls_back_publication_and_preserves_active_generation() {
        let mut connection = test_connection();
        connection
            .execute(
                "INSERT INTO app_settings(key,value) VALUES (?1,'1')",
                [RETENTION_SETTING],
            )
            .unwrap();
        for id in 1..=2 {
            insert_generation_row(&connection, "project", id, id == 1, &format!("r{id}"));
        }
        connection
            .execute_batch(
                "CREATE TRIGGER reject_prune BEFORE DELETE ON wiki_generations
                 BEGIN SELECT RAISE(ABORT,'forced prune failure'); END;",
            )
            .unwrap();
        assert!(publish_generation(&mut connection, "project", &generation("r3", "# r3")).is_err());
        let active: String = connection
            .query_row(
                "SELECT payload FROM wiki_generations WHERE project_id='project' AND active=1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(active.contains("# r1"));
        assert_eq!(
            connection
                .query_row(
                    "SELECT count(*) FROM wiki_generations WHERE project_id='project'",
                    [],
                    |row| row.get::<_, i64>(0)
                )
                .unwrap(),
            2
        );
        assert_eq!(
            architecture_revisions(&connection, "project"),
            vec![
                "local:r1:generation:1".to_string(),
                "local:r2:generation:2".to_string(),
            ]
        );
    }
}
