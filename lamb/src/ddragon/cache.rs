use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;
use tokio::sync::RwLock;

const DDRAGON_BASE_URL: &str = "https://ddragon.leagueoflegends.com";
const MAX_ASSET_BYTES: usize = 2 * 1024 * 1024;
const ALLOWED_ASSET_EXTENSIONS: &[&str] = &[".png", ".jpg", ".jpeg", ".webp"];
const ALLOWED_ASSET_PREFIXES: &[&str] = &[
    "img/champion/loading/",
    "img/champion/",
    "img/spell/",
    "img/perk-images/",
];

#[derive(Debug, Error)]
pub enum DDragonError {
    #[error("error creando cliente HTTPS de Data Dragon: {0}")]
    ClientBuild(String),
    #[error("ruta de asset Data Dragon inválida o no permitida: {0}")]
    InvalidAssetPath(String),
    #[error("asset Data Dragon excede el límite permitido ({size} bytes): {url}")]
    AssetTooLarge { url: String, size: usize },
    #[error("error descargando de Data Dragon {url}: {source}")]
    Network { url: String, source: reqwest::Error },
    #[error("Data Dragon respondió HTTP {status} para {url}")]
    HttpStatus { url: String, status: u16 },
    #[error("error de disco cacheando {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("error parseando JSON de Data Dragon: {0}")]
    Json(#[from] serde_json::Error),
    #[error("no se encontró ninguna versión disponible en Data Dragon")]
    NoVersion,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampionSummary {
    pub id: String,
    pub key: i64,
    pub name: String,
    pub title: String,
    pub tags: Vec<String>,
    pub image: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpellSummary {
    pub id: String,
    pub key: i64,
    pub name: String,
    pub description: String,
    pub image: String,
    pub modes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunePerkSummary {
    pub id: i64,
    pub key: String,
    pub name: String,
    pub icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuneStyleSummary {
    pub id: i64,
    pub key: String,
    pub name: String,
    pub icon: String,
    pub slots: Vec<Vec<RunePerkSummary>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DDragonCatalog {
    pub version: String,
    pub locale: String,
    pub champions: Vec<ChampionSummary>,
    pub spells: Vec<SpellSummary>,
    pub rune_styles: Vec<RuneStyleSummary>,
}

/// Caché local en disco y proxy LAN para assets estáticos de Riot Data Dragon.
/// Utiliza verificación TLS completa y solo contacta `https://ddragon.leagueoflegends.com`.
pub struct DDragonCache {
    cache_root: PathBuf,
    http: Client,
    resolved_version: RwLock<Option<String>>,
    champion_names: std::sync::RwLock<HashMap<i64, String>>,
}

impl DDragonCache {
    pub fn new(data_dir: &Path) -> Result<Self, DDragonError> {
        let cache_root = data_dir.join("cache").join("ddragon");
        fs::create_dir_all(&cache_root).map_err(|source| DDragonError::Io {
            path: cache_root.clone(),
            source,
        })?;

        let http = Client::builder()
            .build()
            .map_err(|e| DDragonError::ClientBuild(e.to_string()))?;

        Ok(Self {
            cache_root,
            http,
            resolved_version: RwLock::new(None),
            champion_names: std::sync::RwLock::new(HashMap::new()),
        })
    }

    /// Calcula el espacio ocupado en disco por la caché de Data Dragon (`cache/ddragon`).
    pub fn cache_size_bytes(&self) -> u64 {
        dir_size_bytes(&self.cache_root)
    }

    /// Elimina únicamente los archivos de `cache/ddragon` (no toca `config.json` ni `devices.json`)
    /// y limpia el índice en memoria para que el próximo pedido vuelva a descargar el parche activo.
    pub async fn clear_cache(&self) -> Result<u64, DDragonError> {
        let freed = self.cache_size_bytes();
        if self.cache_root.exists() {
            fs::remove_dir_all(&self.cache_root).map_err(|source| DDragonError::Io {
                path: self.cache_root.clone(),
                source,
            })?;
        }
        fs::create_dir_all(&self.cache_root).map_err(|source| DDragonError::Io {
            path: self.cache_root.clone(),
            source,
        })?;
        *self.resolved_version.write().await = None;
        if let Ok(mut map) = self.champion_names.write() {
            map.clear();
        }
        Ok(freed)
    }

    /// Devuelve el nombre localizado del campeón desde memoria (sin red) si ya fue cargado.
    pub fn champion_name(&self, champion_id: i64) -> Option<String> {
        if champion_id <= 0 {
            return None;
        }
        if let Some(found) = self
            .champion_names
            .read()
            .ok()
            .and_then(|m| m.get(&champion_id).cloned())
        {
            return Some(found);
        }
        self.try_hydrate_champion_names_from_disk();
        self.champion_names
            .read()
            .ok()
            .and_then(|m| m.get(&champion_id).cloned())
    }

    fn try_hydrate_champion_names_from_disk(&self) {
        let Ok(versions) = fs::read_dir(&self.cache_root) else {
            return;
        };
        let mut version_dirs: Vec<PathBuf> = versions
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && p.file_name().and_then(|n| n.to_str()) != Some("shared"))
            .collect();
        version_dirs.sort();
        let Some(latest) = version_dirs.pop() else {
            return;
        };
        let data_dir = latest.join("data");
        let Ok(locales) = fs::read_dir(&data_dir) else {
            return;
        };
        for loc in locales.flatten() {
            let champ_file = loc.path().join("champion.json");
            if let Ok(bytes) = fs::read(&champ_file) {
                if let Ok(champions) = parse_champions(&bytes) {
                    if let Ok(mut map) = self.champion_names.write() {
                        for c in champions {
                            map.insert(c.key, c.name);
                        }
                    }
                    return;
                }
            }
        }
    }

    pub async fn resolve_version_for_client(
        &self,
        client_version: Option<&str>,
    ) -> Result<String, DDragonError> {
        if let Some(cached) = self.resolved_version.read().await.clone() {
            if client_version.is_none() || version_matches_client(&cached, client_version) {
                return Ok(cached);
            }
        }

        let versions_url = format!("{DDRAGON_BASE_URL}/api/versions.json");
        let versions: Vec<String> = match self.fetch_bytes(&versions_url, None).await {
            Ok(bytes) => {
                let parsed: Vec<String> = serde_json::from_slice(&bytes)?;
                let _ = write_file_atomic(&self.cache_root.join("versions.json"), &bytes);
                parsed
            }
            Err(err) => {
                let local = self.cache_root.join("versions.json");
                if let Ok(bytes) = fs::read(&local) {
                    serde_json::from_slice(&bytes)?
                } else {
                    return Err(err);
                }
            }
        };

        let chosen = pick_matching_version(&versions, client_version)
            .ok_or(DDragonError::NoVersion)?;

        *self.resolved_version.write().await = Some(chosen.clone());
        prune_old_patch_dirs(&self.cache_root, &chosen);
        Ok(chosen)
    }

    /// Obtiene el catálogo compacto normalizado de campeones, hechizos y estilos de runas.
    /// Descarga y cachea una sola vez por parche/locale.
    pub async fn get_catalog(
        &self,
        preferred_locale: &str,
        client_version: Option<&str>,
    ) -> Result<DDragonCatalog, DDragonError> {
        let version = self.resolve_version_for_client(client_version).await?;

        let mut locale_candidates = vec![preferred_locale];
        if preferred_locale != "es_MX" {
            locale_candidates.push("es_MX");
        }
        if preferred_locale != "es_ES" {
            locale_candidates.push("es_ES");
        }
        if preferred_locale != "en_US" {
            locale_candidates.push("en_US");
        }

        let mut last_err = None;
        for locale in locale_candidates {
            match self.load_catalog_for_locale(&version, locale).await {
                Ok(catalog) => return Ok(catalog),
                Err(err) => last_err = Some(err),
            }
        }

        Err(last_err.unwrap_or(DDragonError::NoVersion))
    }

    async fn load_catalog_for_locale(
        &self,
        version: &str,
        locale: &str,
    ) -> Result<DDragonCatalog, DDragonError> {
        let champ_bytes = self
            .fetch_cached_json(version, locale, "champion.json")
            .await?;
        let spell_bytes = self
            .fetch_cached_json(version, locale, "summoner.json")
            .await?;
        let runes_bytes = self
            .fetch_cached_json(version, locale, "runesReforged.json")
            .await?;

        let champions = parse_champions(&champ_bytes)?;
        if let Ok(mut map) = self.champion_names.write() {
            map.clear();
            for c in &champions {
                map.insert(c.key, c.name.clone());
            }
        }
        let spells = parse_spells(&spell_bytes)?;
        let rune_styles = parse_rune_styles(&runes_bytes)?;

        Ok(DDragonCatalog {
            version: version.to_string(),
            locale: locale.to_string(),
            champions,
            spells,
            rune_styles,
        })
    }

    async fn fetch_cached_json(
        &self,
        version: &str,
        locale: &str,
        filename: &str,
    ) -> Result<Vec<u8>, DDragonError> {
        let local_path = self
            .cache_root
            .join(version)
            .join("data")
            .join(locale)
            .join(filename);
        if let Ok(bytes) = fs::read(&local_path) {
            return Ok(bytes);
        }

        let url = format!("{DDRAGON_BASE_URL}/cdn/{version}/data/{locale}/{filename}");
        let bytes = self.fetch_bytes(&url, None).await?;
        write_file_atomic(&local_path, &bytes)?;
        Ok(bytes)
    }

    /// Sirve una imagen estática de Data Dragon desde disco local (descargándola una vez en cache miss).
    pub async fn get_asset_bytes(
        &self,
        relative_path: &str,
        client_version: Option<&str>,
    ) -> Result<(Vec<u8>, &'static str), DDragonError> {
        let normalized = validate_asset_path(relative_path)?;
        let content_type = guess_image_content_type(&normalized);

        let is_versionless = normalized.starts_with("img/perk-images/")
            || normalized.starts_with("img/champion/loading/");
        let (local_path, url) = if is_versionless {
            (
                self.cache_root.join("shared").join(&normalized),
                format!("{DDRAGON_BASE_URL}/cdn/{normalized}"),
            )
        } else {
            let version = self.resolve_version_for_client(client_version).await?;
            (
                self.cache_root.join(&version).join(&normalized),
                format!("{DDRAGON_BASE_URL}/cdn/{version}/{normalized}"),
            )
        };

        if let Ok(bytes) = fs::read(&local_path) {
            return Ok((bytes, content_type));
        }

        let bytes = self.fetch_bytes(&url, Some(MAX_ASSET_BYTES)).await?;
        write_file_atomic(&local_path, &bytes)?;
        Ok((bytes, content_type))
    }

    async fn fetch_bytes(
        &self,
        url: &str,
        max_bytes: Option<usize>,
    ) -> Result<Vec<u8>, DDragonError> {
        let resp = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|source| DDragonError::Network {
                url: url.to_string(),
                source,
            })?;

        let status = resp.status();
        if !status.is_success() {
            return Err(DDragonError::HttpStatus {
                url: url.to_string(),
                status: status.as_u16(),
            });
        }

        if let Some(limit) = max_bytes {
            if let Some(cl) = resp.content_length() {
                if cl > limit as u64 {
                    return Err(DDragonError::AssetTooLarge {
                        url: url.to_string(),
                        size: cl as usize,
                    });
                }
            }
        }

        let bytes = resp
            .bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|source| DDragonError::Network {
                url: url.to_string(),
                source,
            })?;

        if let Some(limit) = max_bytes {
            if bytes.len() > limit {
                return Err(DDragonError::AssetTooLarge {
                    url: url.to_string(),
                    size: bytes.len(),
                });
            }
        }

        Ok(bytes)
    }
}

/// Valida estrictamente rutas de assets para evitar path traversal y usos indebidos del proxy.
pub fn validate_asset_path(raw: &str) -> Result<String, DDragonError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.contains('?')
        || trimmed.contains('#')
    {
        return Err(DDragonError::InvalidAssetPath(raw.to_string()));
    }

    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'))
    {
        return Err(DDragonError::InvalidAssetPath(raw.to_string()));
    }

    if !ALLOWED_ASSET_PREFIXES
        .iter()
        .any(|prefix| trimmed.starts_with(prefix))
    {
        return Err(DDragonError::InvalidAssetPath(raw.to_string()));
    }

    let lower = trimmed.to_ascii_lowercase();
    if !ALLOWED_ASSET_EXTENSIONS
        .iter()
        .any(|ext| lower.ends_with(ext))
    {
        return Err(DDragonError::InvalidAssetPath(raw.to_string()));
    }

    Ok(trimmed.to_string())
}

fn guess_image_content_type(path: &str) -> &'static str {
    if path.ends_with(".png") {
        "image/png"
    } else if path.ends_with(".webp") {
        "image/webp"
    } else if path.ends_with(".jpg") || path.ends_with(".jpeg") {
        "image/jpeg"
    } else {
        "application/octet-stream"
    }
}

fn version_matches_client(dd_version: &str, client_version: Option<&str>) -> bool {
    let Some(cv) = client_version else {
        return true;
    };
    let mut parts = cv.split('.');
    match (parts.next(), parts.next()) {
        (Some(major), Some(minor)) => dd_version.starts_with(&format!("{major}.{minor}.")),
        _ => true,
    }
}

fn pick_matching_version(versions: &[String], client_version: Option<&str>) -> Option<String> {
    if let Some(cv) = client_version {
        let mut parts = cv.split('.');
        if let (Some(major), Some(minor)) = (parts.next(), parts.next()) {
            let prefix = format!("{major}.{minor}.");
            if let Some(found) = versions.iter().find(|v| v.starts_with(&prefix)) {
                return Some(found.clone());
            }
        }
    }
    versions.first().cloned()
}

fn parse_champions(bytes: &[u8]) -> Result<Vec<ChampionSummary>, DDragonError> {
    let doc: Value = serde_json::from_slice(bytes)?;
    let mut out = Vec::new();
    if let Some(data) = doc.get("data").and_then(Value::as_object) {
        for champ in data.values() {
            let Some(id) = champ.get("id").and_then(Value::as_str) else {
                continue;
            };
            let key = champ
                .get("key")
                .and_then(Value::as_str)
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0);
            let name = champ
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(id)
                .to_string();
            let title = champ
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let tags = champ
                .get("tags")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default();
            let image_file = champ
                .pointer("/image/full")
                .and_then(Value::as_str)
                .unwrap_or_default();

            out.push(ChampionSummary {
                id: id.to_string(),
                key,
                name,
                title,
                tags,
                image: format!("img/champion/{image_file}"),
            });
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    Ok(out)
}

fn parse_spells(bytes: &[u8]) -> Result<Vec<SpellSummary>, DDragonError> {
    let doc: Value = serde_json::from_slice(bytes)?;
    let mut out = Vec::new();
    if let Some(data) = doc.get("data").and_then(Value::as_object) {
        for spell in data.values() {
            let Some(id) = spell.get("id").and_then(Value::as_str) else {
                continue;
            };
            let key = spell
                .get("key")
                .and_then(Value::as_str)
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0);
            let name = spell
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(id)
                .to_string();
            let description = spell
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let image_file = spell
                .pointer("/image/full")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let modes = spell
                .get("modes")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default();

            out.push(SpellSummary {
                id: id.to_string(),
                key,
                name,
                description,
                image: format!("img/spell/{image_file}"),
                modes,
            });
        }
    }
    out.sort_by_key(|s| s.key);
    Ok(out)
}

fn parse_rune_styles(bytes: &[u8]) -> Result<Vec<RuneStyleSummary>, DDragonError> {
    let doc: Value = serde_json::from_slice(bytes)?;
    let mut out = Vec::new();
    if let Some(arr) = doc.as_array() {
        for style in arr {
            let Some(id) = style.get("id").and_then(Value::as_i64) else {
                continue;
            };
            let key = style
                .get("key")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let name = style
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(&key)
                .to_string();
            let icon = style
                .get("icon")
                .and_then(Value::as_str)
                .map(|p| format!("img/{p}"))
                .unwrap_or_default();
            let slots = style
                .get("slots")
                .and_then(Value::as_array)
                .map(|slot_arr| {
                    slot_arr
                        .iter()
                        .map(|slot| {
                            slot.get("runes")
                                .and_then(Value::as_array)
                                .map(|runes| {
                                    runes
                                        .iter()
                                        .filter_map(|r| {
                                            let rid = r.get("id").and_then(Value::as_i64)?;
                                            let rkey = r
                                                .get("key")
                                                .and_then(Value::as_str)
                                                .unwrap_or_default()
                                                .to_string();
                                            let rname = r
                                                .get("name")
                                                .and_then(Value::as_str)
                                                .unwrap_or(&rkey)
                                                .to_string();
                                            let ricon = r
                                                .get("icon")
                                                .and_then(Value::as_str)
                                                .map(|p| format!("img/{p}"))
                                                .unwrap_or_default();
                                            Some(RunePerkSummary {
                                                id: rid,
                                                key: rkey,
                                                name: rname,
                                                icon: ricon,
                                            })
                                        })
                                        .collect::<Vec<_>>()
                                })
                                .unwrap_or_default()
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            out.push(RuneStyleSummary {
                id,
                key,
                name,
                icon,
                slots,
            });
        }
    }
    Ok(out)
}

fn write_file_atomic(path: &Path, bytes: &[u8]) -> Result<(), DDragonError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| DDragonError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|source| DDragonError::Io {
        path: tmp.clone(),
        source,
    })?;
    fs::rename(&tmp, path).map_err(|source| DDragonError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(())
}

fn prune_old_patch_dirs(cache_root: &Path, active_version: &str) {
    let trimmed = active_version.trim();
    if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('\\') {
        return;
    }

    let Ok(entries) = fs::read_dir(cache_root) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name != "shared" && name != trimmed {
            let _ = fs::remove_dir_all(&path);
        }
    }
}

fn dir_size_bytes(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            total = total.saturating_add(dir_size_bytes(&p));
        } else if let Ok(meta) = entry.metadata() {
            total = total.saturating_add(meta.len());
        }
    }
    total
}

/// Formatea un tamaño en bytes de manera compacta para la interfaz en español.
pub fn format_bytes_es(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.0} KB", bytes as f64 / KB)
    } else {
        format!("{:.1} MB", bytes as f64 / MB).replace('.', ",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_allowed_ddragon_asset_paths_only() {
        assert_eq!(
            validate_asset_path("img/champion/Kindred.png").unwrap(),
            "img/champion/Kindred.png"
        );
        assert_eq!(
            validate_asset_path("img/spell/SummonerFlash.png").unwrap(),
            "img/spell/SummonerFlash.png"
        );
        assert_eq!(
            validate_asset_path("img/perk-images/Styles/7200_Domination.png").unwrap(),
            "img/perk-images/Styles/7200_Domination.png"
        );
        assert_eq!(
            validate_asset_path("img/champion/loading/Kindred_1.jpg").unwrap(),
            "img/champion/loading/Kindred_1.jpg"
        );

        for invalid in [
            "",
            "/img/champion/Kindred.png",
            "../secret",
            "img/champion/../../etc/passwd",
            r"C:\windows\system32",
            "unknown/file.png",
            "img/champion/Kindred.png?foo=bar",
            "img/champion/Kindred.json",
            "img/champion/Kindred",
            "img/spell/SummonerFlash.svg",
        ] {
            assert!(
                validate_asset_path(invalid).is_err(),
                "debió rechazar ruta inválida: {invalid}"
            );
        }
    }

    #[test]
    fn picks_matching_major_minor_version() {
        let versions = vec![
            "16.25.1".to_string(),
            "16.24.2".to_string(),
            "16.23.1".to_string(),
        ];
        assert_eq!(
            pick_matching_version(&versions, Some("16.24.848.5056")),
            Some("16.24.2".to_string())
        );
        assert_eq!(
            pick_matching_version(&versions, Some("99.1.0")),
            Some("16.25.1".to_string())
        );
    }

    #[test]
    fn prunes_old_patch_dirs_while_keeping_active_and_shared() {
        let dir = std::env::temp_dir().join(format!(
            "kindred_link_ddragon_prune_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));

        let old_file = dir.join("16.23.1").join("data").join("es_MX").join("champion.json");
        let active_file = dir.join("16.24.1").join("data").join("es_MX").join("champion.json");
        let shared_file = dir.join("shared").join("img").join("perk-images").join("test.png");
        let versions_file = dir.join("versions.json");

        for p in [&old_file, &active_file, &shared_file, &versions_file] {
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, b"ok").unwrap();
        }

        prune_old_patch_dirs(&dir, "16.24.1");

        assert!(!dir.join("16.23.1").exists());
        assert!(active_file.exists());
        assert!(shared_file.exists());
        assert!(versions_file.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn clears_only_ddragon_cache_and_reports_size() {
        let data_dir = std::env::temp_dir().join(format!(
            "kindred_link_ddragon_clear_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&data_dir);
        fs::create_dir_all(&data_dir).unwrap();
        let cfg_file = data_dir.join("config.json");
        let dev_file = data_dir.join("devices.json");
        fs::write(&cfg_file, b"{}").unwrap();
        fs::write(&dev_file, b"[]").unwrap();

        let cache = DDragonCache::new(&data_dir).unwrap();
        let sample = data_dir
            .join("cache")
            .join("ddragon")
            .join("16.24.1")
            .join("champion.json");
        fs::create_dir_all(sample.parent().unwrap()).unwrap();
        fs::write(&sample, vec![b'x'; 2048]).unwrap();

        assert!(cache.cache_size_bytes() >= 2048);
        assert_eq!(format_bytes_es(0), "0 B");
        assert_eq!(format_bytes_es(2048), "2 KB");
        assert_eq!(format_bytes_es(2 * 1024 * 1024), "2,0 MB");

        let freed = cache.clear_cache().await.unwrap();
        assert!(freed >= 2048);
        assert_eq!(cache.cache_size_bytes(), 0);
        assert!(data_dir.join("cache").join("ddragon").is_dir());
        assert!(cfg_file.exists());
        assert!(dev_file.exists());

        let _ = fs::remove_dir_all(&data_dir);
    }
}
