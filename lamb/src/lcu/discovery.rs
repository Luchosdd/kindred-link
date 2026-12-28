use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use thiserror::Error;

const RIOT_METADATA_REL_PATH: &str =
    r"Riot Games\Metadata\league_of_legends.live\league_of_legends.live.product_settings.yaml";

#[derive(Clone, PartialEq, Eq)]
pub struct LockfileCredentials {
    pub process_name: String,
    pub pid: u32,
    pub port: u16,
    pub password: String,
    pub protocol: String,
}

impl fmt::Debug for LockfileCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LockfileCredentials")
            .field("process_name", &self.process_name)
            .field("pid", &self.pid)
            .field("port", &self.port)
            .field("password", &"[REDACTED]")
            .field("protocol", &self.protocol)
            .finish()
    }
}

#[derive(Debug, Error)]
pub enum DiscoveryError {
    #[error("no se encontró el archivo lockfile de League of Legends; verificá que el cliente esté abierto (rutas probadas: {searched})")]
    LockfileNotFound { searched: String },
    #[error("no se pudo leer el lockfile en {path}: {source}")]
    ReadLockfile { path: PathBuf, source: io::Error },
    #[error("formato de lockfile inválido en {path}: {reason}")]
    InvalidLockfile { path: PathBuf, reason: String },
}

/// Extrae `product_install_full_path` de `league_of_legends.live.product_settings.yaml`.
pub fn parse_product_settings_yaml(content: &str) -> Option<PathBuf> {
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("product_install_full_path:") {
            let value = rest.trim().trim_matches('"').trim_matches('\'').trim();
            if !value.is_empty() {
                let normalized = value.replace('/', "\\");
                return Some(PathBuf::from(normalized));
            }
        }
    }
    None
}

/// Parsea el contenido de un `lockfile` con formato:
/// `nombre_proceso:pid:puerto:password:protocolo`
pub fn parse_lockfile_content(content: &str) -> Result<LockfileCredentials, String> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return Err("archivo vacío".to_string());
    }

    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() != 5 {
        return Err(format!("se esperaban 5 campos separados por ':', se obtuvieron {}", parts.len()));
    }

    let pid = parts[1]
        .parse::<u32>()
        .map_err(|_| format!("PID inválido: {}", parts[1]))?;
    let port = parts[2]
        .parse::<u16>()
        .map_err(|_| format!("puerto inválido: {}", parts[2]))?;
    let password = parts[3].trim();
    if password.is_empty() {
        return Err("password vacío".to_string());
    }
    let protocol = parts[4].trim();
    if protocol.is_empty() {
        return Err("protocolo vacío".to_string());
    }

    Ok(LockfileCredentials {
        process_name: parts[0].trim().to_string(),
        pid,
        port,
        password: password.to_string(),
        protocol: protocol.to_string(),
    })
}

/// Construye la lista ordenada de posibles directorios de instalación de LoL.
pub fn candidate_install_dirs(custom_install_path: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    if let Some(custom) = custom_install_path {
        push_unique(&mut dirs, custom.to_path_buf());
    }

    if let Some(program_data) = std::env::var_os("ProgramData") {
        let meta_path = PathBuf::from(program_data).join(RIOT_METADATA_REL_PATH);
        if let Ok(content) = fs::read_to_string(meta_path) {
            if let Some(install_path) = parse_product_settings_yaml(&content) {
                push_unique(&mut dirs, install_path);
            }
        }
    }

    push_unique(&mut dirs, PathBuf::from(r"C:\Riot Games\League of Legends"));
    push_unique(&mut dirs, PathBuf::from(r"D:\Riot Games\League of Legends"));

    dirs
}

fn push_unique(dirs: &mut Vec<PathBuf>, candidate: PathBuf) {
    if !dirs.iter().any(|existing| existing == &candidate) {
        dirs.push(candidate);
    }
}

/// Abre y lee un `lockfile` en modo compartido (sin bloquear a LoL ni abrir handles de proceso).
pub fn read_lockfile_shared(path: &Path) -> io::Result<String> {
    let mut options = OpenOptions::new();
    options.read(true);

    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE
        options.share_mode(0x0000_0007);
    }

    let mut file = options.open(path)?;
    let mut buf = String::new();
    file.read_to_string(&mut buf)?;
    Ok(buf)
}

/// Descubre y parsea el `lockfile` activo de League of Legends de forma 100% pasiva.
pub fn discover_lockfile(
    custom_install_path: Option<&Path>,
) -> Result<(PathBuf, LockfileCredentials), DiscoveryError> {
    let candidates = candidate_install_dirs(custom_install_path);

    for dir in &candidates {
        let lockfile_path = dir.join("lockfile");
        if !lockfile_path.exists() {
            continue;
        }

        let raw = read_lockfile_shared(&lockfile_path).map_err(|source| {
            DiscoveryError::ReadLockfile {
                path: lockfile_path.clone(),
                source,
            }
        })?;

        let creds =
            parse_lockfile_content(&raw).map_err(|reason| DiscoveryError::InvalidLockfile {
                path: lockfile_path.clone(),
                reason,
            })?;

        return Ok((lockfile_path, creds));
    }

    let searched = candidates
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");

    Err(DiscoveryError::LockfileNotFound { searched })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_riot_product_settings_yaml() {
        let sample = r#"
patching_policy: "manual"
patchline_patching_ask_policy: "ask"
product_install_full_path: "C:/Riot Games/League of Legends"
"#;
        assert_eq!(
            parse_product_settings_yaml(sample),
            Some(PathBuf::from(r"C:\Riot Games\League of Legends"))
        );
    }

    #[test]
    fn parses_single_quoted_and_backslash_product_settings() {
        let sample = "product_install_full_path: 'D:\\Games\\League of Legends'";
        assert_eq!(
            parse_product_settings_yaml(sample),
            Some(PathBuf::from(r"D:\Games\League of Legends"))
        );
    }

    #[test]
    fn parses_valid_lockfile_and_redacts_password_in_debug() {
        let creds = parse_lockfile_content("LeagueClient:12345:54321:SuperSecretToken:https\r\n")
            .expect("debe parsear lockfile válido");

        assert_eq!(creds.process_name, "LeagueClient");
        assert_eq!(creds.pid, 12345);
        assert_eq!(creds.port, 54321);
        assert_eq!(creds.protocol, "https");

        let dbg = format!("{creds:?}");
        assert!(dbg.contains("[REDACTED]"));
        assert!(!dbg.contains("SuperSecretToken"));
    }

    #[test]
    fn rejects_invalid_lockfile() {
        assert!(parse_lockfile_content("").is_err());
        assert!(parse_lockfile_content("LeagueClient:123:456").is_err());
        assert!(parse_lockfile_content("LeagueClient:abc:456:pass:https").is_err());
        assert!(parse_lockfile_content("LeagueClient:123:99999:pass:https").is_err());
        assert!(parse_lockfile_content("LeagueClient:123:456::https").is_err());
    }
}
