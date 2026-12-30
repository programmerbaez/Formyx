//! GitHub REST API, read-only, session credentials, no remote writes.
use crate::{
    database::Database,
    domain,
    errors::{AppError, AppResult},
};
use reqwest::blocking::Client;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::Read,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const DEFAULT_CLIENT_ID: &str = "Iv23lincGUt8C6F0BAJY";
const fn resolve_client_id(configured: Option<&'static str>) -> &'static str {
    match configured {
        Some(value) if value.len() > 0 => value,
        Some(_) | None => DEFAULT_CLIENT_ID,
    }
}
const CLIENT_ID: &str = resolve_client_id(option_env!("DEVFLOW_GITHUB_CLIENT_ID"));
const OAUTH_KEY: &str = "github.oauth.session";
const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

#[derive(Clone)]
struct Credentials {
    access_token: String,
    refresh_token: Option<String>,
    expires_at: Option<u64>,
    refresh_expires_at: Option<u64>,
    login: String,
    avatar: String,
}

#[derive(Default)]
pub struct Session {
    credentials: Mutex<Option<Credentials>>,
    refresh_lock: Mutex<()>,
    persistence_pending: AtomicBool,
    remember: Mutex<bool>,
    device: Mutex<Option<Arc<AtomicBool>>>,
    device_code: Mutex<Option<String>>,
    device_expires_at: Mutex<Option<Instant>>,
    polling: AtomicBool,
    syncs: Mutex<HashMap<String, Arc<AtomicBool>>>,
    sync_all_running: AtomicBool,
    cancel_sync_all: AtomicBool,
}

struct SyncGuard<'a> {
    session: &'a Session,
    project: String,
    cancel: Arc<AtomicBool>,
}
impl SyncGuard<'_> {
    fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }
}

impl Drop for SyncGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut syncs) = self.session.syncs.lock() {
            if syncs
                .get(&self.project)
                .is_some_and(|v| Arc::ptr_eq(v, &self.cancel))
            {
                syncs.remove(&self.project);
            }
        }
    }
}

impl Session {
    fn begin_sync_all(&self) -> AppResult<SyncAllGuard<'_>> {
        self.sync_all_running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| err("Ya hay una sincronización global en curso."))?;
        let syncs = match self.syncs.lock() {
            Ok(syncs) => syncs,
            Err(_) => {
                self.sync_all_running.store(false, Ordering::SeqCst);
                return Err(err("Sesión no disponible."));
            }
        };
        if !syncs.is_empty() {
            self.sync_all_running.store(false, Ordering::SeqCst);
            return Err(err("Ya hay una sincronización en curso."));
        }
        drop(syncs);
        self.cancel_sync_all.store(false, Ordering::SeqCst);
        Ok(SyncAllGuard { session: self })
    }

    fn begin_sync(&self, project: &str) -> AppResult<SyncGuard<'_>> {
        let mut syncs = self
            .syncs
            .lock()
            .map_err(|_| err("Sesión no disponible."))?;
        if self.sync_all_running.load(Ordering::SeqCst) || !syncs.is_empty() {
            return Err(err("Ya hay una sincronización en curso."));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        syncs.insert(project.to_owned(), cancel.clone());
        Ok(SyncGuard {
            session: self,
            project: project.to_owned(),
            cancel,
        })
    }

    fn begin_sync_in_batch(&self, project: &str) -> AppResult<SyncGuard<'_>> {
        let mut syncs = self
            .syncs
            .lock()
            .map_err(|_| err("Sesión no disponible."))?;
        if !self.sync_all_running.load(Ordering::SeqCst) || !syncs.is_empty() {
            return Err(err("Ya hay otra sincronización en curso."));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        syncs.insert(project.to_owned(), cancel.clone());
        Ok(SyncGuard {
            session: self,
            project: project.to_owned(),
            cancel,
        })
    }

    fn credentials(&self) -> AppResult<Option<Credentials>> {
        let value = self
            .credentials
            .lock()
            .map_err(|_| err("Sesión no disponible."))?
            .clone();
        if let Some(c) = value {
            return Ok(Some(c));
        }
        Ok(None)
    }
    fn set(&self, token: Option<String>) -> AppResult<()> {
        let mut guard = self
            .credentials
            .lock()
            .map_err(|_| err("Sesión no disponible."))?;
        *guard = token.map(|access_token| Credentials {
            access_token,
            refresh_token: None,
            expires_at: None,
            refresh_expires_at: None,
            login: String::new(),
            avatar: String::new(),
        });
        Ok(())
    }

    pub(crate) fn login(&self) -> AppResult<Option<String>> {
        Ok(self.credentials()?.and_then(|c| {
            let login = c.login.trim().to_owned();
            (!login.is_empty()).then_some(login)
        }))
    }

    pub(crate) fn token(&self) -> AppResult<Option<String>> {
        let _refresh_guard = self
            .refresh_lock
            .lock()
            .map_err(|_| err("Sesión no disponible."))?;
        if let Some(mut c) = self.credentials()? {
            let expired = is_expiring(c.expires_at, 60);
            if expired {
                refresh_credentials(&mut c)?;
            }
            if expired || self.persistence_pending.load(Ordering::SeqCst) {
                let remember = *self
                    .remember
                    .lock()
                    .map_err(|_| err("Sesión no disponible."))?;
                self.save(c.clone(), remember)?;
            }
            return Ok(Some(c.access_token));
        }
        let Some(saved) = Self::read_saved()? else {
            return Ok(None);
        };
        let mut creds = Credentials::from(saved);
        if is_expiring(creds.expires_at, 60) {
            refresh_credentials(&mut creds)?;
        }
        self.save(creds.clone(), true)?;
        Ok(Some(creds.access_token))
    }

    fn read_saved() -> AppResult<Option<StoredCredentials>> {
        let entry = keyring::Entry::new("com.andresbaez.devflow", OAUTH_KEY)
            .map_err(|_| AppError::new("secure_store", "No se pudo acceder al almacén seguro."))?;
        match entry.get_password() {
            Ok(value) => serde_json::from_str(&value)
                .map(Some)
                .map_err(|_| AppError::new("secure_store", "La sesión guardada no es válida.")),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(AppError::new(
                "secure_store",
                "No se pudo leer el almacén seguro.",
            )),
        }
    }

    fn restore(&self) -> AppResult<Value> {
        let _guard = self
            .refresh_lock
            .lock()
            .map_err(|_| err("Sesión no disponible."))?;
        let (mut creds, remember) = if let Some(creds) = self.credentials()? {
            let remember = *self
                .remember
                .lock()
                .map_err(|_| err("Sesión no disponible."))?;
            (creds, remember)
        } else {
            let Some(saved) = Self::read_saved()? else {
                return Ok(Value::Null);
            };
            (Credentials::from(saved), true)
        };
        let mut refreshed = false;
        if is_expiring(creds.expires_at, 60) {
            refresh_credentials(&mut creds)?;
            // Persist rotated credentials before any further network request.
            self.save(creds.clone(), remember)?;
            refreshed = true;
        }
        if self.persistence_pending.load(Ordering::SeqCst) {
            self.save(creds.clone(), remember)?;
        }
        let client = client()?;
        let user = match get(&client, "/user", Some(&creds.access_token)) {
            Err(error)
                if error.code == "auth_required" && !refreshed && creds.refresh_token.is_some() =>
            {
                refresh_credentials(&mut creds)?;
                self.save(creds.clone(), remember)?;
                get(&client, "/user", Some(&creds.access_token))?
            }
            result => result?,
        };
        creds.login = string(&user, "login");
        creds.avatar = string(&user, "avatar_url");
        self.save(creds.clone(), remember)?;
        Ok(json!({"login": creds.login, "avatar": creds.avatar}))
    }

    fn delete_saved() -> AppResult<()> {
        let entry = keyring::Entry::new("com.andresbaez.devflow", OAUTH_KEY)
            .map_err(|_| AppError::new("secure_store", "No se pudo acceder al almacén seguro."))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(AppError::new(
                "secure_store",
                "No se pudo borrar la sesión guardada.",
            )),
        }
    }

    fn save(&self, c: Credentials, remember: bool) -> AppResult<()> {
        // A rotation may have invalidated the old refresh token. Retain the new
        // credentials in memory even if the secure store fails; retry persistence.
        *self
            .credentials
            .lock()
            .map_err(|_| err("Sesión no disponible."))? = Some(c.clone());
        *self
            .remember
            .lock()
            .map_err(|_| err("Sesión no disponible."))? = remember;
        self.persistence_pending.store(true, Ordering::SeqCst);
        if remember {
            let entry = keyring::Entry::new("com.andresbaez.devflow", OAUTH_KEY).map_err(|_| {
                AppError::new("secure_store", "No se pudo acceder al almacén seguro.")
            })?;
            let serialized = serde_json::to_string(&StoredCredentials::from(&c)).map_err(|_| {
                AppError::new("secure_store", "No se pudo preparar la sesión segura.")
            })?;
            entry.set_password(&serialized).map_err(|_| {
                AppError::new(
                    "secure_store",
                    "No se pudo guardar la sesión en el almacén seguro.",
                )
            })?;
        } else {
            Self::delete_saved()?;
        }
        self.persistence_pending.store(false, Ordering::SeqCst);
        Ok(())
    }
}

struct SyncAllGuard<'a> {
    session: &'a Session,
}

impl Drop for SyncAllGuard<'_> {
    fn drop(&mut self) {
        self.session.sync_all_running.store(false, Ordering::SeqCst);
        self.session.cancel_sync_all.store(false, Ordering::SeqCst);
    }
}

fn check_cancel(cancel: &AtomicBool) -> AppResult<()> {
    if cancel.load(Ordering::SeqCst) {
        Err(err("Sincronización cancelada."))
    } else {
        Ok(())
    }
}

fn refresh_credentials(c: &mut Credentials) -> AppResult<()> {
    let Some(refresh) = c.refresh_token.as_deref() else {
        return Err(AppError::new(
            "auth_required",
            "La sesión expiró; vuelve a autorizar GitHub.",
        ));
    };
    if is_expiring(c.refresh_expires_at, 0) {
        return Err(AppError::new(
            "auth_required",
            "La sesión expiró; vuelve a autorizar GitHub.",
        ));
    }
    let response = oauth_client()?
        .post("https://github.com/login/oauth/access_token")
        .header("Accept", "application/json")
        .form(&[
            ("client_id", CLIENT_ID),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh),
        ])
        .send()
        .map_err(|_| {
            AppError::new(
                "offline",
                "No se pudo contactar a GitHub para renovar la sesión.",
            )
        })?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "auth_required",
            "La sesión no pudo renovarse; vuelve a autorizar GitHub.",
        ));
    }
    let value: OAuthResponse = response
        .json()
        .map_err(|_| err("Respuesta de renovación inesperada."))?;
    apply_refresh_response(c, value)
}

fn apply_refresh_response(c: &mut Credentials, value: OAuthResponse) -> AppResult<()> {
    if value.error.is_some() {
        return Err(AppError::new(
            "auth_required",
            "La sesión no pudo renovarse; vuelve a autorizar GitHub.",
        ));
    }
    let access = value
        .access_token
        .filter(|token| !token.is_empty())
        .ok_or_else(|| {
            AppError::new(
                "auth_required",
                "La sesión expiró; vuelve a autorizar GitHub.",
            )
        })?;
    let refresh = value
        .refresh_token
        .filter(|token| !token.is_empty())
        .ok_or_else(|| err("GitHub no renovó la sesión; vuelve a autorizar."))?;
    let expires_in = value
        .expires_in
        .filter(|seconds| *seconds > 0)
        .ok_or_else(|| err("GitHub devolvió una expiración no válida; vuelve a autorizar."))?;
    let refresh_expires_in = value
        .refresh_token_expires_in
        .filter(|seconds| *seconds > 0)
        .ok_or_else(|| err("GitHub devolvió una renovación no válida; vuelve a autorizar."))?;
    c.access_token = access;
    c.refresh_token = Some(refresh);
    c.expires_at = Some(unix_now().saturating_add(expires_in));
    c.refresh_expires_at = Some(unix_now().saturating_add(refresh_expires_in));
    Ok(())
}

fn next_poll_interval(current: u64, server_interval: Option<u64>) -> u64 {
    let minimum = current.saturating_add(5);
    server_interval.unwrap_or(minimum).max(minimum)
}

#[derive(serde::Serialize, serde::Deserialize)]
struct StoredCredentials {
    access_token: String,
    refresh_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    expires_in: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    refresh_expires_in: Option<u64>,
    #[serde(default)]
    expires_at: Option<u64>,
    #[serde(default)]
    refresh_expires_at: Option<u64>,
    login: String,
    avatar: String,
}

