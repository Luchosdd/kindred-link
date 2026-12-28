use reqwest::Client;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use thiserror::Error;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/Luchosdd/kindred-link/releases/latest";
const ALLOWED_DOWNLOAD_PREFIX: &str =
    "https://github.com/Luchosdd/kindred-link/releases/download/";
const MIN_EXE_BYTES: usize = 256 * 1024;
const MAX_EXE_BYTES: usize = 50 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag_name: String,
    pub download_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckResult {
    UpToDate { current: String },
    UpdateAvailable(ReleaseInfo),
}

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("Error de red: {0}")]
    Network(String),
    #[error("Todavía no hay releases públicos disponibles.")]
    NotPublished,
    #[error("El último release no incluye lamb.exe.")]
    NoWindowsAsset,
    #[error("Binario descargado inválido: {0}")]
    InvalidBinary(String),
    #[error("Error de archivos al actualizar: {0}")]
    Io(String),
}

/// Parsea una versión semver `MAJOR.MINOR.PATCH` (admite prefijo `v`/`V` y sufijo `-...`).
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim();
    let without_v = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let core = without_v.split('-').next()?.split('+').next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

pub fn parse_latest_release(doc: &Value) -> Result<ReleaseInfo, UpdateError> {
    let tag_name = doc
        .get("tag_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| UpdateError::InvalidBinary("tag_name ausente en el release".to_string()))?;

    let version = tag_name
        .strip_prefix('v')
        .or_else(|| tag_name.strip_prefix('V'))
        .unwrap_or(tag_name)
        .to_string();

    let assets = doc
        .get("assets")
        .and_then(Value::as_array)
        .ok_or(UpdateError::NoWindowsAsset)?;

    let asset = assets
        .iter()
        .find(|a| {
            a.get("name")
                .and_then(Value::as_str)
                .map(|n| n.eq_ignore_ascii_case("lamb.exe"))
                .unwrap_or(false)
        })
        .ok_or(UpdateError::NoWindowsAsset)?;

    let download_url = asset
        .get("browser_download_url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .ok_or(UpdateError::NoWindowsAsset)?;

    if !download_url.starts_with(ALLOWED_DOWNLOAD_PREFIX) {
        return Err(UpdateError::InvalidBinary(
            "URL de descarga no confiable".to_string(),
        ));
    }

    Ok(ReleaseInfo {
        version,
        tag_name: tag_name.to_string(),
        download_url: download_url.to_string(),
    })
}

/// Consulta manualmente GitHub Releases (nunca se llama en segundo plano sin acción del usuario).
pub async fn check_for_updates() -> Result<UpdateCheckResult, UpdateError> {
    let client = Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| UpdateError::Network(e.to_string()))?;

    let user_agent = format!("kindred-link-lamb/{CURRENT_VERSION}");
    let resp = client
        .get(LATEST_RELEASE_URL)
        .header("User-Agent", user_agent)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| UpdateError::Network(e.to_string()))?;

    if resp.status().as_u16() == 404 {
        return Err(UpdateError::NotPublished);
    }
    if !resp.status().is_success() {
        return Err(UpdateError::Network(format!("HTTP {}", resp.status().as_u16())));
    }

    let doc: Value = resp
        .json()
        .await
        .map_err(|e| UpdateError::Network(e.to_string()))?;
    let release = parse_latest_release(&doc)?;

    if is_newer_version(CURRENT_VERSION, &release.version) {
        Ok(UpdateCheckResult::UpdateAvailable(release))
    } else {
        Ok(UpdateCheckResult::UpToDate {
            current: CURRENT_VERSION.to_string(),
        })
    }
}

/// Descarga el binario verificado, reemplaza `lamb.exe` mediante renombrado seguro en Windows
/// y relanza el ejecutable actualizado.
pub async fn download_and_install_update(release: &ReleaseInfo) -> Result<(), UpdateError> {
    if !release.download_url.starts_with(ALLOWED_DOWNLOAD_PREFIX) {
        return Err(UpdateError::InvalidBinary(
            "URL de descarga no confiable".to_string(),
        ));
    }

    let client = Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| UpdateError::Network(e.to_string()))?;

    let user_agent = format!("kindred-link-lamb/{CURRENT_VERSION}");
    let resp = client
        .get(&release.download_url)
        .header("User-Agent", user_agent)
        .send()
        .await
        .map_err(|e| UpdateError::Network(e.to_string()))?;

    if !resp.status().is_success() {
        return Err(UpdateError::Network(format!("HTTP {}", resp.status().as_u16())));
    }

    if let Some(cl) = resp.content_length() {
        if cl > MAX_EXE_BYTES as u64 {
            return Err(UpdateError::InvalidBinary(format!(
                "tamaño excesivo ({cl} bytes)"
            )));
        }
    }

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| UpdateError::Network(e.to_string()))?;

    validate_pe_binary(&bytes)?;

    let current_exe = std::env::current_exe().map_err(|e| UpdateError::Io(e.to_string()))?;
    let (new_path, old_path) = sibling_update_paths(&current_exe);

    fs::write(&new_path, &bytes).map_err(|e| UpdateError::Io(e.to_string()))?;

    if old_path.exists() {
        let _ = fs::remove_file(&old_path);
    }

    if let Err(err) = fs::rename(&current_exe, &old_path) {
        let _ = fs::remove_file(&new_path);
        return Err(UpdateError::Io(format!("no se pudo mover el binario actual: {err}")));
    }

    if let Err(err) = fs::rename(&new_path, &current_exe) {
        // Intentar restaurar el ejecutable original si falla el reemplazo.
        let _ = fs::rename(&old_path, &current_exe);
        let _ = fs::remove_file(&new_path);
        return Err(UpdateError::Io(format!(
            "no se pudo instalar la nueva versión: {err}"
        )));
    }

    Command::new(&current_exe)
        .spawn()
        .map_err(|e| UpdateError::Io(format!("no se pudo relanzar Lamb: {e}")))?;

    Ok(())
}

