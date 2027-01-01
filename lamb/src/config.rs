use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const DEFAULT_PORT: u16 = 35190;
pub const DEFAULT_LOCALE: &str = "es_MX";
pub const FLASH_SPELL_ID: i64 = 4;

pub const SUPPORTED_LOCALES: &[(&str, &str)] = &[
    ("es_MX", "México"),
    ("es_AR", "Argentina"),
    ("es_ES", "España"),
];

pub fn normalize_supported_locale(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "es_mx" => Some("es_MX"),
        "es_ar" | "es_arg" => Some("es_AR"),
        "es_es" => Some("es_ES"),
        "en_us" => Some("en_US"),
        _ => None,
    }
}

pub fn locale_region_label(code: &str) -> &'static str {
    match normalize_supported_locale(code) {
        Some("es_AR") => "Argentina",
        Some("es_ES") => "España",
        Some("en_US") => "English",
        _ => "México",
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FlashSlot {
    #[default]
    Auto,
    D,
    F,
}

impl FlashSlot {
    pub fn label_es(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::D => "D",
            Self::F => "F",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub port: u16,
    pub locale: String,
    pub league_install_path: Option<PathBuf>,
    pub preferred_lan_ip: Option<String>,
    pub last_lan_ip: Option<String>,
    pub flash_slot: FlashSlot,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            port: DEFAULT_PORT,
            locale: DEFAULT_LOCALE.to_string(),
            league_install_path: None,
            preferred_lan_ip: None,
            last_lan_ip: None,
            flash_slot: FlashSlot::Auto,
        }
    }
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("no se pudo leer {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("configuración inválida en {path}: {source}")]
    Parse {
        path: PathBuf,
        source: serde_json::Error,
    },
}

/// Resuelve la carpeta de datos usando `%LOCALAPPDATA%\KindredLink` por defecto
/// (para no ensuciar Descargas/Escritorio al ejecutar `lamb.exe` suelto).
/// Activa modo portable (`<dir_exe>/data`) si existe `portable.txt` o ya existe la carpeta `data/` junto al `.exe`.
pub fn resolve_data_dir() -> io::Result<PathBuf> {
    let exe_dir = std::env::current_exe()?
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));

    let local_app_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    resolve_data_dir_with(&exe_dir, local_app_data.as_deref())
}

fn resolve_data_dir_with(exe_dir: &Path, local_app_data: Option<&Path>) -> io::Result<PathBuf> {
    let portable_dir = exe_dir.join("data");
    let portable_explicit = exe_dir.join("portable.txt").exists() || portable_dir.is_dir();

    if portable_explicit && ensure_writable_dir(&portable_dir).is_ok() {
        return Ok(portable_dir);
    }

    if let Some(lad) = local_app_data {
        let default_dir = lad.join("KindredLink");
        if ensure_writable_dir(&default_dir).is_ok() {
            return Ok(default_dir);
        }
    }

    ensure_writable_dir(&portable_dir)?;
    Ok(portable_dir)
}

fn ensure_writable_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let probe = dir.join(".write_test");
    fs::write(&probe, b"ok")?;
    let _ = fs::remove_file(&probe);
    Ok(())
}

/// Carga `config.json` desde `data_dir` o devuelve los valores por defecto si no existe.
/// Nunca almacena credenciales ni tokens de la LCU.
pub fn load_or_default(data_dir: &Path) -> Result<AppConfig, ConfigError> {
    let path = data_dir.join("config.json");
    if !path.exists() {
        return Ok(AppConfig::default());
    }

    let raw = fs::read_to_string(&path).map_err(|source| ConfigError::Read {
        path: path.clone(),
        source,
    })?;

    serde_json::from_str::<AppConfig>(&raw).map_err(|source| ConfigError::Parse { path, source })
}