impl From<StoredCredentials> for Credentials {
    fn from(saved: StoredCredentials) -> Self {
        Self {
            access_token: saved.access_token,
            refresh_token: saved.refresh_token,
            expires_at: saved.expires_at.or_else(|| saved.expires_in.map(|_| 0)),
            refresh_expires_at: saved.refresh_expires_at,
            login: saved.login,
            avatar: saved.avatar,
        }
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn is_expiring(expiry: Option<u64>, within_seconds: u64) -> bool {
    expiry.is_some_and(|timestamp| timestamp <= unix_now().saturating_add(within_seconds))
}

impl From<&Credentials> for StoredCredentials {
    fn from(c: &Credentials) -> Self {
        Self {
            access_token: c.access_token.clone(),
            refresh_token: c.refresh_token.clone(),
            expires_in: None,
            refresh_expires_in: None,
            expires_at: c.expires_at,
            refresh_expires_at: c.refresh_expires_at,
            login: c.login.clone(),
            avatar: c.avatar.clone(),
        }
    }
}

#[derive(serde::Deserialize)]
struct OAuthResponse {
    access_token: Option<String>,
    refresh_token: Option<String>,
    expires_in: Option<u64>,
    refresh_token_expires_in: Option<u64>,
    interval: Option<u64>,
    error: Option<String>,
}

#[derive(serde::Deserialize)]
struct DeviceCodeResponse {
    device_code: String,
    user_code: String,
    verification_uri: String,
    expires_in: u64,
    interval: u64,
}

fn oauth_client() -> AppResult<Client> {
    Client::builder()
        .timeout(Duration::from_secs(10))
        .connect_timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("Formyx/1.0")
        .build()
        .map_err(|_| err("No se pudo preparar la conexión."))
}

fn err(message: &str) -> AppError {
    AppError::new("github", message)
}

fn valid_segment(x: &str) -> bool {
    !x.is_empty()
        && x.len() <= 100
        && x != "."
        && x != ".."
        && x.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
}

pub fn parse_repo(input: &str) -> AppResult<(String, String)> {
    let s = input.trim();
    let s = s
        .strip_prefix("https://github.com/")
        .or_else(|| s.strip_prefix("git@github.com:"))
        .or_else(|| s.strip_prefix("ssh://git@github.com/"))
        .unwrap_or(s);
    let s = s
        .trim_end_matches('/')
        .strip_suffix(".git")
        .unwrap_or(s.trim_end_matches('/'));
    let mut p = s.split('/');
    let a = p.next().unwrap_or("");
    let b = p.next().unwrap_or("");
    if p.next().is_some() || !valid_segment(a) || !valid_segment(b) {
        return Err(err("Usa una URL de github.com o propietario/repositorio."));
    }
    Ok((a.to_owned(), b.to_owned()))
}

pub fn parse_commit_url(input: &str) -> AppResult<(String, String, String)> {
    let s = input.trim();
    let rest = s
        .strip_prefix("https://github.com/")
        .ok_or_else(|| err("Usa una URL válida de commit en https://github.com/.../commit/..."))?;
    let rest = rest
        .split(['?', '#'])
        .next()
        .unwrap_or(rest)
        .trim_end_matches('/');
    let mut parts = rest.split('/');
    let owner = parts.next().unwrap_or("");
    let repo = parts.next().unwrap_or("");
    let kind = parts.next().unwrap_or("");
    let sha = parts.next().unwrap_or("");
    if parts.next().is_some()
        || !valid_segment(owner)
        || !valid_segment(repo)
        || kind != "commit"
        || !(7..=40).contains(&sha.len())
        || !sha.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(err("URL de commit de GitHub no válida."));
    }
    Ok((owner.to_owned(), repo.to_owned(), sha.to_ascii_lowercase()))
}

fn client() -> AppResult<Client> {
    Client::builder()
        .timeout(Duration::from_secs(25))
        .connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("Formyx/1.0")
        .build()
        .map_err(|_| err("No se pudo preparar la conexión."))
}

#[derive(Debug)]
struct FetchResponse {
    etag: Option<String>,
    rate_remaining: Option<i64>,
    body: Option<Value>,
    has_next: Option<bool>,
}
const MAX_RETRIES: usize = 2;
const MAX_RETRY_WAIT: Duration = Duration::from_secs(3600);
const MAX_CATEGORY_PAGES: u32 = 100;

fn parse_link_next(value: Option<&str>) -> Option<bool> {
    let value = value.filter(|v| !v.trim().is_empty())?;
    Some(value.split(',').any(|part| {
        let lower = part.to_ascii_lowercase();
        lower.contains("rel=\"next\"") || lower.contains("rel=next")
    }))
}

fn response_error(status: u16, rate_remaining: Option<i64>, has_retry_after: bool) -> AppError {
    match status {
        401 => AppError::new("auth_required", "Credenciales inválidas o vencidas."),
        403 if rate_remaining == Some(0) || has_retry_after => {
            AppError::new("rate_limit", "Límite de API alcanzado.")
        }
        403 => AppError::new("permission", "Permiso insuficiente."),
        429 => AppError::new("rate_limit", "Límite de API alcanzado."),
        404 => AppError::new("remote_unavailable", "Recurso no encontrado o sin acceso."),
        _ => AppError::new("github", "GitHub devolvió un error."),
    }
}

fn retry_delay(
    status: u16,
    retry_after: Option<Duration>,
    reset: Option<SystemTime>,
    rate_remaining: Option<i64>,
    attempt: usize,
) -> Option<Duration> {
    let limited =
        status == 429 || (status == 403 && (retry_after.is_some() || rate_remaining == Some(0)));
    if !(status >= 500 || limited) || attempt >= MAX_RETRIES {
        return None;
    }
    Some(
        retry_after
            .or_else(|| {
                (rate_remaining == Some(0))
                    .then(|| reset.map(|t| t.duration_since(SystemTime::now()).unwrap_or_default()))
                    .flatten()
            })
            .unwrap_or_else(|| Duration::from_secs(1_u64 << attempt.min(5)))
            .min(MAX_RETRY_WAIT),
    )
}
fn parse_retry_after(value: Option<&str>) -> Option<Duration> {
    value
        .and_then(|s| s.parse::<u64>().ok())
        .map(Duration::from_secs)
}
fn parse_rate_reset(value: Option<&str>) -> Option<SystemTime> {
    value
        .and_then(|s| s.parse::<u64>().ok())
        .map(|s| UNIX_EPOCH + Duration::from_secs(s))
}
fn wait_retry(delay: Duration, cancel: Option<&AtomicBool>) -> AppResult<()> {
    let end = Instant::now() + delay;
    while Instant::now() < end {
        if cancel.is_some_and(|flag| flag.load(Ordering::SeqCst)) {
            return Err(err("Sincronización cancelada."));
        }
        std::thread::sleep((end - Instant::now()).min(Duration::from_millis(100)));
    }
    Ok(())
}

fn get_conditional(
    client: &Client,
    path: &str,
    token: Option<&str>,
    etag: Option<&str>,
) -> AppResult<FetchResponse> {
    get_conditional_retry(client, path, token, etag, None)
}

fn get_conditional_retry(
    client: &Client,
    path: &str,
    token: Option<&str>,
    etag: Option<&str>,
    cancel: Option<&AtomicBool>,
) -> AppResult<FetchResponse> {
    for attempt in 0..=MAX_RETRIES {
        if cancel.is_some_and(|flag| flag.load(Ordering::SeqCst)) {
            return Err(err("Sincronización cancelada."));
        }
        let mut req = client
            .get(format!("https://api.github.com{path}"))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(t) = token {
            req = req.bearer_auth(t);
        }
        if let Some(tag) = etag.filter(|s| !s.is_empty()) {
            req = req.header("If-None-Match", tag);
        }
        let resp = match req.send() {
            Ok(resp) => resp,
            Err(_) if attempt < MAX_RETRIES => {
                wait_retry(retry_delay(500, None, None, None, attempt).unwrap(), cancel)?;
                continue;
            }
            Err(_) => {
                return Err(AppError::new(
                    "offline",
                    "No fue posible contactar a GitHub.",
                ))
            }
        };
        let status = resp.status().as_u16();
        let retry_after = parse_retry_after(
            resp.headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok()),
        );
        let rate_reset = parse_rate_reset(
            resp.headers()
                .get("x-ratelimit-reset")
                .and_then(|v| v.to_str().ok()),
        );
        let next_etag = resp
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_owned());
        let rate_remaining = resp
            .headers()
            .get("x-ratelimit-remaining")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<i64>().ok());
        let has_next = parse_link_next(resp.headers().get("link").and_then(|v| v.to_str().ok()));

        if let Some(delay) = retry_delay(status, retry_after, rate_reset, rate_remaining, attempt) {
            wait_retry(delay, cancel)?;
            continue;
        }
        if status == 304 {
            return Ok(FetchResponse {
                etag: next_etag.or_else(|| etag.map(|s| s.to_owned())),
                rate_remaining,
                body: None,
                has_next,
            });
        }
        if status != 200 {
            return Err(response_error(
                status,
                rate_remaining,
                retry_after.is_some(),
            ));
        }
        let mut bytes = Vec::new();
        resp.take(20_000_001)
            .read_to_end(&mut bytes)
            .map_err(|_| err("Respuesta incompleta."))?;
        if bytes.len() > 20_000_000 {
            return Err(err("Respuesta demasiado grande."));
        }
        let body: Value =
            serde_json::from_slice(&bytes).map_err(|_| err("Respuesta JSON inválida."))?;
        return Ok(FetchResponse {
            etag: next_etag,
            rate_remaining,
            body: Some(body),
            has_next,
        });
    }
    unreachable!("retry attempts are bounded")
}

// Metadata checks are deliberately bounded and do not perform long rate-limit retries.
fn metadata_once(url: reqwest::Url, token: Option<&str>) -> AppResult<Value> {
    let c = client()?;
    let mut request = c
        .get(url)
        .header("User-Agent", "Formyx")
        .header("Accept", "application/vnd.github+json");
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    let response = request
        .send()
        .map_err(|_| AppError::new("offline", "GitHub no está disponible."))?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "github_metadata",
            "No se pudo verificar la metadata de GitHub.",
        ));
    }
    let mut bytes = Vec::new();
    response.take(1_048_577).read_to_end(&mut bytes)?;
    if bytes.len() > 1_048_576 {
        return Err(err("Metadata demasiado grande."));
    }
    serde_json::from_slice(&bytes).map_err(|_| err("Metadata inválida."))
}

pub(crate) fn wiki_current_revision(repository_id: i64, token: Option<&str>) -> AppResult<String> {
    if repository_id <= 0 {
        return Err(err("ID de repositorio inválido."));
    }
    let url = reqwest::Url::parse(&format!(
        "https://api.github.com/repositories/{repository_id}"
    ))
    .map_err(|_| err("URL no válida."))?;
    let repo = metadata_once(url, token)?;
    if repo["id"].as_i64() != Some(repository_id) {
        return Err(err("Identidad remota no válida."));
    }
    let (owner, name) = parse_repo(repo["full_name"].as_str().unwrap_or(""))?;
    let branch = repo["default_branch"]
        .as_str()
        .filter(|b| !b.is_empty())
        .ok_or_else(|| err("Rama predeterminada desconocida."))?;
    let mut commits = reqwest::Url::parse(&format!(
        "https://api.github.com/repos/{owner}/{name}/commits"
    ))
    .map_err(|_| err("URL no válida."))?;
    commits
        .query_pairs_mut()
        .append_pair("sha", branch)
        .append_pair("per_page", "1");
    let value = metadata_once(commits, token)?;
    value[0]["sha"]
        .as_str()
        .filter(|s| valid_sha(s))
        .map(str::to_owned)
        .ok_or_else(|| err("SHA desconocido."))
}

pub(crate) fn verify_public_repository(
    full_name: &str,
    expected_id: Option<i64>,
) -> AppResult<i64> {
    let (owner, name) = parse_repo(full_name)?;
    let url = reqwest::Url::parse(&format!("https://api.github.com/repos/{owner}/{name}"))
        .map_err(|_| err("URL no válida."))?;
    let meta = metadata_once(url, None)?;
    let id = meta["id"]
        .as_i64()
        .filter(|id| *id > 0)
        .ok_or_else(|| err("Identidad de repositorio no verificada."))?;
    if meta["private"].as_bool() != Some(false)
        || meta["visibility"].as_str() != Some("public")
        || !meta["full_name"]
            .as_str()
            .is_some_and(|name| name.eq_ignore_ascii_case(full_name))
        || expected_id.is_some_and(|expected| expected != id)
    {
        return Err(err(
            "No se pudo verificar que el repositorio vinculado siga siendo público.",
        ));
    }
    Ok(id)
}

fn get(client: &Client, path: &str, token: Option<&str>) -> AppResult<Value> {
    get_conditional(client, path, token, None)?
        .body
        .ok_or_else(|| err("Respuesta vacía inesperada."))
}

pub(crate) fn api_get(token: &str, path: &str) -> AppResult<Value> {
    get(&client()?, path, Some(token))
}

async fn background<T: Send + 'static>(
    f: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| err("La operación se interrumpió."))?
}

fn string(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_owned()
}

pub(crate) struct WikiSourceSnapshot {
    pub(crate) revision: String,
    pub(crate) files: Vec<WikiSourceFile>,
    pub(crate) limitations: Vec<String>,
}

pub(crate) struct WikiSourceFile {
    pub(crate) path: String,
    pub(crate) text: String,
}

pub(crate) async fn wiki_source_snapshot(
    token: String,
    repository_id: i64,
    max_files: usize,
    max_bytes: usize,
    cancel: Arc<AtomicBool>,
) -> AppResult<WikiSourceSnapshot> {
    if repository_id <= 0 || max_files == 0 || max_bytes == 0 {
        return Err(err("Límites o ID de repositorio no válidos."));
    }
    background(move || {
        let c = client()?;
        let cancelled = || check_cancel(&cancel);
        cancelled()?;
        let repo = get(&c, &format!("/repositories/{repository_id}"), Some(&token))?;
        if repo["id"].as_i64() != Some(repository_id) {
            return Err(err("Identidad del repositorio inesperada."));
        }
        let full = repo["full_name"]
            .as_str()
            .ok_or_else(|| err("Metadata incompleta."))?;
        let (owner, name) = parse_repo(full)?;
        let branch = repo["default_branch"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| err("Rama predeterminada no disponible."))?;
        cancelled()?;
        let mut commit_url = reqwest::Url::parse(&format!(
            "https://api.github.com/repos/{owner}/{name}/commits"
        ))
        .map_err(|_| err("URL no válida."))?;
        commit_url
            .query_pairs_mut()
            .append_pair("sha", branch)
            .append_pair("per_page", "1");
        let commits = metadata_once(commit_url, Some(&token))?;
        let commit = &commits[0];
        let revision = commit["sha"]
            .as_str()
            .filter(|s| valid_sha(s))
            .ok_or_else(|| err("SHA de commit no válido."))?
            .to_owned();
        let tree_sha = commit["commit"]["tree"]["sha"]
            .as_str()
            .filter(|s| valid_sha(s))
            .ok_or_else(|| err("Árbol de commit no válido."))?
            .to_owned();
        cancelled()?;
        let tree = get(
            &c,
            &format!("/repos/{owner}/{name}/git/trees/{tree_sha}?recursive=1"),
            Some(&token),
        )?;
        if tree["truncated"].as_bool() != Some(false) {
            return Err(err("Árbol remoto truncado o incompleto."));
        }
        let entries = tree["tree"]
            .as_array()
            .ok_or_else(|| err("Árbol remoto no válido."))?;
        let mut files = Vec::new();
        let mut used = 0usize;
        let mut limitations = Vec::new();
        for entry in entries {
            if files.len() >= max_files {
                limitations.push("Se alcanzó el límite de archivos.".into());
                break;
            }
            if entry["type"].as_str() != Some("blob") {
                continue;
            }
            let path = match entry["path"].as_str() {
                Some(p) if wiki_source_path_allowed(p) => p.to_owned(),
                _ => continue,
            };
            let size = match entry["size"].as_u64().and_then(|n| usize::try_from(n).ok()) {
                Some(n) if n <= max_bytes.saturating_sub(used) => n,
                _ => {
                    limitations.push(format!("Omitido por tamaño: {path}"));
                    continue;
                }
            };
            let sha = match entry["sha"].as_str().filter(|s| valid_sha(s)) {
                Some(s) => s.to_owned(),
                None => return Err(err("Blob remoto no válido.")),
            };
            cancelled()?;
            let blob = get(
                &c,
                &format!("/repos/{owner}/{name}/git/blobs/{sha}"),
                Some(&token),
            )?;
            if blob["size"].as_u64() != Some(size as u64)
                || blob["encoding"].as_str() != Some("base64")
            {
                limitations.push(format!("Omitido por respuesta inesperada: {path}"));
                continue;
            }
            let encoded = blob["content"]
                .as_str()
                .ok_or_else(|| err("Contenido remoto no válido."))?;
            let bytes = decode_base64(encoded).map_err(|_| err("Contenido remoto no válido."))?;
            if bytes.len() != size {
                limitations.push(format!("Omitido por tamaño inesperado: {path}"));
                continue;
            }
            if let Ok(text) = String::from_utf8(bytes) {
                used += size;
                files.push(WikiSourceFile { path, text });
            } else {
                limitations.push(format!("Omitido por contenido binario: {path}"));
            }
        }
        Ok(WikiSourceSnapshot {
            revision,
            files,
            limitations,
        })
    })
    .await
}

