use crate::core::state::unix_now_ms;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use thiserror::Error;
use tokio::sync::broadcast;

pub const PAIRING_TTL_MS: u64 = 120_000;
pub const MAX_PAIRING_ATTEMPTS: u8 = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingChallenge {
    pub pair_token: String,
    pub pin: String,
    pub expires_at_ms: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairedDevice {
    pub id: String,
    pub name: String,
    pub token: String,
    #[serde(default)]
    pub client_instance_id: Option<String>,
    pub created_at_ms: u64,
    pub last_seen_ms: u64,
}

impl fmt::Debug for PairedDevice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PairedDevice")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("token", &"[REDACTED]")
            .field("client_instance_id", &"[REDACTED]")
            .field("created_at_ms", &self.created_at_ms)
            .field("last_seen_ms", &self.last_seen_ms)
            .finish()
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicPairedDevice {
    pub id: String,
    pub name: String,
    pub created_at_ms: u64,
    pub last_seen_ms: u64,
}

impl From<&PairedDevice> for PublicPairedDevice {
    fn from(d: &PairedDevice) -> Self {
        Self {
            id: d.id.clone(),
            name: d.name.clone(),
            created_at_ms: d.created_at_ms,
            last_seen_ms: d.last_seen_ms,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PairingOutcome {
    pub device: PairedDevice,
    pub already_paired: bool,
}

#[derive(Debug, Clone)]
pub enum AuthEvent {
    Paired {
        device_name: String,
        already_paired: bool,
    },
    Revoked,
}

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("PIN incorrecto o vencido — generá un código nuevo desde Lamb.")]
    NoChallenge,
    #[error("PIN incorrecto o vencido — generá un código nuevo desde Lamb.")]
    Expired,
    #[error("PIN incorrecto o vencido — generá un código nuevo desde Lamb.")]
    InvalidCode,
    #[error("Demasiados intentos fallidos — generá un código nuevo desde Lamb.")]
    TooManyAttempts,
    #[error("Error guardando dispositivos vinculados: {0}")]
    Persist(#[from] io::Error),
}

struct ActiveChallenge {
    challenge: PairingChallenge,
    failed_attempts: u8,
}

pub struct AuthManager {
    devices_path: PathBuf,
    challenge: RwLock<Option<ActiveChallenge>>,
    devices: RwLock<Vec<PairedDevice>>,
    events_tx: broadcast::Sender<AuthEvent>,
}

impl AuthManager {
    pub fn load(data_dir: &Path) -> Self {
        let devices_path = data_dir.join("devices.json");
        let devices = fs::read_to_string(&devices_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<PairedDevice>>(&raw).ok())
            .unwrap_or_default();
        let (events_tx, _) = broadcast::channel(16);

        Self {
            devices_path,
            challenge: RwLock::new(None),
            devices: RwLock::new(devices),
            events_tx,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<AuthEvent> {
        self.events_tx.subscribe()
    }

    pub fn create_pairing_challenge(&self) -> PairingChallenge {
        self.create_pairing_challenge_at(unix_now_ms())
    }

    pub fn create_pairing_challenge_at(&self, now_ms: u64) -> PairingChallenge {
        let mut token_bytes = [0u8; 18];
        rand::rng().fill_bytes(&mut token_bytes);
        let pair_token = URL_SAFE_NO_PAD.encode(token_bytes);

        let pin_num = rand::rng().next_u32() % 1_000_000;
        let pin = format!("{pin_num:06}");

        let challenge = PairingChallenge {
            pair_token,
            pin,
            expires_at_ms: now_ms.saturating_add(PAIRING_TTL_MS),
        };

        if let Ok(mut guard) = self.challenge.write() {
            *guard = Some(ActiveChallenge {
                challenge: challenge.clone(),
                failed_attempts: 0,
            });
        }
        challenge
    }

    pub fn exchange_pairing(
        &self,
        code: &str,
        device_name: Option<String>,
        client_instance_id: Option<String>,
    ) -> Result<PairingOutcome, AuthError> {
        self.exchange_pairing_at(code, device_name, client_instance_id, unix_now_ms())
    }

    pub fn exchange_pairing_at(
        &self,
        code: &str,
        device_name: Option<String>,
        client_instance_id: Option<String>,
        now_ms: u64,
    ) -> Result<PairingOutcome, AuthError> {
        let trimmed = code.trim();
        let mut guard = self.challenge.write().map_err(|_| AuthError::NoChallenge)?;
        let Some(active) = guard.as_mut() else {
            return Err(AuthError::NoChallenge);
        };

        if now_ms > active.challenge.expires_at_ms {
            *guard = None;
            return Err(AuthError::Expired);
        }

        let matched = constant_time_eq(trimmed, &active.challenge.pair_token)
            || constant_time_eq(trimmed, &active.challenge.pin);
        if !matched {
            active.failed_attempts = active.failed_attempts.saturating_add(1);
            if active.failed_attempts >= MAX_PAIRING_ATTEMPTS {
                *guard = None;
                return Err(AuthError::TooManyAttempts);
            }
            return Err(AuthError::InvalidCode);
        }

        // Token de un solo uso: consumir inmediatamente tras el canje.
        *guard = None;
        drop(guard);

        let clean_name = device_name
            .map(|s| s.trim().chars().take(48).collect::<String>())
            .filter(|s| !s.is_empty());
        let clean_instance_id = client_instance_id
            .map(|s| s.trim().chars().take(64).collect::<String>())
            .filter(|s| !s.is_empty());

        let mut devices = self.devices.write().map_err(|_| AuthError::NoChallenge)?;

        // Anti-duplicado: si el mismo clientInstanceId ya está vinculado, reutilizarlo.
        if let Some(ref inst_id) = clean_instance_id {
            if let Some(existing) = devices
                .iter_mut()
                .find(|d| d.client_instance_id.as_deref() == Some(inst_id.as_str()))
            {
                existing.last_seen_ms = now_ms;
                if let Some(name) = clean_name {
                    existing.name = name;
                }
                let result_dev = existing.clone();
                persist_devices(&self.devices_path, &devices)?;
                drop(devices);
                let _ = self.events_tx.send(AuthEvent::Paired {
                    device_name: result_dev.name.clone(),
                    already_paired: true,
                });
                return Ok(PairingOutcome {
                    device: result_dev,
                    already_paired: true,
                });
            }
        }

        let mut id_bytes = [0u8; 6];
        let mut tok_bytes = [0u8; 32];
        rand::rng().fill_bytes(&mut id_bytes);
        rand::rng().fill_bytes(&mut tok_bytes);

        let fallback_name = format!("Celular #{}", devices.len() + 1);
        let device = PairedDevice {
            id: to_hex(&id_bytes),
            name: clean_name.unwrap_or(fallback_name),
            token: to_hex(&tok_bytes),
            client_instance_id: clean_instance_id,
            created_at_ms: now_ms,
            last_seen_ms: now_ms,
        };

        devices.push(device.clone());
        persist_devices(&self.devices_path, &devices)?;
        drop(devices);
        let _ = self.events_tx.send(AuthEvent::Paired {
            device_name: device.name.clone(),
            already_paired: false,
        });
        Ok(PairingOutcome {
            device,
            already_paired: false,
        })
    }

    pub fn verify_token(&self, token: &str) -> Option<String> {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            return None;
        }
        let mut devices = self.devices.write().ok()?;
        let found = devices
            .iter_mut()
            .find(|d| constant_time_eq(trimmed, &d.token))?;
        found.last_seen_ms = unix_now_ms();
        Some(found.id.clone())
    }

    pub fn device_count(&self) -> usize {
        self.devices.read().map(|d| d.len()).unwrap_or(0)
    }

    pub fn list_devices(&self) -> Vec<PublicPairedDevice> {
        let Ok(devices) = self.devices.read() else {
            return Vec::new();
        };
        let mut out: Vec<PublicPairedDevice> = devices.iter().map(PublicPairedDevice::from).collect();
        out.sort_by_key(|d| d.created_at_ms);
        out
    }

    pub fn revoke_device(&self, device_id: &str) -> io::Result<bool> {
        let removed = {
            let Ok(mut devices) = self.devices.write() else {
                return Ok(false);
            };
            let before = devices.len();
            devices.retain(|d| d.id != device_id);
            let changed = devices.len() != before;
            if changed {
                persist_devices(&self.devices_path, &devices)?;
            }
            changed
        };
        if removed {
            let _ = self.events_tx.send(AuthEvent::Revoked);
        }
        Ok(removed)
    }

    pub fn revoke_all(&self) -> io::Result<()> {
        if let Ok(mut devices) = self.devices.write() {
            devices.clear();
            persist_devices(&self.devices_path, &devices)?;
        }
        let _ = self.events_tx.send(AuthEvent::Revoked);
        Ok(())
    }
}

/// Deriva un nombre legible como respaldo del lado del servidor a partir del User-Agent.
pub fn infer_device_name_from_user_agent(ua: Option<&str>) -> Option<String> {
    let ua = ua?.trim();
    if ua.is_empty() {
        return None;
    }

    let device = if ua.contains("iPhone") {
        "iPhone"
    } else if ua.contains("iPad") {
        "iPad"
    } else if ua.contains("SM-") || ua.contains("SamsungBrowser") || ua.contains("Samsung") {
        "Samsung"
    } else if ua.contains("Pixel") {
        "Pixel"
    } else if ua.contains("Redmi")
        || ua.contains("POCO")
        || ua.contains("Mi ")
        || ua.contains("Xiaomi")
        || ua.contains("M2")
    {
        "Xiaomi"
    } else if ua.contains("Motorola") || ua.contains("moto ") {
        "Motorola"
    } else if ua.contains("Android") {
        "Android"
    } else if ua.contains("Windows") {
        "PC Windows"
    } else if ua.contains("Macintosh") {
        "Mac"
    } else {
        return None;
    };

    let browser = if ua.contains("Brave") {
        "Brave"
    } else if ua.contains("EdgA") || ua.contains("EdgiOS") || ua.contains("Edg/") {
        "Edge"
    } else if ua.contains("OPR/") || ua.contains("Opera") {
        "Opera"
    } else if ua.contains("Firefox") || ua.contains("FxiOS") {
        "Firefox"
    } else if ua.contains("SamsungBrowser") {
        "Samsung Internet"
    } else if ua.contains("CriOS") || ua.contains("Chrome/") {
        "Chrome"
    } else if ua.contains("Safari/") && (ua.contains("iPhone") || ua.contains("iPad") || ua.contains("Macintosh")) {
        "Safari"
    } else {
        return Some(device.to_string());
    };

    Some(format!("{device} · {browser}"))
}

fn persist_devices(path: &Path, devices: &[PairedDevice]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(devices).map_err(io::Error::other)?;
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, json)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let a = a.as_bytes();
    let b = b.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kindred_link_auth_{name}_{}", unix_now_ms()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn pairing_is_single_use_and_redacts_token_in_debug() {
        let dir = temp_dir("single_use");
        let auth = AuthManager::load(&dir);
        let challenge = auth.create_pairing_challenge_at(1_000);

        let outcome = auth
            .exchange_pairing_at(
                &challenge.pair_token,
                Some("Mi Celu".to_string()),
                Some("inst-1".to_string()),
                2_000,
            )
            .expect("debe aceptar pair_token");
        let dev = outcome.device;
        assert!(!outcome.already_paired);
        assert!(auth.verify_token(&dev.token).is_some());
        assert_eq!(auth.device_count(), 1);

        let dbg = format!("{dev:?}");
        assert!(dbg.contains("[REDACTED]"));
        assert!(!dbg.contains(&dev.token));
        assert!(!dbg.contains("inst-1"));

        // Reutilización debe fallar
        assert!(auth
            .exchange_pairing_at(&challenge.pair_token, None, None, 2_500)
            .is_err());

        auth.revoke_all().unwrap();
        assert_eq!(auth.device_count(), 0);
        assert!(auth.verify_token(&dev.token).is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn supports_pin_fallback_names_and_rejects_expired_challenge() {
        let dir = temp_dir("pin_exp");
        let auth = AuthManager::load(&dir);
        let c1 = auth.create_pairing_challenge_at(10_000);
        let o1 = auth
            .exchange_pairing_at(&c1.pin, None, None, 15_000)
            .expect("debe aceptar PIN de 6 dígitos");
        assert_eq!(o1.device.name, "Celular #1");

        let c2 = auth.create_pairing_challenge_at(10_000);
        let o2 = auth
            .exchange_pairing_at(&c2.pin, None, None, 16_000)
            .expect("debe aceptar segundo dispositivo");
        assert_eq!(o2.device.name, "Celular #2");

        let c3 = auth.create_pairing_challenge_at(10_000);
        let err = auth
            .exchange_pairing_at(&c3.pin, None, None, 10_000 + PAIRING_TTL_MS + 1)
            .unwrap_err();
        assert!(matches!(err, AuthError::Expired));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn deduplicates_by_client_instance_id_and_revokes_individually() {
        let dir = temp_dir("dedup");
        let auth = AuthManager::load(&dir);

        let c1 = auth.create_pairing_challenge_at(1_000);
        let first = auth
            .exchange_pairing_at(
                &c1.pin,
                Some("Samsung · Brave".to_string()),
                Some("uuid-abc".to_string()),
                2_000,
            )
            .unwrap();
        assert!(!first.already_paired);
        assert_eq!(auth.device_count(), 1);

        // Volver a emparejar el mismo clientInstanceId no duplica y reutiliza token/id.
        let c2 = auth.create_pairing_challenge_at(3_000);
        let second = auth
            .exchange_pairing_at(
                &c2.pin,
                Some("Samsung · Brave".to_string()),
                Some("uuid-abc".to_string()),
                4_000,
            )
            .unwrap();
        assert!(second.already_paired);
        assert_eq!(second.device.id, first.device.id);
        assert_eq!(second.device.token, first.device.token);
        assert_eq!(auth.device_count(), 1);

        // Agregar otro dispositivo distinto y revocar solo el primero.
        let c3 = auth.create_pairing_challenge_at(5_000);
        let other = auth
            .exchange_pairing_at(
                &c3.pin,
                Some("iPhone · Safari".to_string()),
                Some("uuid-xyz".to_string()),
                6_000,
            )
            .unwrap();
        assert_eq!(auth.device_count(), 2);

        assert!(auth.revoke_device(&first.device.id).unwrap());
        assert!(!auth.revoke_device("inexistente").unwrap());
        assert_eq!(auth.device_count(), 1);
        assert!(auth.verify_token(&first.device.token).is_none());
        assert!(auth.verify_token(&other.device.token).is_some());

        let list = auth.list_devices();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "iPhone · Safari");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalidates_challenge_after_max_failed_attempts() {
        let dir = temp_dir("lockout");
        let auth = AuthManager::load(&dir);
        let challenge = auth.create_pairing_challenge_at(1_000);

        for i in 1..MAX_PAIRING_ATTEMPTS {
            let err = auth
                .exchange_pairing_at("000000", None, None, 1_000 + u64::from(i))
                .unwrap_err();
            assert!(
                matches!(err, AuthError::InvalidCode),
                "intento {i} debió fallar con InvalidCode"
            );
        }

        let lockout = auth
            .exchange_pairing_at("000000", None, None, 1_100)
            .unwrap_err();
        assert!(matches!(lockout, AuthError::TooManyAttempts));

        // Incluso con el PIN correcto, el reto ya fue invalidado.
        let after = auth
            .exchange_pairing_at(&challenge.pin, None, None, 1_200)
            .unwrap_err();
        assert!(matches!(after, AuthError::NoChallenge));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn infers_readable_device_name_from_user_agent() {
        assert_eq!(
            infer_device_name_from_user_agent(Some(
                "Mozilla/5.0 (Linux; Android 14; SM-S918B) AppleWebKit/537.36 Chrome/126.0.0.0 Mobile Safari/537.36 Brave/1.67"
            )),
            Some("Samsung · Brave".to_string())
        );
        assert_eq!(
            infer_device_name_from_user_agent(Some(
                "Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 Version/17.5 Mobile/15E148 Safari/604.1"
            )),
            Some("iPhone · Safari".to_string())
        );
        assert_eq!(
            infer_device_name_from_user_agent(Some(
                "Mozilla/5.0 (Linux; Android 14; Pixel 8) Chrome/125.0.0.0 Mobile Safari/537.36"
            )),
            Some("Pixel · Chrome".to_string())
        );
        assert_eq!(infer_device_name_from_user_agent(None), None);
    }
}
