//! Actualizaciones manuales desde los releases públicos de GitHub con verificación SHA-256.
use crate::{
    database::Database,
    errors::{AppError, AppResult},
};
use reqwest::blocking::{Client, Response};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

const REPOSITORY: &str = "programmerbaez/Formyx";
const RELEASE_PAGE_PREFIX: &str = "https://github.com/programmerbaez/Formyx/releases/";
const RELEASES_API: &str = "https://api.github.com/repos/programmerbaez/Formyx/releases/latest";
const MAX_JSON_BYTES: u64 = 2 * 1024 * 1024;
const MAX_CHECKSUM_BYTES: u64 = 256 * 1024;
const MAX_ASSET_BYTES: u64 = 600 * 1024 * 1024;
const MAX_NOTES_CHARS: usize = 20_000;

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn platform() -> &'static str {
    std::env::consts::OS
}

fn arch() -> &'static str {
    std::env::consts::ARCH
}

fn target_triple() -> &'static str {
    match (platform(), arch()) {
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        ("windows", "aarch64") => "aarch64-pc-windows-msvc",
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
        _ => "unsupported",
    }
}

fn error(message: &str) -> AppError {
    AppError::new("updates", message)
}

fn network_error(_: reqwest::Error) -> AppError {
    AppError::new("offline", "No fue posible contactar a GitHub.")
}

fn read_error(_: std::io::Error) -> AppError {
    AppError::new("offline", "La descarga desde GitHub se interrumpió.")
}

fn allowed_host(host: &str) -> bool {
    matches!(
        host,
        "github.com"
            | "api.github.com"
            | "objects.githubusercontent.com"
            | "release-assets.githubusercontent.com"
            | "github-releases.githubusercontent.com"
    )
}

fn client() -> AppResult<Client> {
    Client::builder()
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 {
                return attempt.stop();
            }
            let url = attempt.url();
            if url.scheme() == "https"
                && url.host_str().is_some_and(allowed_host)
                && url.port().map_or(true, |port| port == 443)
                && url.username().is_empty()
                && url.password().is_none()
            {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .user_agent(concat!("Formyx/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| error("No se pudo preparar la conexión con GitHub."))
}

fn safe_asset_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 180
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

fn is_checksum_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".sha256") || (lower.starts_with("sha256sums") && lower.ends_with(".txt"))
}

fn classify_asset(name: &str) -> Option<(&'static str, &'static str, &'static str)> {
    let lower = name.to_ascii_lowercase();
    let (platform, kind) = if lower.ends_with(".dmg") {
        ("macos", "dmg")
    } else if lower.ends_with(".pkg") {
        ("macos", "pkg")
    } else if lower.ends_with(".exe") {
        ("windows", "exe")
    } else if lower.ends_with(".msi") {
        ("windows", "msi")
    } else if lower.ends_with(".deb") {
        ("linux", "deb")
    } else if lower.ends_with(".rpm") {
        ("linux", "rpm")
    } else if lower.ends_with(".appimage") {
        ("linux", "appimage")
    } else {
        return None;
    };
    let arch = if lower.contains("aarch64") || lower.contains("arm64") {
        "aarch64"
    } else if lower.contains("universal") {
        "universal"
    } else if lower.contains("x86_64") || lower.contains("x64") || lower.contains("amd64") {
        "x86_64"
    } else {
        "any"
    };
    Some((platform, arch, kind))
}

fn valid_download_url(value: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(value) else {
        return false;
    };
    url.scheme() == "https"
        && url.host_str().is_some_and(allowed_host)
        && url.port().map_or(true, |port| port == 443)
        && url.username().is_empty()
        && url.password().is_none()
        && url
            .path()
            .starts_with(&format!("/{REPOSITORY}/releases/download/"))
}

fn valid_release_page(value: &str) -> bool {
    value.starts_with(RELEASE_PAGE_PREFIX)
        && value.len() <= 300
        && !value
            .bytes()
            .any(|byte| byte.is_ascii_whitespace() || matches!(byte, b'"' | b'<' | b'>'))
}

fn normalize_sha256(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.len() != 64 || !trimmed.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(trimmed.to_ascii_lowercase())
}

fn parse_digest(value: &str) -> Option<String> {
    normalize_sha256(value.strip_prefix("sha256:")?)
}

fn parse_sha256sums(text: &str) -> HashMap<String, String> {
    let mut sums = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(file)) = (parts.next(), parts.next()) else {
            continue;
        };
        let file = file.trim_start_matches('*').trim_start_matches("./");
        if let Some(hash) = normalize_sha256(hash) {
            if safe_asset_name(file) {
                sums.entry(file.to_owned()).or_insert(hash);
            }
        }
    }
    sums
}