fn valid_sha(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn decode_base64(s: &str) -> AppResult<Vec<u8>> {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::with_capacity(s.len().saturating_mul(3) / 4);
    let mut acc = 0u32;
    let mut bits = 0;
    for b in s.bytes().filter(|b| !b.is_ascii_whitespace()) {
        if b == b'=' {
            break;
        }
        let value = TABLE
            .iter()
            .position(|v| *v == b)
            .ok_or_else(|| err("Contenido remoto no válido."))? as u32;
        acc = (acc << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Ok(out)
}

fn wiki_source_path_allowed(path: &str) -> bool {
    if path.is_empty() || path.starts_with('/') || path.split('/').any(|p| p == ".." || p == ".") {
        return false;
    }
    let lower = path.to_ascii_lowercase();
    let name = lower.rsplit('/').next().unwrap_or("");
    if [
        ".env",
        ".npmrc",
        ".pypirc",
        ".netrc",
        "id_rsa",
        "id_ed25519",
        "credentials",
        "secrets",
    ]
    .iter()
    .any(|s| name == *s || name.starts_with(&format!("{s}.")))
    {
        return false;
    }
    !lower.split('/').any(|p| {
        matches!(
            p,
            ".git" | "node_modules" | "vendor" | "target" | "dist" | "build" | "__pycache__"
        )
    })
}

pub struct CommitRecord {
    pub repo_full_name: String,
    pub sha: String,
    pub branch: String,
    pub message: String,
    pub description: String,
    pub author_name: String,
    pub author_email: String,
    pub author_login: String,
    pub author_avatar: String,
    pub committed_at: String,
    pub url: String,
    pub files_json: Option<String>,
    pub additions: Option<i64>,
    pub deletions: Option<i64>,
}

pub fn upsert_commit_row(
    conn: &rusqlite::Connection,
    project_id: &str,
    rec: &CommitRecord,
) -> AppResult<String> {
    domain::id(project_id)?;
    let repo_norm = rec.repo_full_name.to_ascii_lowercase();
    let sha_norm = rec.sha.to_ascii_lowercase();
    let short_sha: String = sha_norm.chars().take(7).collect();
    let id = domain::new_id();
    conn.execute(
        "INSERT INTO github_commits(id,project_id,repo_full_name,sha,short_sha,branch,message,description,author_name,author_email,author_login,author_avatar,committed_at,url,files_json,additions,deletions)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)
         ON CONFLICT(project_id,repo_full_name,sha) DO UPDATE SET
           branch=CASE WHEN excluded.branch!='' THEN excluded.branch ELSE github_commits.branch END,
           message=excluded.message,
           description=CASE WHEN excluded.description!='' THEN excluded.description ELSE github_commits.description END,
           author_name=excluded.author_name,
           author_email=excluded.author_email,
           author_login=CASE WHEN excluded.author_login!='' THEN excluded.author_login ELSE github_commits.author_login END,
           author_avatar=CASE WHEN excluded.author_avatar!='' THEN excluded.author_avatar ELSE github_commits.author_avatar END,
           committed_at=excluded.committed_at,
           url=excluded.url,
           files_json=coalesce(excluded.files_json, github_commits.files_json),
           additions=coalesce(excluded.additions, github_commits.additions),
           deletions=coalesce(excluded.deletions, github_commits.deletions)",
        params![
            id,
            project_id,
            repo_norm,
            sha_norm,
            short_sha,
            rec.branch,
            rec.message,
            rec.description,
            rec.author_name,
            rec.author_email,
            rec.author_login,
            rec.author_avatar,
            rec.committed_at,
            rec.url,
            rec.files_json,
            rec.additions,
            rec.deletions
        ],
    )?;
    let persisted_id: String = conn.query_row(
        "SELECT id FROM github_commits WHERE project_id=?1 AND repo_full_name=?2 AND sha=?3",
        params![project_id, repo_norm, sha_norm],
        |r| r.get(0),
    )?;
    Ok(persisted_id)
}

fn parse_commit_value(
    v: &Value,
    repo_full_name: &str,
    branch: &str,
    include_files: bool,
) -> Option<CommitRecord> {
    let sha = v["sha"].as_str()?.trim().to_ascii_lowercase();
    if sha.len() < 7 {
        return None;
    }
    let full_msg = v["commit"]["message"]
        .as_str()
        .unwrap_or("Commit")
        .to_owned();
    let mut lines = full_msg.lines();
    let subject = lines
        .next()
        .unwrap_or("Commit")
        .chars()
        .take(240)
        .collect::<String>();
    let rest = lines
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .chars()
        .take(50_000)
        .collect::<String>();
    let author_name = v["commit"]["author"]["name"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(120)
        .collect::<String>();
    let author_email = v["commit"]["author"]["email"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(200)
        .collect::<String>();
    let committed_at = v["commit"]["author"]["date"]
        .as_str()
        .or_else(|| v["commit"]["committer"]["date"].as_str())
        .unwrap_or("")
        .to_owned();
    let author_login = v["author"]["login"].as_str().unwrap_or("").to_owned();
    let author_avatar = v["author"]["avatar_url"]
        .as_str()
        .filter(|u| u.starts_with("https://"))
        .unwrap_or("")
        .to_owned();
    let html_url = v["html_url"].as_str().unwrap_or("").to_owned();
    let url = if html_url.starts_with("https://github.com/") {
        html_url
    } else {
        format!("https://github.com/{repo_full_name}/commit/{sha}")
    };

    let (files_json, additions, deletions) = if include_files {
        let files = v["files"].as_array().map(|arr| {
            arr.iter()
                .take(250)
                .map(|f| {
                    json!({
                        "filename": f["filename"].as_str().unwrap_or(""),
                        "status": f["status"].as_str().unwrap_or("modified"),
                        "additions": f["additions"].as_i64().unwrap_or(0),
                        "deletions": f["deletions"].as_i64().unwrap_or(0),
                    })
                })
                .collect::<Vec<_>>()
        });
        (
            files.map(|f| json!(f).to_string()),
            v["stats"]["additions"].as_i64(),
            v["stats"]["deletions"].as_i64(),
        )
    } else {
        (None, None, None)
    };

    Some(CommitRecord {
        repo_full_name: repo_full_name.to_ascii_lowercase(),
        sha,
        branch: branch.to_owned(),
        message: subject,
        description: rest,
        author_name,
        author_email,
        author_login,
        author_avatar,
        committed_at,
        url,
        files_json,
        additions,
        deletions,
    })
}

fn upsert_sync_state(
    conn: &rusqlite::Connection,
    project_id: &str,
    resource_key: &str,
    etag: Option<&str>,
    status: &str,
    error_msg: Option<&str>,
) -> AppResult<()> {
    conn.execute(
        "INSERT INTO github_sync_state(id,project_id,resource_key,etag,last_synced_at,last_status,last_error)
         VALUES (?1,?2,?3,?4,strftime('%Y-%m-%dT%H:%M:%fZ','now'),?5,?6)
         ON CONFLICT(project_id,resource_key) DO UPDATE SET
           etag=coalesce(excluded.etag, github_sync_state.etag),
           last_synced_at=CASE WHEN excluded.last_status IN ('ok','not_modified') THEN excluded.last_synced_at ELSE github_sync_state.last_synced_at END,
           last_status=excluded.last_status,
           last_error=excluded.last_error",
        params![
            domain::new_id(),
            project_id,
            resource_key,
            etag,
            status,
            error_msg
        ],
    )?;
    Ok(())
}

fn sync_error_status(code: &str) -> &'static str {
    match code {
        "offline" => "offline",
        "auth_required" => "auth_required",
        _ => "error",
    }
}

fn record_project_sync_status(
    db: &Database,
    project: &str,
    status: &str,
    error: Option<&str>,
) -> AppResult<()> {
    db.with_connection(|c| upsert_sync_state(c, project, "sync", None, status, error))
}

fn sync_result_status(result: &Value) -> &'static str {
    let partial = result["partial"]
        .as_array()
        .is_some_and(|items| !items.is_empty())
        || result["categories"]["partial"]
            .as_array()
            .is_some_and(|items| !items.is_empty());
    if partial {
        "partial"
    } else if result["count"].as_u64().unwrap_or_default() > 0
        || result["categories"]["count"].as_u64().unwrap_or_default() > 0
    {
        "changes_available"
    } else {
        "ok"
    }
}

#[tauri::command]
pub async fn github_connect(session: tauri::State<'_, Session>, token: String) -> AppResult<Value> {
    let token = token.trim().to_owned();
    if token.len() < 10 || token.len() > 1024 || !token.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(err("Token inválido."));
    }
    let t = token.clone();
    let user = background(move || get(&client()?, "/user", Some(&t))).await?;
    {
        let _guard = session
            .refresh_lock
            .lock()
            .map_err(|_| err("Sesión no disponible."))?;
        session.save(
            Credentials {
                access_token: token,
                refresh_token: None,
                expires_at: None,
                refresh_expires_at: None,
                login: string(&user, "login"),
                avatar: string(&user, "avatar_url"),
            },
            false,
        )?;
    }
    Ok(json!({"login": user["login"]}))
}

#[tauri::command]
pub fn github_oauth_enabled() -> bool {
    !CLIENT_ID.trim().is_empty()
}

#[tauri::command]
pub fn github_oauth_open_verification(url: String) -> AppResult<()> {
    if url != "https://github.com/login/device" {
        return Err(err("URL de verificación no autorizada."));
    }
    open::that_detached(url).map_err(|_| err("No se pudo abrir el navegador predeterminado."))
}

#[tauri::command]
pub async fn github_oauth_start(session: tauri::State<'_, Session>) -> AppResult<Value> {
    if CLIENT_ID.trim().is_empty() {
        return Err(err(
            "OAuth no está habilitado. Configura el Client ID oficial al compilar.",
        ));
    }
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut active = session
            .device
            .lock()
            .map_err(|_| err("Sesión no disponible."))?;
        if active
            .as_ref()
            .is_some_and(|current| !current.load(Ordering::SeqCst))
        {
            return Err(err("Ya hay una autorización en curso."));
        }
        *active = Some(cancel.clone());
    }
    let request = background(move || {
        let c = oauth_client()?;
        let response = c
            .post("https://github.com/login/device/code")
            .header("Accept", "application/json")
            .form(&[("client_id", CLIENT_ID), ("scope", "offline_access")])
            .send()
            .map_err(|_| err("No se pudo contactar a GitHub."))?;
        if !response.status().is_success() {
            return Err(err("GitHub rechazó la solicitud de autorización."));
        }
        let code: DeviceCodeResponse = response
            .json()
            .map_err(|_| err("Respuesta de autorización inesperada."))?;
        if code.device_code.is_empty()
            || code.user_code.is_empty()
            || code.verification_uri != "https://github.com/login/device"
            || code.expires_in == 0
        {
            return Err(err("Respuesta de autorización no válida."));
        }
        Ok((
            code.device_code,
            code.user_code,
            code.verification_uri,
            code.expires_in,
            code.interval.max(5),
        ))
    })
    .await;
    let (code, user_code, verification_uri, expires_in, interval) = match request {
        Ok(v) => v,
        Err(e) => {
            cancel_oauth(&session)?;
            return Err(e);
        }
    };
    let active = session
        .device
        .lock()
        .map_err(|_| err("Sesión no disponible."))?;
    if cancel.load(Ordering::SeqCst)
        || !active
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(current, &cancel))
    {
        return Err(err("Autorización cancelada."));
    }
    *session
        .device_code
        .lock()
        .map_err(|_| err("Sesión no disponible."))? = Some(code);
    *session
        .device_expires_at
        .lock()
        .map_err(|_| err("Sesión no disponible."))? =
        Some(Instant::now() + Duration::from_secs(expires_in));
    drop(active);
    Ok(
        json!({"userCode": user_code, "verificationUri": verification_uri, "expiresIn": expires_in, "interval": interval}),
    )
}

#[tauri::command]
pub async fn github_oauth_poll(
    session: tauri::State<'_, Session>,
    interval: u64,
    expires_in: u64,
    remember: bool,
) -> AppResult<Value> {
    if CLIENT_ID.trim().is_empty() {
        return Err(err("OAuth no está habilitado."));
    }
    if interval > 120 || expires_in > 1800 {
        return Err(err("Solicitud OAuth no válida."));
    }
    if session.polling.swap(true, Ordering::SeqCst) {
        return Err(err("Autorización en curso."));
    }
    struct PollGuard<'a>(&'a AtomicBool);
    impl Drop for PollGuard<'_> {
        fn drop(&mut self) {
            self.0.store(false, Ordering::SeqCst);
        }
    }
    let _poll_guard = PollGuard(&session.polling);
    let deadline = session
        .device_expires_at
        .lock()
        .map_err(|_| err("Sesión no disponible."))?
        .ok_or_else(|| err("No hay autorización activa."))?;
    if Instant::now() >= deadline {
        cancel_oauth(&session)?;
        return Err(err("El código de autorización ha caducado."));
    }
    if expires_in == 0 {
        cancel_oauth(&session)?;
        return Err(err("El código de autorización ha caducado."));
    }
    let device_code = session
        .device_code
        .lock()
        .map_err(|_| err("Sesión no disponible."))?
        .clone()
        .ok_or_else(|| err("No hay autorización activa."))?;
    let cancel = session
        .device
        .lock()
        .map_err(|_| err("Sesión no disponible."))?
        .clone()
        .ok_or_else(|| err("No hay autorización activa."))?;
    let commit = Arc::new(Mutex::new(None::<Credentials>));
    let commit_bg = commit.clone();
    let cancel_check = cancel.clone();
    let cancel_after = cancel.clone();
    let result = background(move || {
        let c = oauth_client()?;
        if cancel_check.load(Ordering::SeqCst) {
            return Err(err("Autorización cancelada."));
        }
        let response = c
            .post("https://github.com/login/oauth/access_token")
            .header("Accept", "application/json")
            .form(&[
                ("client_id", CLIENT_ID),
                ("device_code", device_code.as_str()),
                ("grant_type", DEVICE_GRANT),
            ])
            .send()
            .map_err(|_| err("Error de conexión con GitHub; vuelve a intentarlo."))?;
        if !response.status().is_success() {
            return Err(err("GitHub devolvió un error HTTP."));
        }
        let auth: OAuthResponse = response
            .json()
            .map_err(|_| err("Respuesta OAuth inesperada."))?;
        if let Some(token) = auth.access_token {
            let user = get(&c, "/user", Some(&token))?;
            if cancel_check.load(Ordering::SeqCst) {
                return Err(err("Autorización cancelada."));
            }
            let creds = Credentials {
                access_token: token,
                refresh_token: auth.refresh_token,
                expires_at: auth.expires_in.map(|s| unix_now().saturating_add(s)),
                refresh_expires_at: auth
                    .refresh_token_expires_in
                    .map(|s| unix_now().saturating_add(s)),
                login: string(&user, "login"),
                avatar: string(&user, "avatar_url"),
            };
            let profile = json!({"login": creds.login, "avatar": creds.avatar});
            if cancel_check.load(Ordering::SeqCst) {
                return Err(err("Autorización cancelada."));
            }
            *commit_bg.lock().map_err(|_| err("Sesión no disponible."))? = Some(creds);
            return Ok(profile);
        }
        match auth.error.as_deref() {
            Some("authorization_pending") => return Ok(json!({"pending": true})),
            Some("slow_down") => {
                let next = next_poll_interval(interval, auth.interval);
                return Ok(json!({"pending": true, "interval": next}));
            }
            Some("expired_token") => return Err(err("El código de autorización ha caducado.")),
            Some("access_denied") => return Err(err("Autorización cancelada por el usuario.")),
            Some("device_flow_disabled") => {
                return Err(err("Device Flow no está habilitado en la GitHub App."))
            }
            _ => return Err(err("GitHub devolvió una respuesta OAuth inesperada.")),
        }
    })
    .await?;
    if result.get("pending").and_then(Value::as_bool) == Some(true) {
        return Ok(result);
    }
    let active = session
        .device
        .lock()
        .map_err(|_| err("Sesión no disponible."))?;
    if cancel_after.load(Ordering::SeqCst)
        || !active
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(current, &cancel_after))
    {
        return Err(err("Autorización cancelada."));
    }
    if Instant::now() >= deadline {
        drop(active);
        cancel_oauth(&session)?;
        return Err(err("El código de autorización ha caducado."));
    }
    if let Some(credentials) = commit
        .lock()
        .map_err(|_| err("Sesión no disponible."))?
        .take()
    {
        {
            let _guard = session
                .refresh_lock
                .lock()
                .map_err(|_| err("Sesión no disponible."))?;
            session.save(credentials, remember)?;
        }
    }
    drop(active);
    if let Ok(mut active) = session.device.lock() {
        *active = None;
    }
    if let Ok(mut code) = session.device_code.lock() {
        *code = None;
    }
    if let Ok(mut expires) = session.device_expires_at.lock() {
        *expires = None;
    }
    Ok(result)
}

