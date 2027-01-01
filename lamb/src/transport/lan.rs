use crate::config::{normalize_supported_locale, save_config, FlashSlot, DEFAULT_LOCALE};
use crate::core::activity::ActivityOutcome;
use crate::core::commands::ClientCommand;
use crate::core::engine::CommandError;
use crate::core::state::{unix_now_ms, GameflowPhase};
use crate::transport::auth::infer_device_name_from_user_agent;
use crate::transport::net_ip::list_lan_interfaces;
use crate::transport::TransportContext;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path as AxumPath, Query, State};
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(RustEmbed)]
#[folder = "../wolf/dist"]
struct WolfAssets;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PairRequest {
    code: String,
    device_name: Option<String>,
    client_instance_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PairResponse {
    token: String,
    device_id: String,
    device_name: String,
    already_paired: bool,
}

#[derive(Debug, Deserialize)]
struct WsQuery {
    token: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecommendedRunesQuery {
    champion_id: i64,
    position: Option<String>,
    map_id: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct ChatQuery {
    scope: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PreferencesRequest {
    flash_slot: Option<FlashSlot>,
    locale: Option<String>,
}

/// Construye el router HTTP/WS LAN desacoplado de la consola y del bind TCP.
/// Sirve el cliente móvil PWA (`wolf/dist`) embebido directamente dentro del ejecutable `lamb.exe`.
pub fn build_router(ctx: TransportContext) -> Router {
    Router::new()
        .route("/api/v1/health", get(health_handler))
        .route("/api/v1/auth/pair", post(pair_handler))
        .route("/api/v1/devices", get(devices_list_handler))
        .route("/api/v1/devices/{id}", delete(revoke_device_handler))
        .route("/api/v1/lcu/rescan", post(lcu_rescan_handler))
        .route("/api/v1/state", get(state_handler))
        .route("/api/v1/preferences", post(preferences_handler))
        .route("/api/v1/command", post(command_handler))
        .route("/api/v1/friends", get(friends_handler))
        .route("/api/v1/runes/recommended", get(recommended_runes_handler))
        .route("/api/v1/champ-select/skins", get(champ_select_skins_handler))
        .route("/api/v1/chat/messages", get(chat_messages_handler))
        .route("/api/v1/ws", get(ws_handler))
        .route("/api/v1/ddragon/catalog", get(ddragon_catalog_handler))
        .route("/api/v1/assets/ddragon/{*path}", get(ddragon_asset_handler))
        .fallback(embedded_wolf_handler)
        .with_state(ctx)
}

async fn embedded_wolf_handler(uri: Uri) -> Response {
    let raw_path = uri.path().trim_start_matches('/');

    // Nunca interceptar rutas /api desconocidas con index.html.
    if raw_path.starts_with("api/") {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "endpoint no encontrado" })),
        )
            .into_response();
    }

    let candidate = if raw_path.is_empty() {
        "index.html"
    } else {
        raw_path
    };

    if let Some(file) = WolfAssets::get(candidate) {
        let mime = match candidate {
            "manifest.webmanifest" => "application/manifest+json; charset=utf-8".to_string(),
            "sw.js" => "application/javascript; charset=utf-8".to_string(),
            _ => mime_guess::from_path(candidate)
                .first_or_octet_stream()
                .to_string(),
        };
        let cache_control = if candidate.starts_with("assets/") || candidate.starts_with("icons/") {
            "public, max-age=31536000, immutable"
        } else {
            "no-cache"
        };
        return (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, mime),
                (header::CACHE_CONTROL, cache_control.to_string()),
            ],
            file.data.into_owned(),
        )
            .into_response();
    }

    // Fallback SPA hacia index.html para rutas cliente sin extensión.
    if let Some(index) = WolfAssets::get("index.html") {
        return (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8".to_string()),
                (header::CACHE_CONTROL, "no-cache".to_string()),
            ],
            index.data.into_owned(),
        )
            .into_response();
    }

    (StatusCode::NOT_FOUND, "Wolf UI no embebida").into_response()
}