/// Guarda `config.json` de forma atómica en `data_dir`.
/// Nunca almacena credenciales ni tokens de la LCU.
pub fn save_config(data_dir: &Path, cfg: &AppConfig) -> io::Result<()> {
    fs::create_dir_all(data_dir)?;
    let target = data_dir.join("config.json");
    let tmp = data_dir.join("config.json.tmp");
    let json = serde_json::to_string_pretty(cfg).map_err(io::Error::other)?;
    fs::write(&tmp, json)?;
    fs::rename(&tmp, &target)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_load_config_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "kindred_link_cfg_roundtrip_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);

        let cfg = AppConfig {
            port: 35200,
            locale: "es_AR".to_string(),
            league_install_path: Some(PathBuf::from(r"D:\Riot\LoL")),
            preferred_lan_ip: Some("192.168.1.50".to_string()),
            last_lan_ip: Some("192.168.1.15".to_string()),
            flash_slot: FlashSlot::F,
        };

        save_config(&dir, &cfg).unwrap();
        let loaded = load_or_default(&dir).unwrap();
        assert_eq!(loaded, cfg);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_config_matches_approved_settings() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.port, 35190);
        assert_eq!(cfg.locale, "es_MX");
        assert!(cfg.league_install_path.is_none());
        assert!(cfg.preferred_lan_ip.is_none());
        assert!(cfg.last_lan_ip.is_none());
        assert_eq!(cfg.flash_slot, FlashSlot::Auto);
    }

    #[test]
    fn normalizes_supported_regional_locales() {
        assert_eq!(normalize_supported_locale("es_MX"), Some("es_MX"));
        assert_eq!(normalize_supported_locale("es_AR"), Some("es_AR"));
        assert_eq!(normalize_supported_locale("es_ARG"), Some("es_AR"));
        assert_eq!(normalize_supported_locale("es_es"), Some("es_ES"));
        assert_eq!(normalize_supported_locale("en_US"), Some("en_US"));
        assert_eq!(normalize_supported_locale("fr_FR"), None);
        assert_eq!(locale_region_label("es_AR"), "Argentina");
        assert_eq!(locale_region_label("es_ES"), "España");
        assert_eq!(locale_region_label("es_MX"), "México");
    }

    #[test]
    fn partial_json_keeps_defaults() {
        let cfg: AppConfig =
            serde_json::from_str(r#"{"league_install_path":"D:/Games/LoL"}"#).unwrap();
        assert_eq!(cfg.port, 35190);
        assert_eq!(cfg.locale, "es_MX");
        assert_eq!(
            cfg.league_install_path,
            Some(PathBuf::from("D:/Games/LoL"))
        );
        assert!(cfg.preferred_lan_ip.is_none());
        assert_eq!(cfg.flash_slot, FlashSlot::Auto);
    }

    #[test]
    fn resolves_local_app_data_by_default_and_respects_portable_mode() {
        let base = std::env::temp_dir().join(format!(
            "kindred_link_data_dir_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&base);

        let exe_default = base.join("downloads");
        let lad = base.join("local_app_data");
        fs::create_dir_all(&exe_default).unwrap();
        fs::create_dir_all(&lad).unwrap();

        let resolved_default = resolve_data_dir_with(&exe_default, Some(&lad)).unwrap();
        assert_eq!(resolved_default, lad.join("KindredLink"));
        assert!(!exe_default.join("data").exists());

        // Con marcador portable.txt usa <dir_exe>/data
        let exe_marker = base.join("portable_marker");
        fs::create_dir_all(&exe_marker).unwrap();
        fs::write(exe_marker.join("portable.txt"), b"").unwrap();
        let resolved_marker = resolve_data_dir_with(&exe_marker, Some(&lad)).unwrap();
        assert_eq!(resolved_marker, exe_marker.join("data"));
        assert!(exe_marker.join("data").is_dir());

        // Si ya existe la carpeta data/ junto al ejecutable, conserva modo portable
        let exe_existing = base.join("portable_existing");
        fs::create_dir_all(exe_existing.join("data")).unwrap();
        let resolved_existing = resolve_data_dir_with(&exe_existing, Some(&lad)).unwrap();
        assert_eq!(resolved_existing, exe_existing.join("data"));

        let _ = fs::remove_dir_all(&base);
    }
}