#[tauri::command]
pub fn github_oauth_cancel(session: tauri::State<'_, Session>) -> AppResult<()> {
    cancel_oauth(&session)
}

fn cancel_oauth(session: &Session) -> AppResult<()> {
    if let Some(cancel) = session
        .device
        .lock()
        .map_err(|_| err("Sesión no disponible."))?
        .as_ref()
    {
        cancel.store(true, Ordering::SeqCst);
    }
    if let Ok(mut code) = session.device_code.lock() {
        *code = None;
    }
    if let Ok(mut expires) = session.device_expires_at.lock() {
        *expires = None;
    }
    Ok(())
}

#[tauri::command]
pub async fn github_oauth_restore(app: tauri::AppHandle) -> AppResult<Value> {
    use tauri::Manager;
    background(move || app.state::<Session>().restore()).await
}

#[tauri::command]
pub async fn github_disconnect(app: tauri::AppHandle) -> AppResult<()> {
    use tauri::Manager;
    background(move || {
        let session = app.state::<Session>();
        cancel_oauth(&session)?;
        let _guard = session
            .refresh_lock
            .lock()
            .map_err(|_| err("Sesión no disponible."))?;
        Session::delete_saved()?;
        *session
            .remember
            .lock()
            .map_err(|_| err("Sesión no disponible."))? = false;
        session.persistence_pending.store(false, Ordering::SeqCst);
        session.set(None)
    })
    .await
}

#[tauri::command]
pub async fn github_repos(session: tauri::State<'_, Session>) -> AppResult<Value> {
    let token = session
        .token()?
        .ok_or_else(|| err("Conecta tu cuenta primero."))?;
    background(move || {
        let c = client()?;
        let mut all = Vec::new();
        for page in 1..=5 {
            let v = get(
                &c,
                &format!("/user/repos?per_page=100&page={page}&sort=updated"),
                Some(&token),
            )?;
            let list = v.as_array().ok_or_else(|| err("Respuesta inesperada."))?;
            for r in list {
                all.push(json!({
                    "name": r["full_name"],
                    "description": r["description"],
                    "private": r["private"],
                    "default_branch": r["default_branch"]
                }));
            }
            if list.len() < 100 {
                break;
            }
        }
        Ok(json!(all))
    })
    .await
}

#[tauri::command]
pub async fn github_repos_page(
    db: tauri::State<'_, Database>,
    session: tauri::State<'_, Session>,
    page: u32,
) -> AppResult<Value> {
    if page == 0 {
        return Err(err("Página no válida."));
    }
    let token = session
        .token()?
        .ok_or_else(|| err("Conecta tu cuenta primero."))?;
    let value = background(move || {
        let c = client()?;
        get(
            &c,
            &format!("/user/repos?per_page=100&page={page}&sort=updated"),
            Some(&token),
        )
    })
    .await?;
    let list = value
        .as_array()
        .ok_or_else(|| err("Respuesta inesperada."))?;
    let mut repos = Vec::new();
    for r in list {
        let id = r["id"].as_i64().unwrap_or_default();
        let full = string(r, "full_name");
        let project_id: Option<String> = db.with_connection(|c| {
            Ok(c.query_row(
                "SELECT project_id FROM github_repositories WHERE github_id=?1",
                [id],
                |row| row.get(0),
            )
            .optional()?)
        })?;
        repos.push(json!({
            "id": id, "name": full, "description": r["description"], "private": r["private"],
            "owner": r["owner"]["login"], "html_url": r["html_url"],
            "default_branch": r["default_branch"], "language": r["language"],
            "visibility": r["visibility"], "license": r["license"]["spdx_id"],
            "created_at": r["created_at"], "updated_at": r["updated_at"],
            "imported": project_id.is_some(), "project_id": project_id
        }));
    }
    Ok(json!({"repos": repos, "has_more": list.len() == 100}))
}