async fn health_handler(State(ctx): State<TransportContext>) -> Json<Value> {
    let snapshot = ctx.engine.snapshot();
    Json(json!({
        "status": "ok",
        "service": "lamb",
        "version": env!("CARGO_PKG_VERSION"),
        "lcuConnected": snapshot.lcu_connected,
        "phase": snapshot.phase,
    }))
}

async fn pair_handler(
    State(ctx): State<TransportContext>,
    headers: HeaderMap,
    Json(req): Json<PairRequest>,
) -> Response {
    let device_name = req
        .device_name
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            let ua = headers
                .get(header::USER_AGENT)
                .and_then(|v| v.to_str().ok());
            infer_device_name_from_user_agent(ua)
        });

    match ctx
        .auth
        .exchange_pairing(&req.code, device_name, req.client_instance_id)
    {
        Ok(outcome) => {
            if let Ok(mut cfg) = ctx.config.write() {
                let ifaces = list_lan_interfaces(cfg.preferred_lan_ip.as_deref());
                if let Some(first) = ifaces.first() {
                    let ip_str = first.ip.to_string();
                    if cfg.last_lan_ip.as_deref() != Some(ip_str.as_str()) {
                        cfg.last_lan_ip = Some(ip_str);
                        let _ = save_config(&ctx.data_dir, &cfg);
                    }
                }
            }
            (
                StatusCode::OK,
                Json(PairResponse {
                    token: outcome.device.token,
                    device_id: outcome.device.id,
                    device_name: outcome.device.name,
                    already_paired: outcome.already_paired,
                }),
            )
                .into_response()
        }
        Err(err) => (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn devices_list_handler(
    State(ctx): State<TransportContext>,
    headers: HeaderMap,
) -> Response {
    let Some(current_id) = extract_and_verify_bearer(&ctx, &headers) else {
        return unauthorized_response();
    };
    (
        StatusCode::OK,
        Json(json!({
            "devices": ctx.auth.list_devices(),
            "currentDeviceId": current_id,
        })),
    )
        .into_response()
}

async fn revoke_device_handler(
    State(ctx): State<TransportContext>,
    headers: HeaderMap,
    AxumPath(device_id): AxumPath<String>,
) -> Response {
    if extract_and_verify_bearer(&ctx, &headers).is_none() {
        return unauthorized_response();
    }
    match ctx.auth.revoke_device(&device_id) {
        Ok(true) => (StatusCode::OK, Json(json!({ "revoked": true }))).into_response(),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Ese dispositivo ya no está vinculado." })),
        )
            .into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "No se pudo actualizar la lista de dispositivos." })),
        )
            .into_response(),
    }
}

async fn lcu_rescan_handler(
    State(ctx): State<TransportContext>,
    headers: HeaderMap,
) -> Response {
    if extract_and_verify_bearer(&ctx, &headers).is_none() {
        return unauthorized_response();
    }
    let result = ctx.engine.rescan_lcu().await;
    (
        StatusCode::OK,
        Json(json!({
            "lcuConnected": result.lcu_connected,
            "lockfileFound": result.lockfile_found,
            "message": result.message,
            "state": ctx.engine.snapshot(),
        })),
    )
        .into_response()
}

async fn state_handler(State(ctx): State<TransportContext>, headers: HeaderMap) -> Response {
    if extract_and_verify_bearer(&ctx, &headers).is_none() {
        return unauthorized_response();
    }
    ctx.engine.ensure_hydrated_if_incomplete().await;
    ctx.engine.refresh_received_invitations_throttled(2_000).await;
    Json(ctx.engine.snapshot()).into_response()
}