fn parse_checksum_text(text: &str, file_name: &str) -> Option<String> {
    parse_sha256sums(text).get(file_name).cloned().or_else(|| {
        let first = text.split_whitespace().next()?;
        normalize_sha256(first)
    })
}

#[derive(Clone, Debug)]
struct ReleaseAsset {
    name: String,
    size: u64,
    url: String,
    digest: Option<String>,
}

fn release_assets(release: &Value) -> Vec<ReleaseAsset> {
    let mut assets = Vec::new();
    let Some(items) = release["assets"].as_array() else {
        return assets;
    };
    for item in items {
        let name = item["name"].as_str().unwrap_or("").trim().to_owned();
        let url = item["browser_download_url"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_owned();
        if !safe_asset_name(&name) || !valid_download_url(&url) {
            continue;
        }
        let digest = item["digest"].as_str().and_then(parse_digest);
        assets.push(ReleaseAsset {
            name,
            size: item["size"].as_u64().unwrap_or(0),
            url,
            digest,
        });
    }
    assets
}

fn is_rate_limited(status: u16, response: &Response) -> bool {
    if status == 429 {
        return true;
    }
    if status == 403 {
        let remaining = response
            .headers()
            .get("x-ratelimit-remaining")
            .and_then(|value| value.to_str().ok());
        return remaining == Some("0") || response.headers().contains_key("retry-after");
    }
    false
}

fn get_json(client: &Client, url: &str) -> AppResult<Value> {
    let response = client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .map_err(network_error)?;
    let status = response.status().as_u16();
    if status == 404 {
        return Err(AppError::new(
            "no_release",
            "No hay releases publicados en GitHub.",
        ));
    }
    if is_rate_limited(status, &response) {
        return Err(AppError::new(
            "rate_limit",
            "Límite de la API de GitHub alcanzado. Inténtalo más tarde.",
        ));
    }
    if !(200..300).contains(&status) {
        return Err(AppError::new(
            "github",
            "GitHub devolvió un error al consultar las actualizaciones.",
        ));
    }
    let mut limited = response.take(MAX_JSON_BYTES + 1);
    let mut bytes = Vec::new();
    limited.read_to_end(&mut bytes).map_err(read_error)?;
    if bytes.len() as u64 > MAX_JSON_BYTES {
        return Err(error("La respuesta de GitHub es demasiado grande."));
    }
    serde_json::from_slice(&bytes).map_err(|_| error("La respuesta de GitHub no es válida."))
}

fn fetch_text(client: &Client, url: &str, limit: u64) -> AppResult<String> {
    let response = client.get(url).send().map_err(network_error)?;
    let status = response.status().as_u16();
    if is_rate_limited(status, &response) {
        return Err(AppError::new(
            "rate_limit",
            "Límite de la API de GitHub alcanzado. Inténtalo más tarde.",
        ));
    }
    if !(200..300).contains(&status) {
        return Err(error("No se pudo descargar la suma SHA-256 del release."));
    }
    let mut limited = response.take(limit + 1);
    let mut bytes = Vec::new();
    limited.read_to_end(&mut bytes).map_err(read_error)?;
    if bytes.len() as u64 > limit {
        return Err(error("El archivo de sumas SHA-256 es demasiado grande."));
    }
    String::from_utf8(bytes).map_err(|_| error("El archivo de sumas SHA-256 no es válido."))
}

fn collect_checksums(
    client: &Client,
    assets: &[ReleaseAsset],
) -> AppResult<HashMap<String, String>> {
    let mut sums = HashMap::new();
    for asset in assets {
        if let Some(digest) = &asset.digest {
            sums.entry(asset.name.clone())
                .or_insert_with(|| digest.clone());
        }
    }
    let app_names: Vec<&str> = assets
        .iter()
        .filter(|asset| classify_asset(&asset.name).is_some())
        .map(|asset| asset.name.as_str())
        .collect();
    let mut checksum_files: Vec<&ReleaseAsset> = assets
        .iter()
        .filter(|asset| is_checksum_file(&asset.name))
        .collect();
    checksum_files.sort_by_key(|asset| {
        if asset.name.to_ascii_lowercase().starts_with("sha256sums") {
            0
        } else {
            1
        }
    });
    for file in checksum_files {
        if !app_names.is_empty() && app_names.iter().all(|name| sums.contains_key(*name)) {
            break;
        }
        let text = fetch_text(client, &file.url, MAX_CHECKSUM_BYTES)?;
        let lower = file.name.to_ascii_lowercase();
        if lower.starts_with("sha256sums") {
            for (name, hash) in parse_sha256sums(&text) {
                sums.entry(name).or_insert(hash);
            }
        } else if let Some(name) = file.name.strip_suffix(".sha256") {
            if let Some(hash) = parse_checksum_text(&text, name) {
                sums.entry(name.to_owned()).or_insert(hash);
            }
        }
    }
    Ok(sums)
}

fn version_from_tag(tag: &str) -> &str {
    tag.strip_prefix('v')
        .or_else(|| tag.strip_prefix('V'))
        .unwrap_or(tag)
}

fn parse_version(input: &str) -> Option<(Vec<u64>, String)> {
    let raw = input.trim();
    if raw.is_empty() || raw.len() > 64 {
        return None;
    }
    let raw = raw.trim_start_matches('v').trim_start_matches('V');
    let without_build = raw.split('+').next().unwrap_or(raw);
    let (core, pre) = match without_build.split_once('-') {
        Some((core, pre)) => (core, pre.to_owned()),
        None => (without_build, String::new()),
    };
    if pre.len() > 32
        || !pre
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".-".contains(&byte))
    {
        return None;
    }
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() < 2 || parts.len() > 4 {
        return None;
    }
    let mut numbers = Vec::with_capacity(parts.len());
    for part in parts {
        if part.is_empty() || part.len() > 6 || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        numbers.push(part.parse::<u64>().ok()?);
    }
    Some((numbers, pre))
}