#[tauri::command]
pub async fn github_import_repo(
    db: tauri::State<'_, Database>,
    session: tauri::State<'_, Session>,
    workspace_id: String,
    repository: Value,
) -> AppResult<Value> {
    let github_id = repository["id"]
        .as_i64()
        .filter(|id| *id > 0)
        .ok_or_else(|| err("ID de repositorio no válido."))?;
    domain::id(&workspace_id)?;
    let token = session
        .token()?
        .ok_or_else(|| err("Conecta tu cuenta primero."))?;
    let meta = background(move || {
        let c = client()?;
        let value = get(&c, &format!("/repositories/{github_id}"), Some(&token))?;
        if value["id"].as_i64() != Some(github_id) {
            return Err(err("Identidad del repositorio inesperada."));
        }
        Ok(value)
    })
    .await?;
    let full = meta["full_name"]
        .as_str()
        .ok_or_else(|| err("Metadata incompleta."))?
        .to_owned();
    let (owner, name) = parse_repo(&full)?;
    let url = meta["html_url"]
        .as_str()
        .filter(|u| u.starts_with("https://github.com/"))
        .ok_or_else(|| err("URL inválida."))?
        .to_owned();
    let description = meta["description"].as_str().unwrap_or("").to_owned();
    let branch = meta["default_branch"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("main")
        .to_owned();
    db.with_connection(|c| {
        let tx = c.transaction()?;
        let workspace_exists: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM workspaces WHERE id=?1 AND archived_at IS NULL)", [&workspace_id], |r| r.get(0))?;
        if !workspace_exists { return Err(err("Workspace inexistente o archivado.")); }
        if let Some(existing) = tx.query_row("SELECT project_id FROM github_repositories WHERE github_id=?1", [github_id], |r| r.get::<_, String>(0)).optional()? {
            tx.execute("UPDATE github_repositories SET owner=?1,name=?2,full_name=?3,url=?4,description=?5,is_private=?6,default_branch=?7,language=?8,visibility=?9,license=?10,created_at=?11,remote_updated_at=?12 WHERE github_id=?13",
                params![owner, name, full, url, description, meta["private"].as_bool().unwrap_or(false) as i32, branch, meta["language"].as_str(), meta["visibility"].as_str(), meta["license"]["spdx_id"].as_str(), meta["created_at"].as_str(), meta["pushed_at"].as_str(), github_id])?;
            tx.execute("UPDATE projects SET repository_url=?1 WHERE id=?2", params![url, existing])?;
            tx.execute("INSERT INTO github_sync_state(id,project_id,resource_key,last_synced_at,last_status) VALUES (?1,?2,'repo_meta',strftime('%Y-%m-%dT%H:%M:%fZ','now'),'ok') ON CONFLICT(project_id,resource_key) DO UPDATE SET last_synced_at=excluded.last_synced_at,last_status='ok',last_error=NULL",
                params![domain::new_id(), existing])?;
            tx.commit()?;
            return Ok(json!({"project_id": existing, "created": false}));
        }
        if let Some(existing) = tx.query_row("SELECT id FROM projects WHERE lower(repository_url)=lower(?1) AND workspace_id=?2", params![url, workspace_id], |r| r.get::<_, String>(0)).optional()? {
            let linked = tx.execute("INSERT INTO github_repositories(id,project_id,owner,name,full_name,url,description,is_private,default_branch,selected_branch,github_id,language,visibility,license,created_at,remote_updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?9,?10,?11,?12,?13,?14,?15) ON CONFLICT(project_id) DO UPDATE SET owner=excluded.owner,name=excluded.name,full_name=excluded.full_name,url=excluded.url,description=excluded.description,is_private=excluded.is_private,default_branch=excluded.default_branch,selected_branch=excluded.selected_branch,github_id=excluded.github_id,language=excluded.language,visibility=excluded.visibility,license=excluded.license,created_at=excluded.created_at,remote_updated_at=excluded.remote_updated_at WHERE github_repositories.github_id IS NULL",
                params![domain::new_id(), existing, owner, name, full, url, description, meta["private"].as_bool().unwrap_or(false) as i32, branch, github_id, meta["language"].as_str(), meta["visibility"].as_str(), meta["license"]["spdx_id"].as_str(), meta["created_at"].as_str(), meta["pushed_at"].as_str()])?;
            if linked == 0 {
                return Err(err("El proyecto ya está vinculado a otro repositorio."));
            }
            tx.execute("INSERT INTO github_sync_state(id,project_id,resource_key,last_synced_at,last_status) VALUES (?1,?2,'repo_meta',strftime('%Y-%m-%dT%H:%M:%fZ','now'),'ok') ON CONFLICT(project_id,resource_key) DO UPDATE SET last_synced_at=excluded.last_synced_at,last_status='ok',last_error=NULL",
                params![domain::new_id(), existing])?;
            tx.commit()?;
            return Ok(json!({"project_id": existing, "created": false}));
        }
        let project_id = domain::new_id();
        let title = domain::required(&name, 120)?.to_owned();
        let stem = name.chars().filter(|c| c.is_ascii_alphanumeric()).take(5).collect::<String>().to_ascii_uppercase();
        let stem = if stem.len() < 2 { "REPO".to_owned() } else { stem };
        let mut prefix = stem.clone();
        let mut suffix = 2;
        while tx.query_row("SELECT EXISTS(SELECT 1 FROM projects WHERE workspace_id=?1 AND prefix=?2)", params![workspace_id, prefix], |r| r.get::<_, bool>(0))? {
            prefix = format!("{stem}{suffix}");
            suffix += 1;
            if suffix > 100 {
                return Err(err("No se pudo asignar un prefijo único al proyecto."));
            }
        }
        tx.execute("INSERT INTO projects(id,workspace_id,name,prefix,description,repository_url,selected_branch) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![project_id, workspace_id, title, prefix, description, url, branch])?;
        tx.execute("INSERT INTO github_repositories(id,project_id,owner,name,full_name,url,description,is_private,default_branch,selected_branch,github_id,language,visibility,license,created_at,remote_updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?9,?10,?11,?12,?13,?14,?15)",
            params![domain::new_id(), project_id, owner, name, full, url, description, meta["private"].as_bool().unwrap_or(false) as i32, branch, github_id, meta["language"].as_str(), meta["visibility"].as_str(), meta["license"]["spdx_id"].as_str(), meta["created_at"].as_str(), meta["pushed_at"].as_str()])?;
        tx.execute("INSERT INTO project_sequences(project_id) VALUES (?1)", [&project_id])?;
        for (index, (column, category)) in [("Pending", "pending"), ("In Development", "active"), ("Review", "custom"), ("Done", "completed")].iter().enumerate() {
            tx.execute("INSERT INTO project_columns(id,project_id,name,color,position,category) VALUES (?1,?2,?3,'#635bff',?4,?5)", params![domain::new_id(), project_id, column, index as i64, category])?;
        }
        tx.execute("INSERT INTO github_sync_state(id,project_id,resource_key,last_synced_at,last_status) VALUES (?1,?2,'repo_meta',strftime('%Y-%m-%dT%H:%M:%fZ','now'),'ok')", params![domain::new_id(), project_id])?;
        tx.commit()?;
        Ok(json!({"project_id": project_id, "created": true}))
    })
}

#[tauri::command]
pub async fn github_link_repo(
    db: tauri::State<'_, Database>,
    session: tauri::State<'_, Session>,
    project: String,
    repository: String,
) -> AppResult<Value> {
    domain::id(&project)?;
    let _sync_guard = session.begin_sync(&project)?;
    let trimmed = repository.trim().to_owned();
    if trimmed.is_empty() {
        db.with_connection(|c| {
            let tx = c.transaction()?;
            tx.execute(
                "UPDATE projects SET repository_url=NULL, selected_branch=NULL WHERE id=?1",
                [&project],
            )?;
            tx.execute(
                "DELETE FROM github_repositories WHERE project_id=?1",
                [&project],
            )?;
            tx.execute("DELETE FROM github_cache WHERE project_id=?1", [&project])?;
            tx.execute(
                "DELETE FROM github_sync_state WHERE project_id=?1",
                [&project],
            )?;
            tx.commit()?;
            Ok(())
        })?;
        return Ok(json!({"unlinked": true}));
    }

    let (owner, name) = parse_repo(&trimmed)?;
    let token = session.token()?;
    let o_req = owner.clone();
    let n_req = name.clone();
    let meta = background(move || {
        let c = client()?;
        get(&c, &format!("/repos/{o_req}/{n_req}"), token.as_deref())
    })
    .await;

    let (full_name, url, description, is_private, default_branch, github_id, warning) = match meta {
        Ok(v) => {
            let id = v["id"]
                .as_i64()
                .filter(|id| *id > 0)
                .ok_or_else(|| err("GitHub devolvió un ID de repositorio no válido."))?;
            let full = v["full_name"]
                .as_str()
                .ok_or_else(|| err("GitHub devolvió metadata incompleta."))?
                .to_owned();
            let (resolved_owner, resolved_name) = parse_repo(&full)?;
            let html = v["html_url"]
                .as_str()
                .filter(|u| u.starts_with("https://github.com/"))
                .unwrap_or(&format!("https://github.com/{full}"))
                .to_owned();
            let desc = v["description"].as_str().unwrap_or("").to_owned();
            let priv_flag = v["private"].as_bool().unwrap_or(false);
            let branch = v["default_branch"].as_str().unwrap_or("main").to_owned();
            (
                full,
                html,
                desc,
                priv_flag,
                branch,
                Some((id, resolved_owner, resolved_name)),
                None,
            )
        }
        Err(e) => {
            let full = format!("{owner}/{name}");
            let html = format!("https://github.com/{full}");
            (
                full,
                html,
                String::new(),
                false,
                "main".to_owned(),
                None,
                Some(e.message),
            )
        }
    };

    db.with_connection(|c| {
        let tx = c.transaction()?;
        if let Some((github_id, _, _)) = &github_id {
            let linked_project: Option<String> = tx.query_row(
                "SELECT project_id FROM github_repositories WHERE github_id=?1 AND project_id<>?2",
                params![github_id, project],
                |r| r.get(0),
            ).optional()?;
            if linked_project.is_some() {
                return Err(err("Este repositorio de GitHub ya está vinculado a otro proyecto."));
            }
        }
        let prev_repo: Option<String> = tx
            .query_row("SELECT repository_url FROM projects WHERE id=?1", [&project], |r| r.get(0))
            .optional()?
            .flatten();
        if prev_repo.as_deref() != Some(url.as_str()) {
            tx.execute("DELETE FROM github_cache WHERE project_id=?1", [&project])?;
            tx.execute("DELETE FROM github_sync_state WHERE project_id=?1", [&project])?;
        }
        tx.execute(
            "UPDATE projects SET repository_url=?2, selected_branch=?3 WHERE id=?1",
            params![project, url, default_branch],
        )?;
        tx.execute(
            "INSERT INTO github_repositories(id,project_id,owner,name,full_name,url,description,is_private,default_branch,selected_branch,github_id)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
             ON CONFLICT(project_id) DO UPDATE SET
               owner=excluded.owner,
               name=excluded.name,
               full_name=excluded.full_name,
               url=excluded.url,
               description=excluded.description,
               is_private=excluded.is_private,
               default_branch=excluded.default_branch,
               selected_branch=excluded.selected_branch,
               github_id=excluded.github_id,
               updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')",
            params![
                domain::new_id(),
                project,
                github_id.as_ref().map(|(_, owner, _)| owner.as_str()).unwrap_or(&owner),
                github_id.as_ref().map(|(_, name, _)| name.as_str()).unwrap_or(&name),
                full_name,
                url,
                description,
                if is_private { 1 } else { 0 },
                default_branch,
                default_branch,
                github_id.as_ref().map(|(id, _, _)| *id)
            ],
        )?;
        tx.commit()?;
        Ok(())
    })?;

    Ok(json!({
        "full_name": full_name,
        "url": url,
        "default_branch": default_branch,
        "is_private": is_private,
        "warning": warning
    }))
}

#[tauri::command]
pub fn github_select_branch(
    db: tauri::State<'_, Database>,
    project: String,
    branch: String,
) -> AppResult<()> {
    domain::id(&project)?;
    let branch = domain::required(&branch, 255)?.to_owned();
    db.with_connection(|c| {
        let tx = c.transaction()?;
        tx.execute(
            "UPDATE projects SET selected_branch=?2 WHERE id=?1",
            params![project, branch],
        )?;
        tx.execute(
            "UPDATE github_repositories SET selected_branch=?2, updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE project_id=?1",
            params![project, branch],
        )?;
        tx.commit()?;
        Ok(())
    })
}

#[tauri::command]
pub async fn github_sync_project_repo(
    db: tauri::State<'_, Database>,
    session: tauri::State<'_, Session>,
    project: String,
    branch: Option<String>,
    page: Option<u32>,
    force: Option<bool>,
) -> AppResult<Value> {
    domain::id(&project)?;
    let _sync_guard = session.begin_sync(&project)?;
    record_project_sync_status(&db, &project, "syncing", None)?;
    match github_sync_project_repo_inner(
        &db,
        &session,
        project.clone(),
        branch,
        page,
        force,
        _sync_guard.cancel_flag(),
    )
    .await
    {
        Ok(value) => {
            record_project_sync_status(&db, &project, "ok", None)?;
            Ok(value)
        }
        Err(error) => {
            let _ = record_project_sync_status(
                &db,
                &project,
                sync_error_status(&error.code),
                Some(&error.message),
            );
            Err(error)
        }
    }
}

async fn github_sync_project_repo_inner(
    db: &Database,
    session: &Session,
    project: String,
    branch: Option<String>,
    page: Option<u32>,
    force: Option<bool>,
    cancel: Arc<AtomicBool>,
) -> AppResult<Value> {
    let page = page.unwrap_or(1).clamp(1, 50);
    let force = force.unwrap_or(false);

    let (repo_url, github_id, stored_branch, meta_etag, branches_etag, commits_etag) =
        db.with_connection(|c| {
            let (repo_opt, github_id, sel_branch): (Option<String>, Option<i64>, Option<String>) = c.query_row(
                "SELECT p.repository_url,gr.github_id,p.selected_branch FROM projects p LEFT JOIN github_repositories gr ON gr.project_id=p.id WHERE p.id=?1",
                [&project],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            let repo_url =
                repo_opt.ok_or_else(|| err("El proyecto no tiene un repositorio vinculado."))?;
            let active_branch = branch
                .clone()
                .or(sel_branch)
                .unwrap_or_else(|| "main".to_owned());
            let get_etag = |key: &str| -> Option<String> {
                if force {
                    return None;
                }
                c.query_row(
                    "SELECT etag FROM github_sync_state WHERE project_id=?1 AND resource_key=?2",
                    params![project, key],
                    |r| r.get::<_, Option<String>>(0),
                )
                .optional()
                .ok()
                .flatten()
                .flatten()
            };
            let m_etag = get_etag("repo_meta");
            let b_etag = get_etag("branches");
            let c_etag = get_etag(&format!("commits:{active_branch}:page:{page}"));
            Ok((repo_url, github_id, active_branch, m_etag, b_etag, c_etag))
        })?;

    let (owner, name) = parse_repo(&repo_url)?;
    let token = session.token()?;
    let active_branch = stored_branch.clone();

    let res = background(move || {
        check_cancel(&cancel)?;
        let c = client()?;
        let meta_path = github_id
            .map(|id| format!("/repositories/{id}"))
            .unwrap_or_else(|| format!("/repos/{owner}/{name}"));
        let meta_res = get_conditional_retry(
            &c,
            &meta_path,
            token.as_deref(),
            if github_id.is_some() {
                meta_etag.as_deref()
            } else {
                None
            },
            Some(&cancel),
        )?;
        check_cancel(&cancel)?;
        let (owner, name) = if let Some(body) = meta_res.body.as_ref() {
            body["full_name"]
                .as_str()
                .map(parse_repo)
                .transpose()?
                .unwrap_or((owner, name))
        } else {
            (owner, name)
        };
        let root = format!("/repos/{owner}/{name}");
        let resolved_branch = if branch.is_some() {
            active_branch.clone()
        } else if let Some(ref body) = meta_res.body {
            body["default_branch"]
                .as_str()
                .unwrap_or(&active_branch)
                .to_owned()
        } else {
            active_branch.clone()
        };

        let branches_res = get_conditional_retry(
            &c,
            &format!("{root}/branches?per_page=100"),
            token.as_deref(),
            branches_etag.as_deref(),
            Some(&cancel),
        );
        check_cancel(&cancel)?;
        let commits_path = format!(
            "{root}/commits?sha={}&per_page=30&page={page}",
            resolved_branch.replace(' ', "%20")
        );
        let commits_res = get_conditional_retry(
            &c,
            &commits_path,
            token.as_deref(),
            commits_etag.as_deref(),
            Some(&cancel),
        )?;
        check_cancel(&cancel)?;

        Ok((
            owner,
            name,
            resolved_branch,
            meta_res,
            branches_res,
            commits_res,
        ))
    })
    .await;

    match res {
        Err(e) => {
            let _ = db.with_connection(|c| {
                upsert_sync_state(
                    c,
                    &project,
                    "repo_meta",
                    None,
                    sync_error_status(&e.code),
                    Some(&e.message),
                )?;
                upsert_sync_state(
                    c,
                    &project,
                    &format!("commits:{stored_branch}:page:{page}"),
                    None,
                    sync_error_status(&e.code),
                    Some(&e.message),
                )
            });
            Err(e)
        }
        Ok((owner, name, resolved_branch, meta_res, branches_res, commits_res)) => {
            if let Some(body) = meta_res.body.as_ref() {
                let returned_id = body["id"]
                    .as_i64()
                    .filter(|id| *id > 0)
                    .ok_or_else(|| err("GitHub devolvió un ID de repositorio no válido."))?;
                if github_id.is_some_and(|expected| expected != returned_id) {
                    return Err(err(
                        "La identidad del repositorio cambió durante la sincronización.",
                    ));
                }
            }
            let repo_full = meta_res
                .body
                .as_ref()
                .and_then(|v| v["full_name"].as_str())
                .map(|s| s.to_owned())
                .unwrap_or_else(|| format!("{owner}/{name}"));
            let repo_norm = repo_full.to_ascii_lowercase();
            let not_modified = commits_res.body.is_none();

            let (synced_count, has_more) = db.with_connection(|c| {
                let tx = c.transaction()?;
                if let Some(ref body) = meta_res.body {
                    let remote_id = body["id"].as_i64().filter(|id| *id > 0)
                        .ok_or_else(|| err("GitHub devolvió un ID de repositorio no válido."))?;
                    let other_project: Option<String> = tx.query_row(
                        "SELECT project_id FROM github_repositories WHERE github_id=?1 AND project_id<>?2",
                        params![remote_id, project],
                        |r| r.get(0),
                    ).optional()?;
                    if other_project.is_some() {
                        return Err(err("Este repositorio de GitHub ya está vinculado a otro proyecto."));
                    }
                    let html = body["html_url"]
                        .as_str()
                        .filter(|u| u.starts_with("https://github.com/"))
                        .unwrap_or(&format!("https://github.com/{repo_full}"))
                        .to_owned();
                    tx.execute("UPDATE projects SET repository_url=?2 WHERE id=?1", params![project, html])?;
                    let desc = body["description"].as_str().unwrap_or("").to_owned();
                    let priv_flag = body["private"].as_bool().unwrap_or(false);
                    let def_branch = body["default_branch"].as_str().unwrap_or("main").to_owned();
                    tx.execute(
                        "UPDATE projects SET selected_branch=coalesce(selected_branch, ?2) WHERE id=?1",
                        params![project, def_branch],
                    )?;
                    tx.execute(
                        "INSERT INTO github_repositories(id,project_id,owner,name,full_name,url,description,is_private,default_branch,selected_branch,last_synced_at,github_id)
                         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,strftime('%Y-%m-%dT%H:%M:%fZ','now'),?11)
                         ON CONFLICT(project_id) DO UPDATE SET
                           owner=excluded.owner,
                           name=excluded.name,
                           full_name=excluded.full_name,
                           url=excluded.url,
                           description=excluded.description,
                           is_private=excluded.is_private,
                           default_branch=excluded.default_branch,
                           github_id=excluded.github_id,
                           last_synced_at=excluded.last_synced_at,
                           updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')",
                        params![
                            domain::new_id(),
                            project,
                            owner,
                            name,
                            repo_full,
                            html,
                            desc,
                            if priv_flag { 1 } else { 0 },
                            def_branch,
                            resolved_branch,
                            remote_id
                        ],
                    )?;
                } else {
                    tx.execute(
                        "UPDATE github_repositories SET last_synced_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE project_id=?1",
                        [&project],
                    )?;
                }
                upsert_sync_state(
                    &tx,
                    &project,
                    "repo_meta",
                    meta_res.etag.as_deref(),
                    if meta_res.body.is_some() { "ok" } else { "not_modified" },
                    None,
                )?;

                if let Ok(ref b_res) = branches_res {
                    if let Some(arr) = b_res.body.as_ref().and_then(Value::as_array) {
                        for b in arr {
                            if let Some(item) = normalize("branches", b, &repo_norm) {
                                tx.execute(
                                    "INSERT INTO github_cache(id,project_id,kind,remote_key,title,state,url,body,updated_at)
                                     VALUES (?1,?2,'branches',?3,?4,?5,?6,?7,?8)
                                     ON CONFLICT(project_id,kind,remote_key) DO UPDATE SET title=excluded.title",
                                    params![
                                        domain::new_id(),
                                        project,
                                        item.key,
                                        item.title,
                                        item.state,
                                        item.url,
                                        item.body,
                                        item.updated
                                    ],
                                )?;
                            }
                        }
                    }
                    upsert_sync_state(
                        &tx,
                        &project,
                        "branches",
                        b_res.etag.as_deref(),
                        if b_res.body.is_some() { "ok" } else { "not_modified" },
                        None,
                    )?;
                }

                let mut count = 0_usize;
                let mut more = false;
                if let Some(arr) = commits_res.body.as_ref().and_then(Value::as_array) {
                    more = arr.len() >= 30;
                    for raw in arr {
                        if let Some(rec) = parse_commit_value(raw, &repo_norm, &resolved_branch, false) {
                            upsert_commit_row(&tx, &project, &rec)?;
                            count += 1;
                        }
                    }
                }
                upsert_sync_state(
                    &tx,
                    &project,
                    &format!("commits:{resolved_branch}:page:{page}"),
                    commits_res.etag.as_deref(),
                    if not_modified { "not_modified" } else { "ok" },
                    None,
                )?;
                tx.commit()?;
                Ok((count, more))
            })?;

            Ok(json!({
                "repo": repo_full,
                "branch": resolved_branch,
                "page": page,
                "syncedCommits": synced_count,
                "hasMore": has_more,
                "notModified": not_modified,
                "rateLimitRemaining": commits_res.rate_remaining,
            }))
        }
    }
}

#[tauri::command]
pub async fn github_fetch_commit_detail(
    db: tauri::State<'_, Database>,
    session: tauri::State<'_, Session>,
    project: String,
    commit_id: String,
) -> AppResult<Value> {
    domain::id(&project)?;
    domain::id(&commit_id)?;
    let (repo_full_name, sha, cached_files) = db.with_connection(|c| {
        Ok(c.query_row(
            "SELECT repo_full_name,sha,files_json FROM github_commits WHERE id=?1 AND project_id=?2",
            params![commit_id, project],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?)),
        )?)
    })?;

    if cached_files.is_some() {
        return db.with_connection(|c| {
            c.query_row(
                "SELECT id,project_id,repo_full_name,sha,short_sha,branch,message,description,author_name,author_email,author_login,author_avatar,committed_at,url,files_json,additions,deletions FROM github_commits WHERE id=?1",
                [&commit_id],
                |r| {
                    Ok(json!({
                        "id": r.get::<_, String>(0)?,
                        "project_id": r.get::<_, String>(1)?,
                        "repo_full_name": r.get::<_, String>(2)?,
                        "sha": r.get::<_, String>(3)?,
                        "short_sha": r.get::<_, String>(4)?,
                        "branch": r.get::<_, String>(5)?,
                        "message": r.get::<_, String>(6)?,
                        "description": r.get::<_, String>(7)?,
                        "author_name": r.get::<_, String>(8)?,
                        "author_email": r.get::<_, String>(9)?,
                        "author_login": r.get::<_, String>(10)?,
                        "author_avatar": r.get::<_, String>(11)?,
                        "committed_at": r.get::<_, String>(12)?,
                        "url": r.get::<_, String>(13)?,
                        "files_json": r.get::<_, Option<String>>(14)?,
                        "additions": r.get::<_, Option<i64>>(15)?,
                        "deletions": r.get::<_, Option<i64>>(16)?,
                    }))
                },
            )
            .map_err(Into::into)
        });
    }

    let (owner, name) = parse_repo(&repo_full_name)?;
    let token = session.token()?;
    let sha_req = sha.clone();
    let raw = background(move || {
        let c = client()?;
        get(
            &c,
            &format!("/repos/{owner}/{name}/commits/{sha_req}"),
            token.as_deref(),
        )
    })
    .await?;

    let rec = parse_commit_value(&raw, &repo_full_name, "", true)
        .ok_or_else(|| err("No se pudo interpretar el detalle del commit."))?;
    db.with_connection(|c| upsert_commit_row(c, &project, &rec))?;
    Ok(json!({
        "id": commit_id,
        "project_id": project,
        "repo_full_name": rec.repo_full_name,
        "sha": rec.sha,
        "short_sha": rec.sha.chars().take(7).collect::<String>(),
        "message": rec.message,
        "description": rec.description,
        "author_name": rec.author_name,
        "author_login": rec.author_login,
        "author_avatar": rec.author_avatar,
        "committed_at": rec.committed_at,
        "url": rec.url,
        "files_json": rec.files_json,
        "additions": rec.additions,
        "deletions": rec.deletions,
    }))
}