async fn preferences_handler(
    State(ctx): State<TransportContext>,
    headers: HeaderMap,
    Json(req): Json<PreferencesRequest>,
) -> Response {
    if extract_and_verify_bearer(&ctx, &headers).is_none() {
        return unauthorized_response();
    }

    let normalized_locale = match req.locale.as_deref() {
        Some(raw) => match normalize_supported_locale(raw) {
            Some(loc) => Some(loc),
            None => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "Idioma no soportado." })),
                )
                    .into_response();
            }
        },
        None => None,
    };

    if req.flash_slot.is_none() && normalized_locale.is_none() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Preferencia inválida." })),
        )
            .into_response();
    }

    let cfg_snapshot = match ctx.config.write() {
        Ok(mut cfg) => {
            if let Some(slot) = req.flash_slot {
                cfg.flash_slot = slot;
            }
            if let Some(loc) = normalized_locale {
                cfg.locale = loc.to_string();
            }
            cfg.clone()
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "No se pudo actualizar la configuración en Lamb." })),
            )
                .into_response();
        }
    };

    if save_config(&ctx.data_dir, &cfg_snapshot).is_err() {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "No se pudo guardar la preferencia en Lamb." })),
        )
            .into_response();
    }

    let mut updated = ctx.engine.snapshot();
    if let Some(slot) = req.flash_slot {
        updated = ctx.engine.set_flash_slot(slot);
        ctx.engine.record_activity(
            format!("Wolf: Flash en {}", slot.label_es()),
            ActivityOutcome::Info,
        );
    }
    if let Some(loc) = normalized_locale {
        updated = ctx.engine.set_locale(loc.to_string());
        ctx.engine.record_activity(
            format!("Wolf: idioma {}", crate::config::locale_region_label(loc)),
            ActivityOutcome::Info,
        );
    }
    (StatusCode::OK, Json(updated)).into_response()
}