fn version_newer(latest: &str, current: &str) -> bool {
    let (Some((latest, latest_pre)), Some((current, current_pre))) =
        (parse_version(latest), parse_version(current))
    else {
        return false;
    };
    let length = latest.len().max(current.len());
    for index in 0..length {
        let left = latest.get(index).copied().unwrap_or(0);
        let right = current.get(index).copied().unwrap_or(0);
        if left != right {
            return left > right;
        }
    }
    match (latest_pre.is_empty(), current_pre.is_empty()) {
        (true, false) => true,
        (false, true) => false,
        (true, true) => false,
        (false, false) => latest_pre > current_pre,
    }
}

fn hex_digest(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn sha256_hex_file(path: &Path) -> AppResult<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex_digest(&hasher.finalize()))
}

fn latest_release(client: &Client) -> AppResult<Value> {
    get_json(client, RELEASES_API)
}

fn display_release(
    release: &Value,
    assets: &[ReleaseAsset],
    checksums: &HashMap<String, String>,
    platform: &str,
    arch: &str,
) -> AppResult<Value> {
    let tag = release["tag_name"].as_str().unwrap_or("").trim();
    if tag.is_empty()
        || tag.len() > 64
        || !tag
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".-_".contains(&byte))
    {
        return Err(error("La etiqueta del release no es válida."));
    }
    let latest = version_from_tag(tag);
    if parse_version(latest).is_none() {
        return Err(error(
            "La etiqueta del release no contiene una versión válida.",
        ));
    }
    let current = current_version();
    let available = version_newer(latest, current);
    let notes: String = release["body"]
        .as_str()
        .unwrap_or("")
        .trim()
        .chars()
        .take(MAX_NOTES_CHARS)
        .collect();
    let html_url = release["html_url"]
        .as_str()
        .map(str::trim)
        .filter(|value| valid_release_page(value))
        .unwrap_or("");
    let mut list: Vec<Value> = assets
        .iter()
        .filter_map(|asset| {
            let (asset_platform, asset_arch, kind) = classify_asset(&asset.name)?;
            let sha256 = asset
                .digest
                .clone()
                .or_else(|| checksums.get(&asset.name).cloned());
            let recommended =
                asset_platform == platform && (asset_arch == arch || asset_arch == "universal");
            Some(json!({
                "name": asset.name,
                "size": asset.size,
                "platform": asset_platform,
                "arch": asset_arch,
                "kind": kind,
                "sha256": sha256,
                "recommended": recommended,
            }))
        })
        .collect();
    list.sort_by(|left, right| {
        let left_recommended = left["recommended"].as_bool().unwrap_or(false);
        let right_recommended = right["recommended"].as_bool().unwrap_or(false);
        right_recommended
            .cmp(&left_recommended)
            .then_with(|| left["name"].as_str().cmp(&right["name"].as_str()))
    });
    Ok(json!({
        "currentVersion": current,
        "platform": platform,
        "arch": arch,
        "target": target_triple(),
        "latestVersion": latest,
        "tag": tag,
        "available": available,
        "name": release["name"].as_str().filter(|value| !value.trim().is_empty()).map(str::trim).unwrap_or(tag),
        "notes": notes,
        "publishedAt": release["published_at"].as_str().unwrap_or(""),
        "htmlUrl": html_url,
        "assets": list,
    }))
}