#[tauri::command]
pub async fn github_import_commit_url(
    db: tauri::State<'_, Database>,
    session: tauri::State<'_, Session>,
    project: String,
    url: String,
) -> AppResult<Value> {
    domain::id(&project)?;
    let (owner, name, sha) = parse_commit_url(&url)?;
    let target_repo = format!("{owner}/{name}").to_ascii_lowercase();

    let linked_repo: String = db.with_connection(|c| {
        let repo_opt: Option<String> = c.query_row(
            "SELECT repository_url FROM projects WHERE id=?1",
            [&project],
            |r| r.get(0),
        )?;
        let raw = repo_opt
            .ok_or_else(|| err("Vincula primero un repositorio de GitHub a este proyecto."))?;
        let (lo, ln) = parse_repo(&raw)?;
        Ok(format!("{lo}/{ln}").to_ascii_lowercase())
    })?;

    if linked_repo != target_repo {
        return Err(err(
            "El commit pertenece a otro repositorio distinto al vinculado en este proyecto.",
        ));
    }

    let token = session.token()?;
    let o_req = owner.clone();
    let n_req = name.clone();
    let sha_req = sha.clone();
    let raw = background(move || {
        let c = client()?;
        get(
            &c,
            &format!("/repos/{o_req}/{n_req}/commits/{sha_req}"),
            token.as_deref(),
        )
    })
    .await?;

    let rec = parse_commit_value(&raw, &target_repo, "", true)
        .ok_or_else(|| err("No se pudo interpretar el commit desde GitHub."))?;
    let commit_id = db.with_connection(|c| upsert_commit_row(c, &project, &rec))?;
    Ok(json!({
        "id": commit_id,
        "sha": rec.sha,
        "short_sha": rec.sha.chars().take(7).collect::<String>(),
        "message": rec.message,
        "author_name": rec.author_name,
        "committed_at": rec.committed_at,
        "url": rec.url,
    }))
}

struct Item {
    kind: String,
    key: String,
    title: String,
    state: String,
    url: String,
    body: String,
    updated: String,
}

fn upsert_cache_items(
    tx: &rusqlite::Transaction<'_>,
    project: &str,
    items: Vec<Item>,
) -> AppResult<usize> {
    let mut count = 0;
    for item in items {
        tx.execute(
            "INSERT INTO github_cache(id,project_id,kind,remote_key,title,state,url,body,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9) ON CONFLICT(project_id,kind,remote_key) DO UPDATE SET title=excluded.title,state=excluded.state,url=excluded.url,body=excluded.body,updated_at=excluded.updated_at",
            params![domain::new_id(), project, item.kind, item.key, item.title, item.state, item.url, item.body, item.updated],
        )?;
        count += 1;
    }
    Ok(count)
}

fn normalize(kind: &str, v: &Value, repo: &str) -> Option<Item> {
    if kind == "issues" && v.get("pull_request").is_some() {
        return None;
    }
    let key = match kind {
        "commits" => string(v, "sha"),
        "branches" => string(v, "name"),
        "issues" | "pulls" | "milestones" => v["number"].as_u64()?.to_string(),
        _ => v["id"].as_u64()?.to_string(),
    };
    if key.is_empty() {
        return None;
    }
    let title = match kind {
        "commits" => v["commit"]["message"]
            .as_str()
            .unwrap_or("Commit")
            .to_owned(),
        "branches" => string(v, "name"),
        "releases" => {
            let name = string(v, "name");
            if name.is_empty() {
                string(v, "tag_name")
            } else {
                name
            }
        }
        "runs" => string(v, "name"),
        _ => string(v, "title"),
    };
    let state = if kind == "runs" {
        let c = string(v, "conclusion");
        if c.is_empty() {
            string(v, "status")
        } else {
            c
        }
    } else {
        string(v, "state")
    };
    let url = string(v, "html_url");
    Some(Item {
        kind: kind.to_owned(),
        key: format!("{repo}:{key}"),
        title: title.chars().take(240).collect(),
        state,
        url: if url.starts_with("https://github.com/") {
            url
        } else {
            String::new()
        },
        body: string(v, "body").chars().take(50_000).collect(),
        updated: string(v, "updated_at"),
    })
}

#[derive(Debug, PartialEq, Eq)]
enum CategoryPageOutcome {
    Items { count: usize, has_more: bool },
    NotModified,
    InvalidFormat(String),
}

#[derive(Debug, PartialEq, Eq)]
enum CategoryNextPage {
    Continue,
    Done,
    LimitReached,
}

fn category_next_page(page: u32, outcome: &CategoryPageOutcome) -> CategoryNextPage {
    let has_more = match outcome {
        CategoryPageOutcome::Items { has_more, .. } => *has_more,
        CategoryPageOutcome::NotModified => true,
        CategoryPageOutcome::InvalidFormat(_) => false,
    };
    if !has_more {
        CategoryNextPage::Done
    } else if page >= MAX_CATEGORY_PAGES {
        CategoryNextPage::LimitReached
    } else {
        CategoryNextPage::Continue
    }
}

fn apply_category_page(
    db: &Database,
    project: &str,
    repo: &str,
    repo_key: &str,
    kind: &str,
    resource_key: &str,
    response: &FetchResponse,
) -> AppResult<CategoryPageOutcome> {
    let Some(body) = response.body.as_ref() else {
        db.with_connection(|c| {
            upsert_sync_state(
                c,
                project,
                resource_key,
                response.etag.as_deref(),
                "not_modified",
                None,
            )
        })?;
        return Ok(CategoryPageOutcome::NotModified);
    };
    let values = if kind == "runs" {
        body["workflow_runs"].as_array()
    } else {
        body.as_array()
    };
    let Some(values) = values else {
        let warning = format!("{kind}: formato inesperado");
        db.with_connection(|c| {
            upsert_sync_state(c, project, resource_key, None, "error", Some(&warning))
        })?;
        return Ok(CategoryPageOutcome::InvalidFormat(warning));
    };
    let items = values
        .iter()
        .filter_map(|value| normalize(kind, value, repo_key))
        .collect::<Vec<_>>();
    let item_count = items.len();
    let has_more = response.has_next.unwrap_or(values.len() >= 100);
    let etag = response.etag.as_deref();
    db.with_connection(|c| {
        let tx = c.transaction()?;
        let current: String = tx.query_row(
            "SELECT repository_url FROM projects WHERE id=?1",
            [project],
            |r| r.get(0),
        )?;
        if current != repo {
            return Err(err("El repositorio cambió durante la sincronización."));
        }
        upsert_cache_items(&tx, project, items)?;
        upsert_sync_state(&tx, project, resource_key, etag, "ok", None)?;
        tx.commit()?;
        Ok(())
    })?;
    Ok(CategoryPageOutcome::Items {
        count: item_count,
        has_more,
    })
}

fn apply_category_error(
    db: &Database,
    project: &str,
    resource_key: &str,
    error: &AppError,
) -> AppResult<()> {
    db.with_connection(|c| {
        upsert_sync_state(
            c,
            project,
            resource_key,
            None,
            sync_error_status(&error.code),
            Some(&error.message),
        )
    })
}

fn apply_category_limit(
    db: &Database,
    project: &str,
    kind: &str,
    resource_key: &str,
) -> AppResult<String> {
    let warning = format!("{kind}: límite local de páginas alcanzado");
    db.with_connection(|c| {
        upsert_sync_state(c, project, resource_key, None, "partial", Some(&warning))
    })?;
    Ok(warning)
}

#[tauri::command]
pub async fn github_sync(
    db: tauri::State<'_, Database>,
    session: tauri::State<'_, Session>,
    project: String,
) -> AppResult<Value> {
    domain::id(&project)?;
    let _sync_guard = session.begin_sync(&project)?;
    record_project_sync_status(&db, &project, "syncing", None)?;
    match github_sync_inner(&db, &session, project.clone(), _sync_guard.cancel_flag()).await {
        Ok(result) => {
            record_project_sync_status(&db, &project, sync_result_status(&result), None)?;
            Ok(result)
        }
        Err(error) => {
            let _ = record_project_sync_status(
                &db,
                &project,
                sync_error_status(&error.code),
                Some(&error.message),
            );
            Err(error)
        }
    }
}