/// Elimina `lamb.exe.old` que quedó tras una actualización exitosa.
pub fn cleanup_old_binary() {
    let Ok(current_exe) = std::env::current_exe() else {
        return;
    };
    let (_, old_path) = sibling_update_paths(&current_exe);
    if old_path.exists() {
        let _ = fs::remove_file(&old_path);
    }
}

fn validate_pe_binary(bytes: &[u8]) -> Result<(), UpdateError> {
    if bytes.len() < MIN_EXE_BYTES {
        return Err(UpdateError::InvalidBinary(format!(
            "archivo demasiado pequeño ({} bytes)",
            bytes.len()
        )));
    }
    if bytes.len() > MAX_EXE_BYTES {
        return Err(UpdateError::InvalidBinary(format!(
            "tamaño excesivo ({} bytes)",
            bytes.len()
        )));
    }
    if !bytes.starts_with(b"MZ") {
        return Err(UpdateError::InvalidBinary(
            "cabecera PE (MZ) ausente".to_string(),
        ));
    }
    Ok(())
}

fn sibling_update_paths(current_exe: &Path) -> (PathBuf, PathBuf) {
    let dir = current_exe.parent().unwrap_or_else(|| Path::new("."));
    let file_name = current_exe
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("lamb.exe");
    (
        dir.join(format!("{file_name}.new")),
        dir.join(format!("{file_name}.old")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_semver_and_compares_versions() {
        assert_eq!(parse_semver("0.1.0"), Some((0, 1, 0)));
        assert_eq!(parse_semver("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_semver("V2.10.4-beta.1"), Some((2, 10, 4)));
        assert_eq!(parse_semver("invalid"), None);
        assert_eq!(parse_semver("1.2"), None);
        assert_eq!(parse_semver("1.2.3.4"), None);

        assert!(is_newer_version("0.1.0", "0.1.1"));
        assert!(is_newer_version("0.1.0", "v0.2.0"));
        assert!(is_newer_version("0.9.9", "1.0.0"));
        assert!(!is_newer_version("0.1.0", "0.1.0"));
        assert!(!is_newer_version("0.2.0", "0.1.9"));
        assert!(!is_newer_version("0.1.0", "not-a-version"));
    }

    #[test]
    fn parses_valid_latest_release_and_rejects_untrusted_assets() {
        let valid = json!({
            "tag_name": "v0.2.0",
            "assets": [
                {
                    "name": "README.txt",
                    "browser_download_url": "https://github.com/Luchosdd/kindred-link/releases/download/v0.2.0/README.txt"
                },
                {
                    "name": "Lamb.exe",
                    "browser_download_url": "https://github.com/Luchosdd/kindred-link/releases/download/v0.2.0/lamb.exe"
                }
            ]
        });
        let info = parse_latest_release(&valid).unwrap();
        assert_eq!(info.version, "0.2.0");
        assert_eq!(info.tag_name, "v0.2.0");

        let no_exe = json!({
            "tag_name": "v0.2.0",
            "assets": [
                {
                    "name": "other.zip",
                    "browser_download_url": "https://github.com/Luchosdd/kindred-link/releases/download/v0.2.0/other.zip"
                }
            ]
        });
        assert!(matches!(
            parse_latest_release(&no_exe),
            Err(UpdateError::NoWindowsAsset)
        ));

        let untrusted = json!({
            "tag_name": "v0.2.0",
            "assets": [
                {
                    "name": "lamb.exe",
                    "browser_download_url": "https://evil.example/lamb.exe"
                }
            ]
        });
        assert!(matches!(
            parse_latest_release(&untrusted),
            Err(UpdateError::InvalidBinary(_))
        ));
    }
}