pub(crate) fn updates_dir(db: &Database) -> AppResult<PathBuf> {
    let dir = db
        .path()
        .parent()
        .ok_or_else(|| error("Ruta de datos inválida."))?
        .join("updates");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn download_asset(dir: &Path, requested: &str) -> AppResult<Value> {
    let client = client()?;
    let release = latest_release(&client)?;
    let assets = release_assets(&release);
    let target = assets
        .iter()
        .find(|asset| asset.name == requested)
        .cloned()
        .ok_or_else(|| error("El archivo no pertenece al último release publicado."))?;
    if classify_asset(&target.name).is_none() || is_checksum_file(&target.name) {
        return Err(error(
            "El archivo no es un artefacto de actualización admitido.",
        ));
    }
    if target.size > MAX_ASSET_BYTES {
        return Err(error("El archivo supera el tamaño máximo admitido."));
    }
    let checksums = collect_checksums(&client, &assets)?;
    let expected = target
        .digest
        .clone()
        .or_else(|| checksums.get(&target.name).cloned())
        .ok_or_else(|| {
            AppError::new(
                "checksum",
                "El release no publica una suma SHA-256 para este archivo.",
            )
        })?;
    let final_path = dir.join(&target.name);
    if final_path.is_file() {
        if let Ok(existing) = sha256_hex_file(&final_path) {
            if existing == expected {
                let bytes = std::fs::metadata(&final_path)?.len();
                return Ok(json!({
                    "name": target.name,
                    "path": final_path.to_string_lossy(),
                    "bytes": bytes,
                    "sha256": existing,
                    "verified": true,
                    "alreadyDownloaded": true,
                }));
            }
        }
    }
    let part_path = dir.join(format!("{}.part", target.name));
    let _ = std::fs::remove_file(&part_path);
    let result = (|| -> AppResult<u64> {
        let mut response = client
            .get(&target.url)
            .header("Accept", "application/octet-stream")
            .send()
            .map_err(network_error)?;
        let status = response.status().as_u16();
        if status == 404 {
            return Err(error("El archivo del release ya no está disponible."));
        }
        if is_rate_limited(status, &response) {
            return Err(AppError::new(
                "rate_limit",
                "Límite de la API de GitHub alcanzado. Inténtalo más tarde.",
            ));
        }
        if !(200..300).contains(&status) {
            return Err(error("No se pudo descargar el archivo del release."));
        }
        let mut file = File::create(&part_path)?;
        let mut hasher = Sha256::new();
        let mut buffer = [0u8; 64 * 1024];
        let mut total: u64 = 0;
        loop {
            let read = response.read(&mut buffer).map_err(read_error)?;
            if read == 0 {
                break;
            }
            total += read as u64;
            if total > MAX_ASSET_BYTES {
                return Err(error("El archivo supera el tamaño máximo admitido."));
            }
            hasher.update(&buffer[..read]);
            file.write_all(&buffer[..read])?;
        }
        file.sync_all()?;
        drop(file);
        let actual = hex_digest(&hasher.finalize());
        if actual != expected {
            return Err(AppError::new(
                "checksum",
                "La verificación SHA-256 del archivo descargado no coincide. Se descartó la descarga.",
            ));
        }
        if final_path.exists() {
            std::fs::remove_file(&final_path)?;
        }
        std::fs::rename(&part_path, &final_path)?;
        Ok(total)
    })();
    match result {
        Ok(bytes) => Ok(json!({
            "name": target.name,
            "path": final_path.to_string_lossy(),
            "bytes": bytes,
            "sha256": expected,
            "verified": true,
            "alreadyDownloaded": false,
        })),
        Err(failure) => {
            let _ = std::fs::remove_file(&part_path);
            Err(failure)
        }
    }
}

async fn background<T: Send + 'static>(
    operation: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(operation)
        .await
        .map_err(|_| error("La operación se interrumpió."))?
}