async fn github_sync_inner(
    db: &Database,
    session: &Session,
    project: String,
    cancel: Arc<AtomicBool>,
) -> AppResult<Value> {
    let repo: String = db.with_connection(|c| {
        Ok(c.query_row(
            "SELECT repository_url FROM projects WHERE id=?1",
            [&project],
            |r| r.get(0),
        )?)
    })?;
    let (owner, name) = parse_repo(&repo)?;
    let token = session.token()?;
    let repo_key = format!(
        "{}/{}",
        owner.to_ascii_lowercase(),
        name.to_ascii_lowercase()
    );
    let cached_etags = db.with_connection(|c| {
        let mut stmt = c.prepare("SELECT resource_key,etag FROM github_sync_state WHERE project_id=?1 AND etag IS NOT NULL")?;
        let rows = stmt.query_map([&project], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        rows.collect::<Result<HashMap<_, _>, _>>().map_err(Into::into)
    })?;
    check_cancel(&cancel)?;
    let root = format!("/repos/{owner}/{name}");
    let request_client = client()?;
    let root_client = request_client.clone();
    let request_root = root.clone();
    let request_token = token.clone();
    let request_cancel = cancel.clone();
    if let Err(e) = background(move || {
        get_conditional_retry(
            &root_client,
            &request_root,
            request_token.as_deref(),
            None,
            Some(&request_cancel),
        )
    })
    .await
    {
        let _ = db.with_connection(|c| {
            upsert_sync_state(
                c,
                &project,
                "repo_meta",
                None,
                sync_error_status(&e.code),
                Some(&e.message),
            )
        });
        return Err(e);
    }

    let mut count = 0_usize;
    let mut partial = Vec::new();
    let mut warnings = Vec::new();
    for (kind, path) in [
        ("issues", "issues?state=all"),
        ("pulls", "pulls?state=all"),
        ("commits", "commits?"),
        ("branches", "branches?"),
        ("releases", "releases?"),
        ("milestones", "milestones?state=all"),
        ("runs", "actions/runs?"),
    ] {
        check_cancel(&cancel)?;
        let mut page = 1_u32;
        loop {
            check_cancel(&cancel)?;
            let resource_key = format!("{kind}:page:{page}");
            let old_etag = cached_etags.get(&resource_key).cloned();
            let separator = if path.ends_with('?') { "" } else { "&" };
            let request_path = format!("{root}/{path}{separator}per_page=100&page={page}");
            let request_client = request_client.clone();
            let request_token = token.clone();
            let request_cancel = cancel.clone();
            let response = background(move || {
                get_conditional_retry(
                    &request_client,
                    &request_path,
                    request_token.as_deref(),
                    old_etag.as_deref(),
                    Some(&request_cancel),
                )
            })
            .await;
            let response = match response {
                Ok(response) => response,
                Err(e) => {
                    warnings.push(format!("{kind}: {}", e.message));
                    partial.push(kind.to_owned());
                    apply_category_error(db, &project, &resource_key, &e)?;
                    break;
                }
            };
            check_cancel(&cancel)?;
            let outcome = apply_category_page(
                db,
                &project,
                &repo,
                &repo_key,
                kind,
                &resource_key,
                &response,
            )?;
            match &outcome {
                CategoryPageOutcome::Items {
                    count: item_count, ..
                } => count += *item_count,
                CategoryPageOutcome::InvalidFormat(warning) => {
                    warnings.push(warning.clone());
                    partial.push(kind.to_owned());
                }
                CategoryPageOutcome::NotModified => {}
            }
            match category_next_page(page, &outcome) {
                CategoryNextPage::Continue => page += 1,
                CategoryNextPage::Done => break,
                CategoryNextPage::LimitReached => {
                    let warning = apply_category_limit(db, &project, kind, &resource_key)?;
                    warnings.push(warning);
                    partial.push(kind.to_owned());
                    break;
                }
            }
        }
    }
    Ok(json!({"count": count, "partial": partial, "warnings": warnings}))
}

#[tauri::command]
pub async fn github_sync_project(
    db: tauri::State<'_, Database>,
    session: tauri::State<'_, Session>,
    project: String,
) -> AppResult<Value> {
    domain::id(&project)?;
    let _sync_guard = session.begin_sync(&project)?;
    record_project_sync_status(&db, &project, "syncing", None)?;
    let cancel = _sync_guard.cancel_flag();
    let result = async {
        let repo = github_sync_project_repo_inner(
            &db,
            &session,
            project.clone(),
            None,
            None,
            None,
            cancel.clone(),
        )
        .await?;
        let categories = github_sync_inner(&db, &session, project.clone(), cancel).await?;
        Ok::<_, AppError>(json!({"repository": repo, "categories": categories}))
    }
    .await;
    match result {
        Ok(value) => {
            record_project_sync_status(&db, &project, sync_result_status(&value), None)?;
            Ok(value)
        }
        Err(error) => {
            let _ = record_project_sync_status(
                &db,
                &project,
                sync_error_status(&error.code),
                Some(&error.message),
            );
            Err(error)
        }
    }
}

#[tauri::command]
pub async fn github_sync_all(
    db: tauri::State<'_, Database>,
    session: tauri::State<'_, Session>,
) -> AppResult<Value> {
    let _all_guard = session.begin_sync_all()?;
    let projects = db.with_connection(|c| {
        let mut stmt =
            c.prepare("SELECT id FROM projects WHERE repository_url IS NOT NULL ORDER BY id")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    })?;
    let mut results = Vec::new();
    for project in projects {
        if session.cancel_sync_all.load(Ordering::SeqCst) {
            break;
        }
        let result = async {
            let guard = session.begin_sync_in_batch(&project)?;
            record_project_sync_status(&db, &project, "syncing", None)?;
            let cancel = guard.cancel_flag();
            let repository = github_sync_project_repo_inner(
                &db,
                &session,
                project.clone(),
                None,
                None,
                None,
                cancel.clone(),
            )
            .await?;
            let categories = github_sync_inner(&db, &session, project.clone(), cancel).await?;
            drop(guard);
            Ok::<_, AppError>(json!({"repository": repository, "categories": categories}))
        }
        .await;
        match result {
            Ok(value) => {
                record_project_sync_status(&db, &project, sync_result_status(&value), None)?;
                results.push(json!({"project": project, "ok": true, "result": value}));
            }
            Err(error) => {
                let status = sync_error_status(&error.code);
                let _ = record_project_sync_status(&db, &project, status, Some(&error.message));
                results.push(json!({"project": project, "ok": false, "status": status, "error": error.message}));
            }
        }
    }
    Ok(json!({
        "results": results,
        "cancelled": session.cancel_sync_all.load(Ordering::SeqCst)
    }))
}

#[tauri::command]
pub fn github_cancel_sync(
    session: tauri::State<'_, Session>,
    project: Option<String>,
    all: Option<bool>,
) -> AppResult<()> {
    if all == Some(true) {
        session.cancel_sync_all.store(true, Ordering::SeqCst);
        if let Some(cancel) = session
            .syncs
            .lock()
            .map_err(|_| err("Sesión no disponible."))?
            .values()
            .next()
        {
            cancel.store(true, Ordering::SeqCst);
        }
    }
    if let Some(project) = project {
        domain::id(&project)?;
        if let Some(cancel) = session
            .syncs
            .lock()
            .map_err(|_| err("Sesión no disponible."))?
            .get(&project)
        {
            cancel.store(true, Ordering::SeqCst);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_PROJECT: &str = "11111111-1111-4111-8111-111111111111";
    const FIXTURE_REPO_URL: &str = "https://github.com/acme/demo";
    const FIXTURE_REPO_KEY: &str = "acme/demo";

    fn fixture_pages(name: &str) -> Vec<Value> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/github")
            .join(name);
        let raw = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("no se pudo leer {}: {error}", path.display()));
        let document: Value = serde_json::from_str(&raw).expect("fixture JSON válido");
        document["pages"]
            .as_array()
            .unwrap_or_else(|| panic!("{name} debe contener pages[]"))
            .clone()
    }

    fn fixture_response(value: &Value) -> AppResult<FetchResponse> {
        let status = value["status"].as_u64().expect("status de fixture") as u16;
        let headers = &value["headers"];
        let etag = headers
            .get("etag")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let rate_remaining = headers
            .get("x-ratelimit-remaining")
            .and_then(Value::as_str)
            .and_then(|raw| raw.parse::<i64>().ok());
        let retry_after = headers.get("retry-after").and_then(Value::as_str);
        let has_next = parse_link_next(headers.get("link").and_then(Value::as_str));
        if status == 304 {
            return Ok(FetchResponse {
                etag,
                rate_remaining,
                body: None,
                has_next,
            });
        }
        if status != 200 {
            return Err(response_error(
                status,
                rate_remaining,
                retry_after.is_some(),
            ));
        }
        Ok(FetchResponse {
            etag,
            rate_remaining,
            body: value.get("body").cloned(),
            has_next,
        })
    }

    fn fixture_db() -> (Database, std::path::PathBuf) {
        let root =
            std::env::temp_dir().join(format!("formyx-github-fixtures-{}", domain::new_id()));
        std::fs::create_dir_all(&root).unwrap();
        let db = Database::open(&root.join("github.sqlite3")).unwrap();
        const WORKSPACE_ID: &str = "33333333-3333-4333-8333-333333333333";
        db.with_connection(|c| {
            c.execute("INSERT INTO workspaces(id,name) VALUES (?1,'GitHub fixtures')", [WORKSPACE_ID])?;
            c.execute(
                "INSERT INTO projects(id,workspace_id,name,prefix,repository_url) VALUES (?1,?2,'Demo','FIX',?3)",
                [FIXTURE_PROJECT, WORKSPACE_ID, FIXTURE_REPO_URL],
            )?;
            c.execute("INSERT INTO project_sequences(project_id) VALUES (?1)", [FIXTURE_PROJECT])?;
            Ok(())
        })
        .unwrap();
        (db, root)
    }

    fn fixture_cache_rows(db: &Database) -> Vec<Value> {
        db.with_connection(|c| {
            let mut stmt = c.prepare(
                "SELECT kind,remote_key,title,state,url,body,updated_at FROM github_cache WHERE project_id=?1 ORDER BY kind,remote_key",
            )?;
            let rows = stmt
                .query_map([FIXTURE_PROJECT], |row| {
                    Ok(json!({
                        "kind": row.get::<_, String>(0)?,
                        "key": row.get::<_, String>(1)?,
                        "title": row.get::<_, String>(2)?,
                        "state": row.get::<_, String>(3)?,
                        "url": row.get::<_, String>(4)?,
                        "body": row.get::<_, String>(5)?,
                        "updated": row.get::<_, String>(6)?,
                    }))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .unwrap()
    }

    fn fixture_sync_state(
        db: &Database,
        resource_key: &str,
    ) -> (Option<String>, String, Option<String>) {
        db.with_connection(|c| {
            Ok(c.query_row(
                "SELECT etag,last_status,last_error FROM github_sync_state WHERE project_id=?1 AND resource_key=?2",
                [FIXTURE_PROJECT, resource_key],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?)
        })
        .unwrap()
    }

    #[test]
    fn official_client_id_is_default_and_can_be_overridden() {
        assert_eq!(resolve_client_id(None), "Iv23lincGUt8C6F0BAJY");
        assert_eq!(resolve_client_id(Some("")), "Iv23lincGUt8C6F0BAJY");
        assert_eq!(
            resolve_client_id(Some("external-client-id")),
            "external-client-id"
        );
        assert!(github_oauth_enabled());
    }

    #[test]
    fn slow_down_respects_github_interval_and_adds_five_seconds() {
        assert_eq!(next_poll_interval(5, None), 10);
        assert_eq!(next_poll_interval(5, Some(10)), 10);
        assert_eq!(next_poll_interval(5, Some(7)), 10);
    }

    #[test]
    fn refresh_rotates_both_tokens_without_a_client_secret() {
        let mut credentials = Credentials {
            access_token: "old-access".into(),
            refresh_token: Some("old-refresh".into()),
            expires_at: None,
            refresh_expires_at: None,
            login: "octocat".into(),
            avatar: String::new(),
        };
        apply_refresh_response(
            &mut credentials,
            OAuthResponse {
                access_token: Some("new-access".into()),
                refresh_token: Some("new-refresh".into()),
                expires_in: Some(28_800),
                refresh_token_expires_in: Some(15_897_600),
                interval: None,
                error: None,
            },
        )
        .unwrap();

        assert_eq!(credentials.access_token, "new-access");
        assert_eq!(credentials.refresh_token.as_deref(), Some("new-refresh"));
        assert!(credentials.expires_at.is_some());
        assert!(credentials.refresh_expires_at.is_some());
    }

    #[test]
    fn refresh_requires_rotated_refresh_token() {
        let mut credentials = Credentials {
            access_token: "old-access".into(),
            refresh_token: Some("old-refresh".into()),
            expires_at: None,
            refresh_expires_at: None,
            login: "octocat".into(),
            avatar: String::new(),
        };
        assert!(apply_refresh_response(
            &mut credentials,
            OAuthResponse {
                access_token: Some("new-access".into()),
                refresh_token: None,
                expires_in: Some(28_800),
                refresh_token_expires_in: Some(15_897_600),
                interval: None,
                error: None,
            },
        )
        .is_err());
        assert_eq!(credentials.refresh_token.as_deref(), Some("old-refresh"));
    }

    #[test]
    fn stored_expiry_is_absolute_and_legacy_relative_expiry_migrates_once() {
        let expires_at = unix_now().saturating_add(3600);
        let credentials = Credentials {
            access_token: "access".into(),
            refresh_token: Some("refresh".into()),
            expires_at: Some(expires_at),
            refresh_expires_at: Some(expires_at + 10_000),
            login: "octocat".into(),
            avatar: String::new(),
        };
        let stored = StoredCredentials::from(&credentials);
        assert_eq!(stored.expires_at, Some(expires_at));
        assert_eq!(stored.expires_in, None);

        let legacy: StoredCredentials = serde_json::from_value(json!({
            "access_token":"legacy",
            "refresh_token":"legacy-refresh",
            "expires_in":3600,
            "refresh_expires_in":7200,
            "login":"octocat",
            "avatar":""
        }))
        .unwrap();
        let migrated = Credentials::from(legacy);
        assert_eq!(migrated.expires_at, Some(0));
        assert_eq!(migrated.refresh_expires_at, None);
        let serialized = serde_json::to_value(StoredCredentials::from(&migrated)).unwrap();
        assert!(serialized["expires_at"].as_u64().is_some());
        assert!(serialized.get("expires_in").is_none());
    }

    #[test]
    fn identical_project_names_do_not_block_unique_prefix_assignment() {
        let stem = "DEVFL";
        let mut prefix = stem.to_owned();
        let mut suffix = 2;
        let mut tried = Vec::new();
        while ["DEVFL", "DEVFL2"].contains(&prefix.as_str()) {
            tried.push(prefix);
            prefix = format!("{stem}{suffix}");
            suffix += 1;
            assert!(suffix <= 100);
        }
        assert_eq!(prefix, "DEVFL3");
        assert_eq!(tried.len(), 2);
    }

    #[test]
    fn only_github() {
        assert_eq!(
            parse_repo("git@github.com:owner/repo.git").unwrap(),
            ("owner".into(), "repo".into())
        );
        for bad in [
            "https://evil.com/o/r",
            "https://github.com/o/../r",
            "o/r?x=1",
            "o/r%2Ffoo",
        ] {
            assert!(parse_repo(bad).is_err());
        }
    }

    #[test]
    fn validates_commit_urls() {
        assert_eq!(
            parse_commit_url("https://github.com/programmerbaez/AegisLab/commit/1234567890abcdef")
                .unwrap(),
            (
                "programmerbaez".into(),
                "AegisLab".into(),
                "1234567890abcdef".into()
            )
        );
        assert!(parse_commit_url("https://gitlab.com/a/b/commit/1234567").is_err());
        assert!(parse_commit_url("https://github.com/a/b/commit/xyz").is_err());
    }

    #[test]
    fn sync_lock_remains_exclusive_after_cancel_until_guard_drops() {
        let session = Session::default();
        let guard = session.begin_sync("project").unwrap();
        guard.cancel.store(true, Ordering::SeqCst);
        assert!(session.begin_sync("project").is_err());
        drop(guard);
        assert!(session.begin_sync("project").is_ok());
    }

    #[test]
    fn sync_lock_excludes_different_projects() {
        let session = Session::default();
        let guard = session.begin_sync("one").unwrap();
        assert!(session.begin_sync("two").is_err());
        drop(guard);
        assert!(session.begin_sync("two").is_ok());
    }

    #[test]
    fn sync_all_guard_excludes_another_batch_and_resets_cancellation() {
        let session = Session::default();
        let guard = session.begin_sync_all().unwrap();
        session.cancel_sync_all.store(true, Ordering::SeqCst);
        assert!(session.begin_sync_all().is_err());
        drop(guard);
        assert!(!session.cancel_sync_all.load(Ordering::SeqCst));
        assert!(session.begin_sync_all().is_ok());
    }

    #[test]
    fn cancellation_check_reports_cancelled_flag() {
        let flag = AtomicBool::new(false);
        assert!(check_cancel(&flag).is_ok());
        flag.store(true, Ordering::SeqCst);
        assert!(check_cancel(&flag).is_err());
    }

    #[test]
    fn retries_only_transient_or_explicit_rate_limit_responses() {
        assert_eq!(retry_delay(404, None, None, None, 0), None);
        assert_eq!(
            retry_delay(403, None, Some(SystemTime::now()), Some(25), 0),
            None
        );
        assert_eq!(
            retry_delay(403, None, Some(SystemTime::now()), Some(0), 0),
            Some(Duration::ZERO)
        );
        assert_eq!(
            retry_delay(403, Some(Duration::from_secs(3)), None, Some(10), 0),
            Some(Duration::from_secs(3))
        );
        assert_eq!(
            retry_delay(429, None, None, None, 0),
            Some(Duration::from_secs(1))
        );
        assert_eq!(retry_delay(503, None, None, None, MAX_RETRIES), None);
        assert_eq!(
            retry_delay(429, parse_retry_after(Some("99999")), None, None, 0),
            Some(MAX_RETRY_WAIT)
        );
    }

    #[test]
    fn cache_page_upserts_preserve_unseen_remote_items() {
        let mut conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE github_cache(id TEXT PRIMARY KEY,project_id TEXT,kind TEXT,remote_key TEXT,title TEXT,state TEXT,url TEXT,body TEXT,updated_at TEXT,UNIQUE(project_id,kind,remote_key));").unwrap();
        conn.execute("INSERT INTO github_cache VALUES ('old','p','issues','owner/repo:1','Old title','','','','2026-01-01')", []).unwrap();
        conn.execute("INSERT INTO github_cache VALUES ('keep','p','issues','owner/repo:2','Keep','','','','2026-01-01')", []).unwrap();
        let tx = conn.transaction().unwrap();
        let count = upsert_cache_items(
            &tx,
            "p",
            vec![Item {
                kind: "issues".into(),
                key: "owner/repo:1".into(),
                title: "Updated title".into(),
                state: "closed".into(),
                url: String::new(),
                body: String::new(),
                updated: "2026-02-01".into(),
            }],
        )
        .unwrap();
        tx.commit().unwrap();
        assert_eq!(count, 1);
        assert_eq!(
            conn.query_row(
                "SELECT title FROM github_cache WHERE remote_key='owner/repo:1'",
                [],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
            "Updated title"
        );
        assert_eq!(
            conn.query_row(
                "SELECT count(*) FROM github_cache WHERE project_id='p'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            2
        );
    }

    #[test]
    fn sync_state_errors_keep_success_timestamp_and_etag() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE github_sync_state(id TEXT, project_id TEXT, resource_key TEXT, etag TEXT, last_synced_at TEXT, last_status TEXT, last_error TEXT, UNIQUE(project_id,resource_key));").unwrap();
        upsert_sync_state(&conn, "p", "issues:page:1", Some("tag-v1"), "ok", None).unwrap();
        let synced: String = conn
            .query_row(
                "SELECT last_synced_at FROM github_sync_state WHERE project_id='p'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        upsert_sync_state(&conn, "p", "issues:page:1", None, "error", Some("failed")).unwrap();
        let (etag, after, status): (Option<String>, Option<String>, String) = conn.query_row(
            "SELECT etag,last_synced_at,last_status FROM github_sync_state WHERE project_id='p'", [], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))
        ).unwrap();
        assert_eq!(etag.as_deref(), Some("tag-v1"));
        assert_eq!(after.as_deref(), Some(synced.as_str()));
        assert_eq!(status, "error");
        upsert_sync_state(
            &conn,
            "p",
            "issues:page:1",
            Some("tag-v2"),
            "not_modified",
            None,
        )
        .unwrap();
        let (etag, after): (Option<String>, Option<String>) = conn
            .query_row(
                "SELECT etag,last_synced_at FROM github_sync_state WHERE project_id='p'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(etag.as_deref(), Some("tag-v2"));
        assert!(after.unwrap() >= synced);
    }

    #[test]
    fn github_fixtures_parse_paginated_resources_and_keep_cache_on_304() {
        let (db, root) = fixture_db();
        let fixtures: [(&str, &str, Vec<(&str, &str)>); 4] = [
            (
                "issues",
                "issues.json",
                vec![
                    ("acme/demo:11", "Error al iniciar sesión"),
                    ("acme/demo:13", "Mejorar documentación"),
                ],
            ),
            (
                "pulls",
                "pull-requests.json",
                vec![
                    ("acme/demo:21", "Corregir inicio de sesión"),
                    ("acme/demo:22", "Actualizar dependencias"),
                ],
            ),
            (
                "commits",
                "commits.json",
                vec![
                    (
                        "acme/demo:1111111111111111111111111111111111111111",
                        "feat: añadir inicio de sesión",
                    ),
                    (
                        "acme/demo:2222222222222222222222222222222222222222",
                        "fix: ajustar pruebas",
                    ),
                ],
            ),
            (
                "branches",
                "branches.json",
                vec![
                    ("acme/demo:feature/login", "feature/login"),
                    ("acme/demo:main", "main"),
                ],
            ),
        ];

        for (kind, fixture_name, expected) in fixtures {
            let pages = fixture_pages(fixture_name);
            assert_eq!(pages.len(), 2, "{fixture_name} debe tener dos páginas");
            let mut page = 1u32;
            let mut counts = Vec::new();
            let mut etags = Vec::new();
            loop {
                let index = (page - 1) as usize;
                let response = fixture_response(&pages[index]).unwrap();
                etags.push(response.etag.clone());
                assert_eq!(
                    response.has_next,
                    Some(page == 1),
                    "{fixture_name} página {page}"
                );
                let resource_key = format!("{kind}:page:{page}");
                let outcome = apply_category_page(
                    &db,
                    FIXTURE_PROJECT,
                    FIXTURE_REPO_URL,
                    FIXTURE_REPO_KEY,
                    kind,
                    &resource_key,
                    &response,
                )
                .unwrap();
                let count = match &outcome {
                    CategoryPageOutcome::Items { count, has_more } => {
                        assert_eq!(*has_more, page == 1, "{fixture_name} página {page}");
                        *count
                    }
                    other => panic!("resultado inesperado en {fixture_name}: {other:?}"),
                };
                counts.push(count);
                match category_next_page(page, &outcome) {
                    CategoryNextPage::Continue => page += 1,
                    CategoryNextPage::Done => break,
                    other => panic!("siguiente página inesperada en {fixture_name}: {other:?}"),
                }
            }
            assert_eq!(
                page, 2,
                "{fixture_name} debe detenerse en la segunda página"
            );
            assert_eq!(counts, vec![1, 1], "{fixture_name}");
            for (index, expected_etag) in etags.iter().enumerate() {
                let resource_key = format!("{kind}:page:{}", index + 1);
                let (etag, status, _) = fixture_sync_state(&db, &resource_key);
                assert_eq!(
                    etag.as_ref(),
                    expected_etag.as_ref(),
                    "{fixture_name} {resource_key}"
                );
                assert_eq!(status, "ok");
            }
            let cached = fixture_cache_rows(&db)
                .into_iter()
                .filter(|row| row["kind"] == kind)
                .map(|row| {
                    (
                        row["key"].as_str().unwrap().to_owned(),
                        row["title"].as_str().unwrap().to_owned(),
                    )
                })
                .collect::<Vec<_>>();
            let expected = expected
                .into_iter()
                .map(|(key, title)| (key.to_owned(), title.to_owned()))
                .collect::<Vec<_>>();
            assert_eq!(cached, expected, "{fixture_name}");
        }

        let commit_pages = fixture_pages("commits.json");
        let commit =
            parse_commit_value(&commit_pages[0]["body"][0], FIXTURE_REPO_KEY, "main", false)
                .expect("el fixture de commits debe ser válido");
        assert_eq!(commit.message, "feat: añadir inicio de sesión");
        assert_eq!(commit.author_name, "Ana Pérez");
        assert_eq!(commit.author_login, "ana");

        let before_not_modified = fixture_cache_rows(&db);
        assert_eq!(before_not_modified.len(), 8);
        let not_modified = fixture_response(&json!({
            "status": 304,
            "headers": {"etag": "\"issues-page-1-v1\""}
        }))
        .unwrap();
        let outcome = apply_category_page(
            &db,
            FIXTURE_PROJECT,
            FIXTURE_REPO_URL,
            FIXTURE_REPO_KEY,
            "issues",
            "issues:page:1",
            &not_modified,
        )
        .unwrap();
        assert_eq!(outcome, CategoryPageOutcome::NotModified);
        assert_eq!(fixture_cache_rows(&db), before_not_modified);
        let (etag, status, error) = fixture_sync_state(&db, "issues:page:1");
        assert_eq!(etag.as_deref(), Some("\"issues-page-1-v1\""));
        assert_eq!(status, "not_modified");
        assert_eq!(error, None);

        drop(db);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn github_fixture_errors_and_rate_limits_preserve_cached_data() {
        let (db, root) = fixture_db();
        for (kind, fixture_name) in [
            ("issues", "issues.json"),
            ("pulls", "pull-requests.json"),
            ("commits", "commits.json"),
            ("branches", "branches.json"),
        ] {
            let pages = fixture_pages(fixture_name);
            let response = fixture_response(&pages[0]).unwrap();
            let resource_key = format!("{kind}:page:1");
            let outcome = apply_category_page(
                &db,
                FIXTURE_PROJECT,
                FIXTURE_REPO_URL,
                FIXTURE_REPO_KEY,
                kind,
                &resource_key,
                &response,
            )
            .unwrap();
            assert!(matches!(outcome, CategoryPageOutcome::Items { .. }));
        }
        let before = fixture_cache_rows(&db);
        assert_eq!(before.len(), 4);

        let rate_limit = fixture_response(&json!({
            "status": 403,
            "headers": {
                "x-ratelimit-remaining": "0",
                "x-ratelimit-reset": "1767225600"
            },
            "body": {"message": "API rate limit exceeded"}
        }))
        .unwrap_err();
        assert_eq!(rate_limit.code, "rate_limit");
        apply_category_error(&db, FIXTURE_PROJECT, "issues:page:1", &rate_limit).unwrap();
        assert_eq!(fixture_cache_rows(&db), before);
        let (etag, status, error) = fixture_sync_state(&db, "issues:page:1");
        assert_eq!(etag.as_deref(), Some("\"issues-page-1-v1\""));
        assert_eq!(status, "error");
        assert!(error.unwrap_or_default().contains("Límite"));

        let too_many = fixture_response(&json!({
            "status": 429,
            "headers": {"retry-after": "60"},
            "body": {"message": "slow down"}
        }))
        .unwrap_err();
        assert_eq!(too_many.code, "rate_limit");

        let server_error = fixture_response(&json!({
            "status": 500,
            "headers": {},
            "body": {"message": "Internal Server Error"}
        }))
        .unwrap_err();
        assert_eq!(server_error.code, "github");
        apply_category_error(&db, FIXTURE_PROJECT, "pulls:page:1", &server_error).unwrap();
        assert_eq!(fixture_cache_rows(&db), before);
        let (etag, status, _) = fixture_sync_state(&db, "pulls:page:1");
        assert_eq!(etag.as_deref(), Some("\"pulls-page-1-v1\""));
        assert_eq!(status, "error");

        assert_eq!(
            fixture_response(&json!({"status": 401, "headers": {}, "body": {}}))
                .unwrap_err()
                .code,
            "auth_required"
        );
        assert_eq!(
            fixture_response(&json!({
                "status": 403,
                "headers": {"x-ratelimit-remaining": "10"},
                "body": {}
            }))
            .unwrap_err()
            .code,
            "permission"
        );
        assert_eq!(
            fixture_response(&json!({"status": 404, "headers": {}, "body": {}}))
                .unwrap_err()
                .code,
            "remote_unavailable"
        );

        drop(db);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn github_category_limit_stops_items_and_not_modified_pages() {
        assert_eq!(
            category_next_page(
                1,
                &CategoryPageOutcome::Items {
                    count: 1,
                    has_more: true
                }
            ),
            CategoryNextPage::Continue
        );
        assert_eq!(
            category_next_page(
                MAX_CATEGORY_PAGES,
                &CategoryPageOutcome::Items {
                    count: 1,
                    has_more: true
                }
            ),
            CategoryNextPage::LimitReached
        );
        assert_eq!(
            category_next_page(MAX_CATEGORY_PAGES, &CategoryPageOutcome::NotModified),
            CategoryNextPage::LimitReached
        );
        assert_eq!(
            category_next_page(
                1,
                &CategoryPageOutcome::Items {
                    count: 1,
                    has_more: false
                }
            ),
            CategoryNextPage::Done
        );
        assert_eq!(
            category_next_page(1, &CategoryPageOutcome::InvalidFormat("formato".into())),
            CategoryNextPage::Done
        );

        let (db, root) = fixture_db();
        db.with_connection(|c| {
            upsert_sync_state(
                c,
                FIXTURE_PROJECT,
                "issues:page:1",
                Some("\"issues-page-1-v1\""),
                "ok",
                None,
            )
        })
        .unwrap();
        let warning =
            apply_category_limit(&db, FIXTURE_PROJECT, "issues", "issues:page:1").unwrap();
        assert!(warning.contains("límite local"));
        let (etag, status, error) = fixture_sync_state(&db, "issues:page:1");
        assert_eq!(etag.as_deref(), Some("\"issues-page-1-v1\""));
        assert_eq!(status, "partial");
        assert!(error.unwrap_or_default().contains("límite local"));

        drop(db);
        let _ = std::fs::remove_dir_all(root);
    }
}

// GitHub Projects v2, GraphQL read-only. A project can belong to a user or organization.
#[tauri::command]
pub async fn github_project(
    session: tauri::State<'_, Session>,
    owner: String,
    number: i32,
    organization: bool,
) -> AppResult<Value> {
    let owner = owner.trim().to_owned();
    if owner.is_empty()
        || owner.len() > 100
        || !owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        || number < 1
    {
        return Err(err("Propietario o número de proyecto inválido."));
    }
    let token = session.token()?.ok_or_else(|| {
        err("GitHub Projects requiere una sesión con permisos de lectura de proyectos.")
    })?;
    background(move || {
        let client = client()?;
        let kind = if organization { "organization" } else { "user" };
        let query = format!(
            r#"query($owner:String!,$number:Int!,$cursor:String){{ {kind}(login:$owner){{ projectV2(number:$number){{ title url closed items(first:100,after:$cursor){{ pageInfo{{hasNextPage endCursor}} nodes{{ id fieldValueByName(name:"Status"){{... on ProjectV2ItemFieldSingleSelectValue{{name}}}} content{{ ... on DraftIssue{{title}} ... on Issue{{title url}} ... on PullRequest{{title url}} }} }} }} }} }} }}"#
        );
        let mut cursor = Value::Null;
        let mut items = Vec::new();
        let mut title = String::new();
        let mut url = String::new();
        let mut partial = false;
        for page in 1..=3 {
            let response = client
                .post("https://api.github.com/graphql")
                .bearer_auth(&token)
                .json(&json!({"query": query, "variables": {"owner": owner, "number": number, "cursor": cursor}}))
                .send()
                .map_err(|_| err("No se pudo consultar GitHub Projects."))?;
            if !response.status().is_success() {
                return Err(err(
                    "GitHub Projects rechazó la consulta. Comprueba los permisos.",
                ));
            }
            let mut bytes = Vec::new();
            response
                .take(10_000_001)
                .read_to_end(&mut bytes)
                .map_err(|_| err("Respuesta incompleta."))?;
            if bytes.len() > 10_000_000 {
                return Err(err("Respuesta demasiado grande."));
            }
            let v: Value =
                serde_json::from_slice(&bytes).map_err(|_| err("Respuesta GraphQL inválida."))?;
            if v["errors"]
                .as_array()
                .map(|a| !a.is_empty())
                .unwrap_or(false)
            {
                return Err(err(
                    "GitHub Projects devolvió un error. Verifica propietario, tipo, número y permisos de lectura.",
                ));
            }
            let p = &v["data"][kind]["projectV2"];
            if p.is_null() {
                return Err(err("Proyecto no encontrado."));
            }
            title = string(p, "title");
            url = string(p, "url");
            let nodes = p["items"]["nodes"]
                .as_array()
                .ok_or_else(|| err("Formato de proyecto inesperado."))?;
            for row in nodes {
                items.push(json!({
                    "id": row["id"],
                    "title": row["content"]["title"].as_str().unwrap_or("Restricted item"),
                    "url": row["content"]["url"],
                    "status": row["fieldValueByName"]["name"]
                }));
            }
            if p["items"]["pageInfo"]["hasNextPage"].as_bool() != Some(true) {
                break;
            }
            cursor = p["items"]["pageInfo"]["endCursor"].clone();
            if cursor.is_null() {
                break;
            }
            if page == 3 {
                partial = true;
            }
        }
        Ok(json!({"title": title, "url": url, "items": items, "partial": partial}))
    })
    .await
}