async fn friends_handler(State(ctx): State<TransportContext>, headers: HeaderMap) -> Response {
    if extract_and_verify_bearer(&ctx, &headers).is_none() {
        return unauthorized_response();
    }
    match ctx.engine.fetch_friends().await {
        Ok(friends) => (StatusCode::OK, Json(friends)).into_response(),
        Err(CommandError::LcuDisconnected) => (
            StatusCode::CONFLICT,
            Json(json!({ "error": "Cliente de League of Legends no detectado — en espera." })),
        )
            .into_response(),
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn recommended_runes_handler(
    State(ctx): State<TransportContext>,
    headers: HeaderMap,
    Query(query): Query<RecommendedRunesQuery>,
) -> Response {
    if extract_and_verify_bearer(&ctx, &headers).is_none() {
        return unauthorized_response();
    }
    let pos = query.position.as_deref().unwrap_or("NONE");
    let map_id = query.map_id.unwrap_or(11);
    match ctx
        .engine
        .fetch_recommended_runes(query.champion_id, pos, map_id)
        .await
    {
        Ok(pages) => (StatusCode::OK, Json(pages)).into_response(),
        Err(CommandError::LcuDisconnected) => (
            StatusCode::CONFLICT,
            Json(json!({ "error": "Cliente de League of Legends no detectado — en espera." })),
        )
            .into_response(),
        Err(CommandError::InvalidInput(msg)) => {
            (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response()
        }
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn champ_select_skins_handler(
    State(ctx): State<TransportContext>,
    headers: HeaderMap,
) -> Response {
    if extract_and_verify_bearer(&ctx, &headers).is_none() {
        return unauthorized_response();
    }
    match ctx.engine.fetch_champ_select_skins().await {
        Ok(skins) => (StatusCode::OK, Json(skins)).into_response(),
        Err(CommandError::LcuDisconnected) => (
            StatusCode::CONFLICT,
            Json(json!({ "error": "Cliente de League of Legends no detectado — en espera." })),
        )
            .into_response(),
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn chat_messages_handler(
    State(ctx): State<TransportContext>,
    headers: HeaderMap,
    Query(query): Query<ChatQuery>,
) -> Response {
    if extract_and_verify_bearer(&ctx, &headers).is_none() {
        return unauthorized_response();
    }
    let scope = query.scope.as_deref().unwrap_or("champSelect");
    match ctx.engine.fetch_readonly_chat(scope).await {
        Ok(chat) => (StatusCode::OK, Json(chat)).into_response(),
        Err(CommandError::LcuDisconnected) => (
            StatusCode::CONFLICT,
            Json(json!({ "error": "Cliente de League of Legends no detectado — en espera." })),
        )
            .into_response(),
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn command_handler(
    State(ctx): State<TransportContext>,
    headers: HeaderMap,
    Json(cmd): Json<ClientCommand>,
) -> Response {
    if extract_and_verify_bearer(&ctx, &headers).is_none() {
        return unauthorized_response();
    }

    match ctx.engine.execute_command(cmd).await {
        Ok(updated_state) => (StatusCode::OK, Json(updated_state)).into_response(),
        Err(CommandError::LcuDisconnected) => (
            StatusCode::CONFLICT,
            Json(json!({ "error": "Cliente de League of Legends no detectado — en espera." })),
        )
            .into_response(),
        Err(CommandError::InvalidInput(msg)) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": msg })),
        )
            .into_response(),
        Err(CommandError::Lcu(_)) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({
                "error": "La acción no se aplicó porque cambió el turno o la fase en el cliente."
            })),
        )
            .into_response(),
    }
}

async fn ws_handler(
    State(ctx): State<TransportContext>,
    headers: HeaderMap,
    Query(query): Query<WsQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    let authorized = extract_and_verify_bearer(&ctx, &headers).is_some()
        || query
            .token
            .as_deref()
            .and_then(|tok| ctx.auth.verify_token(tok))
            .is_some();

    if !authorized {
        return unauthorized_response();
    }

    ws.on_upgrade(move |socket| handle_ws_client(socket, ctx))
}

async fn handle_ws_client(mut socket: WebSocket, ctx: TransportContext) {
    let mut rx = ctx.engine.subscribe_state();

    // Enviar snapshot inicial inmediatamente al conectar/reconectar.
    let initial = rx.borrow().clone();
    if send_snapshot(&mut socket, &initial).await.is_err() {
        return;
    }

    let mut invite_tick = tokio::time::interval_at(
        tokio::time::Instant::now() + std::time::Duration::from_secs(4),
        std::time::Duration::from_secs(4),
    );
    invite_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            changed = rx.changed() => {
                if changed.is_err() {
                    break;
                }
                let next = rx.borrow().clone();
                if send_snapshot(&mut socket, &next).await.is_err() {
                    break;
                }
            }
            _ = invite_tick.tick() => {
                let should_poll = {
                    let snap = rx.borrow();
                    snap.lcu_connected
                        && matches!(
                            snap.phase,
                            GameflowPhase::None
                                | GameflowPhase::Lobby
                                | GameflowPhase::Matchmaking
                                | GameflowPhase::WaitingForStats
                                | GameflowPhase::EndOfGame
                        )
                };
                if should_poll {
                    ctx.engine.refresh_received_invitations_throttled(3_500).await;
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(val) = serde_json::from_str::<Value>(&text) {
                            if val.get("type").and_then(Value::as_str) == Some("ping") {
                                let pong = json!({
                                    "type": "pong",
                                    "serverTimeMs": unix_now_ms(),
                                })
                                .to_string();
                                if socket.send(Message::Text(pong.into())).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        if socket.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    Some(Ok(_)) => {}
                }
            }
        }
    }
}

async fn send_snapshot(
    socket: &mut WebSocket,
    state: &crate::core::state::KindredState,
) -> Result<(), ()> {
    let payload = json!({
        "type": "snapshot",
        "state": state,
    })
    .to_string();
    socket
        .send(Message::Text(payload.into()))
        .await
        .map_err(|_| ())
}

async fn ddragon_catalog_handler(
    State(ctx): State<TransportContext>,
    headers: HeaderMap,
) -> Response {
    if extract_and_verify_bearer(&ctx, &headers).is_none() {
        return unauthorized_response();
    }

    let client_version = ctx.engine.snapshot().client_version;
    let locale = ctx
        .config
        .read()
        .map(|c| c.locale.clone())
        .unwrap_or_else(|_| DEFAULT_LOCALE.to_string());
    match ctx
        .ddragon
        .get_catalog(&locale, client_version.as_deref())
        .await
    {
        Ok(catalog) => (StatusCode::OK, Json(catalog)).into_response(),
        Err(_) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({
                "error": "No se pudieron descargar los datos del parche (reintentando...)."
            })),
        )
            .into_response(),
    }
}

async fn ddragon_asset_handler(
    State(ctx): State<TransportContext>,
    AxumPath(path): AxumPath<String>,
) -> Response {
    let client_version = ctx.engine.snapshot().client_version;
    match ctx
        .ddragon
        .get_asset_bytes(&path, client_version.as_deref())
        .await
    {
        Ok((bytes, content_type)) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, content_type),
                (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            ],
            bytes,
        )
            .into_response(),
        Err(crate::ddragon::cache::DDragonError::InvalidAssetPath(msg)) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": msg })),
        )
            .into_response(),
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

fn extract_and_verify_bearer(ctx: &TransportContext, headers: &HeaderMap) -> Option<String> {
    let auth_header = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let token = auth_header.strip_prefix("Bearer ")?;
    ctx.auth.verify_token(token)
}

fn unauthorized_response() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "Este dispositivo fue desvinculado desde la PC." })),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::core::engine::LambEngine;
    use crate::ddragon::cache::DDragonCache;
    use crate::transport::auth::AuthManager;
    use std::sync::Arc;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn health_pairing_and_authenticated_state_flow() {
        let dir = std::env::temp_dir().join(format!("kindred_link_lan_{}", unix_now_ms()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let cfg = AppConfig::default();
        let ddragon = Arc::new(DDragonCache::new(&dir).unwrap());
        let auth = Arc::new(AuthManager::load(&dir));
        let engine = LambEngine::new(
            None,
            cfg.locale.clone(),
            cfg.flash_slot,
            Arc::clone(&ddragon),
        );
        let challenge = auth.create_pairing_challenge();

        let app = build_router(TransportContext {
            engine,
            ddragon,
            auth: Arc::clone(&auth),
            config: Arc::new(std::sync::RwLock::new(cfg)),
            data_dir: dir.clone(),
        });

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let http = reqwest::Client::new();
        let base = format!("http://{addr}");

        let health: Value = http
            .get(format!("{base}/api/v1/health"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(health["status"], "ok");
        assert_eq!(health["service"], "lamb");

        let unauth_status = http
            .get(format!("{base}/api/v1/state"))
            .send()
            .await
            .unwrap()
            .status();
        assert_eq!(unauth_status, StatusCode::UNAUTHORIZED);

        let pair_resp: Value = http
            .post(format!("{base}/api/v1/auth/pair"))
            .json(&json!({
                "code": challenge.pin,
                "deviceName": "Test Phone",
                "clientInstanceId": "inst-test-1"
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let token = pair_resp["token"].as_str().unwrap();
        assert_eq!(pair_resp["alreadyPaired"], false);

        // Re-vincular con el mismo clientInstanceId no duplica el dispositivo.
        let c2 = auth.create_pairing_challenge();
        let dup_resp: Value = http
            .post(format!("{base}/api/v1/auth/pair"))
            .json(&json!({
                "code": c2.pin,
                "deviceName": "Test Phone",
                "clientInstanceId": "inst-test-1"
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(dup_resp["alreadyPaired"], true);
        assert_eq!(auth.device_count(), 1);

        // Listar dispositivos y verificar rescan LCU autenticado.
        let devices_resp: Value = http
            .get(format!("{base}/api/v1/devices"))
            .bearer_auth(token)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(devices_resp["devices"].as_array().unwrap().len(), 1);

        let rescan_resp: Value = http
            .post(format!("{base}/api/v1/lcu/rescan"))
            .bearer_auth(token)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(rescan_resp.get("lcuConnected").is_some());
        assert!(rescan_resp.get("message").and_then(Value::as_str).is_some());

        // Agregar un segundo dispositivo y revocar solo el segundo individualmente.
        let c3 = auth.create_pairing_challenge();
        let dev2: Value = http
            .post(format!("{base}/api/v1/auth/pair"))
            .json(&json!({
                "code": c3.pin,
                "deviceName": "Otro Celular",
                "clientInstanceId": "inst-test-2"
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let dev2_id = dev2["deviceId"].as_str().unwrap();
        assert_eq!(auth.device_count(), 2);

        let del_status = http
            .delete(format!("{base}/api/v1/devices/{dev2_id}"))
            .bearer_auth(token)
            .send()
            .await
            .unwrap()
            .status();
        assert_eq!(del_status, StatusCode::OK);
        assert_eq!(auth.device_count(), 1);

        let state_resp = http
            .get(format!("{base}/api/v1/state"))
            .bearer_auth(token)
            .send()
            .await
            .unwrap();
        assert_eq!(state_resp.status(), StatusCode::OK);
        let state_json: Value = state_resp.json().await.unwrap();
        assert_eq!(state_json["locale"], "es_MX");
        assert_eq!(state_json["flashSlot"], "auto");
        assert_eq!(state_json["phase"], "Disconnected");

        // Actualizar preferencia de Flash e idioma desde Wolf y verificar persistencia en config.json.
        let pref_resp: Value = http
            .post(format!("{base}/api/v1/preferences"))
            .bearer_auth(token)
            .json(&json!({ "flashSlot": "f", "locale": "es_AR" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(pref_resp["flashSlot"], "f");
        assert_eq!(pref_resp["locale"], "es_AR");

        let state_after: Value = http
            .get(format!("{base}/api/v1/state"))
            .bearer_auth(token)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(state_after["flashSlot"], "f");
        assert_eq!(state_after["locale"], "es_AR");

        let reloaded_cfg = crate::config::load_or_default(&dir).unwrap();
        assert_eq!(reloaded_cfg.flash_slot, FlashSlot::F);
        assert_eq!(reloaded_cfg.locale, "es_AR");

        // Verificar que Wolf PWA está embebida dentro de Lamb y /api/* desconocido da 404 JSON
        let index_resp = http.get(format!("{base}/")).send().await.unwrap();
        assert_eq!(index_resp.status(), StatusCode::OK);
        let index_body = index_resp.text().await.unwrap();
        assert!(index_body.contains("Wolf"));

        let manifest_resp = http
            .get(format!("{base}/manifest.webmanifest"))
            .send()
            .await
            .unwrap();
        assert_eq!(manifest_resp.status(), StatusCode::OK);

        let api_404 = http
            .get(format!("{base}/api/v1/does-not-exist"))
            .send()
            .await
            .unwrap();
        assert_eq!(api_404.status(), StatusCode::NOT_FOUND);

        // No debe exponer CORS wildcard.
        let health_headers = http
            .get(format!("{base}/api/v1/health"))
            .header("Origin", "https://evil.example")
            .send()
            .await
            .unwrap();
        assert!(health_headers
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .is_none());

        // Tras revocar dispositivos, tanto REST como el upgrade WS devuelven 401.
        auth.revoke_all().unwrap();
        let revoked_state = http
            .get(format!("{base}/api/v1/state"))
            .bearer_auth(token)
            .send()
            .await
            .unwrap();
        assert_eq!(revoked_state.status(), StatusCode::UNAUTHORIZED);

        let revoked_ws = http
            .get(format!("{base}/api/v1/ws?token={token}"))
            .header(header::CONNECTION, "Upgrade")
            .header(header::UPGRADE, "websocket")
            .header("Sec-WebSocket-Version", "13")
            .header("Sec-WebSocket-Key", "dGhlIHNhbXBsZSBub25jZQ==")
            .send()
            .await
            .unwrap();
        assert_eq!(revoked_ws.status(), StatusCode::UNAUTHORIZED);

        server.abort();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
