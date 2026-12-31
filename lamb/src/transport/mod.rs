pub mod auth;
pub mod lan;
pub mod net_ip;

use crate::config::AppConfig;
use crate::core::engine::LambEngine;
use crate::ddragon::cache::DDragonCache;
use crate::transport::auth::AuthManager;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

/// Contexto compartido desacoplado de la implementación concreta de red.
/// En Fase 2 permitirá montar un `RelayTransport` (datos móviles) y un `PushNotifier`
/// consumiendo `engine.subscribe_events()` sin modificar el motor ni la LCU.
#[derive(Clone)]
pub struct TransportContext {
    pub engine: Arc<LambEngine>,
    pub ddragon: Arc<DDragonCache>,
    pub auth: Arc<AuthManager>,
    pub config: Arc<RwLock<AppConfig>>,
    pub data_dir: PathBuf,
}