#[tauri::command]
pub fn updates_current() -> Value {
    json!({
        "version": current_version(),
        "platform": platform(),
        "arch": arch(),
        "target": target_triple(),
    })
}

#[tauri::command]
pub async fn updates_check() -> AppResult<Value> {
    background(|| {
        let client = client()?;
        let release = latest_release(&client)?;
        let assets = release_assets(&release);
        let checksums = collect_checksums(&client, &assets)?;
        display_release(&release, &assets, &checksums, platform(), arch())
    })
    .await
}

#[tauri::command]
pub async fn updates_download(db: tauri::State<'_, Database>, asset: String) -> AppResult<Value> {
    let asset = asset.trim().to_owned();
    if !safe_asset_name(&asset) || is_checksum_file(&asset) {
        return Err(error("Nombre de archivo de actualización no válido."));
    }
    let dir = updates_dir(db.inner())?;
    background(move || download_asset(&dir, &asset)).await
}

#[tauri::command]
pub fn updates_open_release(url: String) -> AppResult<()> {
    let url = url.trim();
    if !valid_release_page(url) {
        return Err(error("URL de release no autorizada."));
    }
    open::that_detached(url).map_err(|_| error("No se pudo abrir el navegador predeterminado."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_semantically() {
        assert!(version_newer("1.1.0", "1.0.0"));
        assert!(version_newer("v2.0", "1.9.9"));
        assert!(!version_newer("1.1.0", "1.1.0"));
        assert!(!version_newer("1.0.9", "1.1.0"));
        assert!(version_newer("1.1.0", "1.1.0-beta.1"));
        assert!(!version_newer("1.1.0-beta.1", "1.1.0"));
        assert!(!version_newer("no-es-version", "1.0.0"));
        assert_eq!(parse_version("v1.1.0").unwrap().0, vec![1, 1, 0]);
        assert_eq!(version_from_tag("v1.1.0"), "1.1.0");
    }

    #[test]
    fn asset_names_and_hosts_are_restricted() {
        assert!(safe_asset_name("Formyx_1.1.0_x64-setup.exe"));
        assert!(!safe_asset_name("../Formyx.dmg"));
        assert!(!safe_asset_name("Formyx 1.1.0.dmg"));
        assert!(!safe_asset_name(".hidden"));
        assert!(valid_download_url(
            "https://github.com/programmerbaez/Formyx/releases/download/v1.1.0/Formyx_1.1.0_x64.dmg"
        ));
        assert!(!valid_download_url(
            "https://example.com/programmerbaez/Formyx/releases/download/v1.1.0/file.dmg"
        ));
        assert!(!valid_download_url(
            "http://github.com/programmerbaez/Formyx/releases/download/v1.1.0/file.dmg"
        ));
        assert!(!valid_download_url(
            "https://github.com/other/repo/releases/download/v1.1.0/file.dmg"
        ));
        assert!(valid_release_page(
            "https://github.com/programmerbaez/Formyx/releases/tag/v1.1.0"
        ));
        assert!(!valid_release_page(
            "https://github.com/other/repo/releases"
        ));
    }

    #[test]
    fn sha256sums_parse_common_formats() {
        let hash_a = "A".repeat(64);
        let hash_b = "b".repeat(64);
        let text = format!(
            "# sumas\n{hash_a}  Formyx_1.1.0_x64.dmg\n{hash_b} *formyx_1.1.0_amd64.deb\ninvalid line\n{hash_a}  ../escape"
        );
        let sums = parse_sha256sums(&text);
        assert_eq!(
            sums.get("Formyx_1.1.0_x64.dmg"),
            Some(&hash_a.to_ascii_lowercase())
        );
        assert_eq!(sums.get("formyx_1.1.0_amd64.deb"), Some(&hash_b));
        assert!(!sums.contains_key("../escape"));
        assert_eq!(
            parse_checksum_text(&format!("{}\n", "c".repeat(64)), "other.dmg"),
            Some("c".repeat(64))
        );
        assert_eq!(
            parse_digest(&format!("sha256:{}", "d".repeat(64))),
            Some("d".repeat(64))
        );
        assert_eq!(parse_digest("sha512:abc"), None);
    }

    #[test]
    fn release_display_detects_updates_and_recommends_platform_asset() {
        let release = json!({
            "tag_name": "v99.0.0",
            "name": "Formyx 99.0.0",
            "body": "Notas de la versión",
            "published_at": "2027-01-02T03:04:05Z",
            "html_url": "https://github.com/programmerbaez/Formyx/releases/tag/v99.0.0",
            "assets": [
                {
                    "name": "Formyx_99.0.0_x64.dmg",
                    "size": 1200,
                    "browser_download_url": "https://github.com/programmerbaez/Formyx/releases/download/v99.0.0/Formyx_99.0.0_x64.dmg",
                    "digest": format!("sha256:{}", "a".repeat(64))
                },
                {
                    "name": "Formyx_99.0.0_aarch64.dmg",
                    "size": 1300,
                    "browser_download_url": "https://github.com/programmerbaez/Formyx/releases/download/v99.0.0/Formyx_99.0.0_aarch64.dmg",
                    "digest": null
                },
                {
                    "name": "Formyx_99.0.0_x64-setup.exe",
                    "size": 1400,
                    "browser_download_url": "https://github.com/programmerbaez/Formyx/releases/download/v99.0.0/Formyx_99.0.0_x64-setup.exe",
                    "digest": null
                },
                {
                    "name": "formyx_99.0.0_amd64.deb",
                    "size": 1500,
                    "browser_download_url": "https://github.com/programmerbaez/Formyx/releases/download/v99.0.0/formyx_99.0.0_amd64.deb",
                    "digest": null
                },
                {
                    "name": "Formyx_99.0.0_amd64.AppImage",
                    "size": 1600,
                    "browser_download_url": "https://github.com/programmerbaez/Formyx/releases/download/v99.0.0/Formyx_99.0.0_amd64.AppImage",
                    "digest": null
                },
                {
                    "name": "SHA256SUMS.txt",
                    "size": 500,
                    "browser_download_url": "https://github.com/programmerbaez/Formyx/releases/download/v99.0.0/SHA256SUMS.txt",
                    "digest": null
                },
                {
                    "name": "Malicioso.dmg",
                    "size": 1,
                    "browser_download_url": "https://example.com/file.dmg",
                    "digest": null
                }
            ]
        });
        let assets = release_assets(&release);
        assert_eq!(assets.len(), 6);
        let mut checksums = HashMap::new();
        checksums.insert("Formyx_99.0.0_aarch64.dmg".to_owned(), "b".repeat(64));
        checksums.insert("formyx_99.0.0_amd64.deb".to_owned(), "c".repeat(64));
        let display = display_release(&release, &assets, &checksums, "macos", "x86_64").unwrap();
        assert_eq!(display["available"], true);
        assert_eq!(display["latestVersion"], "99.0.0");
        assert_eq!(display["notes"], "Notas de la versión");
        let list = display["assets"].as_array().unwrap();
        assert_eq!(list.len(), 5);
        assert_eq!(list[0]["name"], "Formyx_99.0.0_x64.dmg");
        assert_eq!(list[0]["recommended"], true);
        assert_eq!(list[0]["sha256"], "a".repeat(64));
        assert_eq!(list[0]["platform"], "macos");
        assert_eq!(list[0]["arch"], "x86_64");
        let arm = list
            .iter()
            .find(|asset| asset["name"] == "Formyx_99.0.0_aarch64.dmg")
            .unwrap();
        assert_eq!(arm["recommended"], false);
        assert_eq!(arm["sha256"], "b".repeat(64));
        let linux = list
            .iter()
            .find(|asset| asset["name"] == "formyx_99.0.0_amd64.deb")
            .unwrap();
        assert_eq!(linux["platform"], "linux");
        assert_eq!(linux["arch"], "x86_64");
        assert_eq!(linux["sha256"], "c".repeat(64));
        assert!(!list.iter().any(|asset| asset["name"] == "SHA256SUMS.txt"));
    }

    #[test]
    fn local_files_are_hashed_with_sha256() {
        let dir = std::env::temp_dir().join(format!("formyx-updates-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("muestra.bin");
        std::fs::write(&path, b"abc").unwrap();
        let hash = sha256_hex_file(&path).unwrap();
        assert_eq!(
            hash,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(hex_digest(&[0x0a, 0xff]), "0aff");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
