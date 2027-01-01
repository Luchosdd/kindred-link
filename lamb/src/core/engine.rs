use crate::config::FlashSlot;
use crate::core::activity::{ActivityEntry, ActivityLog, ActivityOutcome};
use crate::core::commands::{ClientCommand, SwapAction};
use crate::core::events::DomainEvent;
use crate::core::state::{
    extract_inline_lobby_member_names, is_active_invitation_state, is_arena_mode,
    order_recommended_spells, parse_active_match_summary, parse_champ_select_state,
    parse_chat_messages, parse_friend_name_maps, parse_friend_short_name_maps, parse_friends_list,
    parse_lobby_state_with_names, parse_lol_queues, parse_party_invitations,
    parse_queue_penalties, parse_ready_check_state, parse_received_invitations,
    parse_recommended_pages, parse_runes_state, parse_skin_carousel, unix_now_ms,
    ActiveMatchSummary, ChampSelectAction, ChampSelectMeta, ChampSelectSkinsResponse,
    FriendSummary, GameflowPhase, KindredState, ReadOnlyChatResponse, RecommendedRunePage,
    SwapKind,
};
use crate::ddragon::cache::DDragonCache;
use crate::lcu::client::{LcuClient, LcuError, LcuWsClient, MVP_LCU_EVENTS};
use crate::lcu::discovery::discover_lockfile;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;
use tokio::sync::{broadcast, watch, Notify, RwLock};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuRescanResult {
    pub lcu_connected: bool,
    pub lockfile_found: bool,
    pub message: String,
}

#[derive(Debug, Error)]
pub enum CommandError {
    #[error("League of Legends no está conectado")]
    LcuDisconnected,
    #[error("parámetro inválido: {0}")]
    InvalidInput(String),
    #[error("error ejecutando comando en la LCU: {0}")]
    Lcu(#[from] LcuError),
}

struct ChampSelectCache {
    is_arena: bool,
    pickable_champion_ids: Vec<i64>,
    bannable_champion_ids: Vec<i64>,
    crowd_favorite_champion_ids: Vec<i64>,
    bravery_champion_id: Option<i64>,
    rerolls_remaining: u32,
}

impl ChampSelectCache {
    fn empty() -> Self {
        Self {
            is_arena: false,
            pickable_champion_ids: Vec::new(),
            bannable_champion_ids: Vec::new(),
            crowd_favorite_champion_ids: Vec::new(),
            bravery_champion_id: None,
            rerolls_remaining: 0,
        }
    }
}

/// Motor central de Lamb (fuente única de verdad agnóstica del transporte).
pub struct LambEngine {
    custom_install_path: Option<PathBuf>,
    ddragon: Arc<DDragonCache>,
    state_tx: watch::Sender<KindredState>,
    events_tx: broadcast::Sender<DomainEvent>,
    rescan_notify: Arc<Notify>,
    active_lcu: RwLock<Option<LcuClient>>,
    local_summoner_id: RwLock<Option<i64>>,
    local_puuid: RwLock<Option<String>>,
    lobby_names_by_id: RwLock<HashMap<i64, String>>,
    lobby_names_by_puuid: RwLock<HashMap<String, String>>,
    last_invitations_refresh_ms: AtomicU64,
    last_hydration_retry_ms: AtomicU64,
    cs_cache: RwLock<ChampSelectCache>,
    last_cs_phase: RwLock<String>,
    notified_turns: RwLock<HashSet<i64>>,
    last_ready_check_active: RwLock<bool>,
    last_error: std::sync::RwLock<Option<String>>,
    activity: ActivityLog,
}

impl LambEngine {
    pub fn new(
        custom_install_path: Option<PathBuf>,
        locale: String,
        flash_slot: FlashSlot,
        ddragon: Arc<DDragonCache>,
    ) -> Arc<Self> {
        let initial = KindredState::disconnected(locale, flash_slot);
        let (state_tx, _) = watch::channel(initial);
        let (events_tx, _) = broadcast::channel(64);

        Arc::new(Self {
            custom_install_path,
            ddragon,
            state_tx,
            events_tx,
            rescan_notify: Arc::new(Notify::new()),
            active_lcu: RwLock::new(None),
            local_summoner_id: RwLock::new(None),
            local_puuid: RwLock::new(None),
            lobby_names_by_id: RwLock::new(HashMap::new()),
            lobby_names_by_puuid: RwLock::new(HashMap::new()),
            last_invitations_refresh_ms: AtomicU64::new(0),
            last_hydration_retry_ms: AtomicU64::new(0),
            cs_cache: RwLock::new(ChampSelectCache::empty()),
            last_cs_phase: RwLock::new(String::new()),
            notified_turns: RwLock::new(HashSet::new()),
            last_ready_check_active: RwLock::new(false),
            last_error: std::sync::RwLock::new(None),
            activity: ActivityLog::new(),
        })
    }

    pub fn record_activity(&self, text: impl Into<String>, outcome: ActivityOutcome) {
        self.activity.push(text, outcome);
    }

    pub fn recent_activity(&self) -> Vec<ActivityEntry> {
        self.activity.snapshot()
    }

    pub fn subscribe_activity(&self) -> watch::Receiver<u64> {
        self.activity.subscribe()
    }

    pub fn last_error(&self) -> Option<String> {
        self.last_error.read().ok().and_then(|g| g.clone())
    }

    fn set_last_error(&self, err: Option<String>) {
        if let Ok(mut g) = self.last_error.write() {
            *g = err;
        }
    }

    pub fn snapshot(&self) -> KindredState {
        self.state_tx.borrow().clone()
    }

    pub fn ddragon(&self) -> &Arc<DDragonCache> {
        &self.ddragon
    }

    pub fn set_flash_slot(&self, slot: FlashSlot) -> KindredState {
        self.update_state(|s| {
            if s.flash_slot != slot {
                s.flash_slot = slot;
                true
            } else {
                false
            }
        });
        self.snapshot()
    }

    pub fn set_locale(&self, locale: String) -> KindredState {
        self.update_state(|s| {
            if s.locale != locale {
                s.locale = locale;
                true
            } else {
                false
            }
        });
        self.snapshot()
    }

    pub fn subscribe_state(&self) -> watch::Receiver<KindredState> {
        self.state_tx.subscribe()
    }

    #[allow(dead_code)]
    pub fn subscribe_events(&self) -> broadcast::Receiver<DomainEvent> {
        self.events_tx.subscribe()
    }

    /// Loop supervisor pasivo: busca `lockfile` cada 2s (y 5s tras varios intentos sin cliente),
    /// mantiene estado + WebSocket selectivo cuando está abierto y se cierra limpiamente con `shutdown`.
    pub async fn run_lcu_supervisor(self: Arc<Self>, shutdown: Arc<Notify>) {
        let mut miss_count: u32 = 0;

        loop {
            let discovered = discover_lockfile(self.custom_install_path.as_deref());
            let Ok((_, creds)) = discovered else {
                self.set_last_error(Some("Cliente LoL no detectado".to_string()));
                let delay = if miss_count < 5 { 2 } else { 5 };
                miss_count = miss_count.saturating_add(1);
                tokio::select! {
                    _ = shutdown.notified() => break,
                    _ = self.rescan_notify.notified() => {
                        miss_count = 0;
                        continue;
                    }
                    _ = tokio::time::sleep(Duration::from_secs(delay)) => continue,
                }
            };

            let client = match LcuClient::from_credentials(&creds) {
                Ok(c) => c,
                Err(_) => {
                    self.set_last_error(Some("Error creando cliente LCU".to_string()));
                    tokio::select! {
                        _ = shutdown.notified() => break,
                        _ = self.rescan_notify.notified() => {
                            miss_count = 0;
                            continue;
                        }
                        _ = tokio::time::sleep(Duration::from_secs(2)) => continue,
                    }
                }
            };

            let mut ws = match LcuWsClient::connect_and_subscribe(&creds, MVP_LCU_EVENTS).await {
                Ok(ws) => ws,
                Err(_) => {
                    self.set_last_error(Some("Error conectando WebSocket LCU".to_string()));
                    tokio::select! {
                        _ = shutdown.notified() => break,
                        _ = self.rescan_notify.notified() => {
                            miss_count = 0;
                            continue;
                        }
                        _ = tokio::time::sleep(Duration::from_secs(2)) => continue,
                    }
                }
            };

            miss_count = 0;
            self.set_last_error(None);
            self.record_activity("Conectado al cliente de LoL", ActivityOutcome::Info);

            {
                let mut guard = self.active_lcu.write().await;
                *guard = Some(client.clone());
            }

            let _ = self.events_tx.send(DomainEvent::LcuConnected);
            self.last_hydration_retry_ms.store(0, Ordering::Relaxed);
            self.hydrate_initial_state(&client).await;

            let session_cancel = Arc::new(Notify::new());
            if self.is_boot_hydration_incomplete().await {
                let engine_hydrate = Arc::clone(&self);
                let cancel_hydrate = Arc::clone(&session_cancel);
                let shutdown_hydrate = Arc::clone(&shutdown);
                tokio::spawn(async move {
                    for _ in 0..15 {
                        tokio::select! {
                            _ = cancel_hydrate.notified() => break,
                            _ = shutdown_hydrate.notified() => break,
                            _ = tokio::time::sleep(Duration::from_secs(3)) => {}
                        }
                        if !engine_hydrate.is_boot_hydration_incomplete().await {
                            break;
                        }
                        engine_hydrate.ensure_hydrated_if_incomplete().await;
                        if !engine_hydrate.is_boot_hydration_incomplete().await {
                            break;
                        }
                    }
                });
            }

            // Sincronización en background de versión Data Dragon para el parche activo.
            let engine_dd = Arc::clone(&self);
            tokio::spawn(async move {
                let cv = engine_dd.snapshot().client_version;
                if let Ok(ver) = engine_dd
                    .ddragon
                    .resolve_version_for_client(cv.as_deref())
                    .await
                {
                    engine_dd.update_state(|s| {
                        if s.ddragon_version.as_deref() != Some(ver.as_str()) {
                            s.ddragon_version = Some(ver);
                            true
                        } else {
                            false
                        }
                    });
                }
            });

            let mut shutting_down = false;
            loop {
                tokio::select! {
                    _ = shutdown.notified() => {
                        shutting_down = true;
                        break;
                    }
                    ev_res = ws.next_event() => {
                        match ev_res {
                            Ok(Some(ev)) => {
                                self.handle_lcu_event(&client, &ev.uri, &ev.event_type, &ev.data)
                                    .await;
                            }
                            _ => break,
                        }
                    }
                }
            }

            session_cancel.notify_waiters();
            ws.close().await;
            {
                let mut guard = self.active_lcu.write().await;
                *guard = None;
            }
            {
                let mut cache = self.cs_cache.write().await;
                *cache = ChampSelectCache::empty();
            }
            self.last_cs_phase.write().await.clear();
            *self.local_summoner_id.write().await = None;
            *self.local_puuid.write().await = None;
            self.lobby_names_by_id.write().await.clear();
            self.lobby_names_by_puuid.write().await.clear();
            self.notified_turns.write().await.clear();
            *self.last_ready_check_active.write().await = false;

            self.update_state(|s| {
                let prev_phase = s.phase.clone();
                s.lcu_connected = false;
                s.phase = GameflowPhase::Disconnected;
                s.available_queues.clear();
                s.received_invitations.clear();
                s.lobby = None;
                s.ready_check = None;
                s.champ_select = None;
                s.active_match = None;
                s.runes = Default::default();
                if prev_phase != GameflowPhase::Disconnected {
                    let _ = self.events_tx.send(DomainEvent::PhaseChanged {
                        from: prev_phase,
                        to: GameflowPhase::Disconnected,
                    });
                }
                true
            });
            let _ = self.events_tx.send(DomainEvent::LcuDisconnected);
            self.record_activity("Cliente de LoL desconectado", ActivityOutcome::Info);

            if shutting_down {
                break;
            }

            tokio::select! {
                _ = shutdown.notified() => break,
                _ = self.rescan_notify.notified() => {
                    miss_count = 0;
                }
                _ = tokio::time::sleep(Duration::from_secs(2)) => {}
            }
        }
    }

    /// Fuerza una verificación inmediata de `product_settings.yaml` y `lockfile`,
    /// despertando al supervisor si estaba dormido en backoff.
    pub async fn rescan_lcu(&self) -> LcuRescanResult {
        if self.snapshot().lcu_connected {
            return LcuRescanResult {
                lcu_connected: true,
                lockfile_found: true,
                message: "League of Legends ya está conectado.".to_string(),
            };
        }

        let lockfile_found = discover_lockfile(self.custom_install_path.as_deref()).is_ok();
        self.rescan_notify.notify_one();

        if !lockfile_found {
            return LcuRescanResult {
                lcu_connected: false,
                lockfile_found: false,
                message: "Cliente de League of Legends no detectado — abrí LoL en tu PC."
                    .to_string(),
            };
        }

        let mut rx = self.subscribe_state();
        let connected = tokio::time::timeout(Duration::from_millis(700), async {
            loop {
                if rx.borrow().lcu_connected {
                    return true;
                }
                if rx.changed().await.is_err() {
                    return false;
                }
            }
        })
        .await
        .unwrap_or(false);

        if connected {
            LcuRescanResult {
                lcu_connected: true,
                lockfile_found: true,
                message: "¡League of Legends conectado!".to_string(),
            }
        } else {
            LcuRescanResult {
                lcu_connected: false,
                lockfile_found: true,
                message: "Cliente detectado — conectando…".to_string(),
            }
        }
    }

    /// Ejecuta un comando manual del usuario en la LCU y refresca inmediatamente el slice afectado.
    pub async fn execute_command(&self, cmd: ClientCommand) -> Result<KindredState, CommandError> {
        let log_label = self.describe_command_for_log(&cmd);
        let res = self.execute_command_inner(cmd).await;
        match &res {
            Ok(_) => {
                self.set_last_error(None);
                self.record_activity(log_label, ActivityOutcome::Ok);
            }
            Err(CommandError::Lcu(_)) => {
                self.set_last_error(Some("Error ejecutando comando en la LCU".to_string()));
                self.record_activity(log_label, ActivityOutcome::Fail);
            }
            Err(_) => {
                self.record_activity(log_label, ActivityOutcome::Fail);
            }
        }
        res
    }

    fn describe_command_for_log(&self, cmd: &ClientCommand) -> String {
        let champ_label = |id: i64| -> String {
            if id == -3 {
                return "Valentía (aleatorio)".to_string();
            }
            self.ddragon
                .champion_name(id)
                .unwrap_or_else(|| format!("#{id}"))
        };

        match cmd {
            ClientCommand::CreateLobby { .. } => "Wolf: crear lobby".to_string(),
            ClientCommand::LeaveLobby => "Wolf: salir del lobby".to_string(),
            ClientCommand::PlayAgain => "Wolf: jugar de nuevo".to_string(),
            ClientCommand::AcceptInvitation { .. } => "Wolf: aceptar invitación".to_string(),
            ClientCommand::DeclineInvitation { .. } => "Wolf: rechazar invitación".to_string(),
            ClientCommand::InviteFriend { .. } => "Wolf: invitar amigo".to_string(),
            ClientCommand::StartQueue => "Wolf: buscar partida".to_string(),
            ClientCommand::CancelQueue => "Wolf: cancelar búsqueda".to_string(),
            ClientCommand::SetDraftRoles { .. } => "Wolf: cambiar roles".to_string(),
            ClientCommand::SetSwiftplaySlots { .. } => "Wolf: editar slots Swiftplay".to_string(),
            ClientCommand::AcceptReadyCheck => "Wolf: aceptar partida".to_string(),
            ClientCommand::DeclineReadyCheck => "Wolf: rechazar partida".to_string(),
            ClientCommand::HoverChampion { champion_id, .. } => {
                format!("Wolf: marcar {}", champ_label(*champion_id))
            }
            ClientCommand::LockAction {
                action_id,
                champion_id,
            } => {
                let is_ban = self
                    .snapshot()
                    .champ_select
                    .and_then(|cs| cs.actions.into_iter().find(|a| a.id == *action_id))
                    .map(|a| a.action_type.eq_ignore_ascii_case("ban"))
                    .unwrap_or(false);
                let verb = if is_ban { "ban" } else { "pick" };
                format!("Wolf: {verb} {}", champ_label(*champion_id))
            }
            ClientCommand::SetSummonerSpells { .. } => "Wolf: cambiar hechizos".to_string(),
            ClientCommand::SetSkin { .. } => "Wolf: cambiar skin".to_string(),
            ClientCommand::SetRunePage { .. } => "Wolf: cambiar runas".to_string(),
            ClientCommand::SaveRunePage { .. } => "Wolf: guardar runas".to_string(),
            ClientCommand::ApplyRecommendedPage { .. } => "Wolf: aplicar runas".to_string(),
            ClientCommand::DeleteRunePage { .. } => "Wolf: borrar página de runas".to_string(),
            ClientCommand::AramReroll => "Wolf: reroll ARAM".to_string(),
            ClientCommand::AramBenchSwap { champion_id } => {
                format!("Wolf: banca {}", champ_label(*champion_id))
            }
            ClientCommand::ChampSelectSwap { action, .. } => match action {
                SwapAction::Request => "Wolf: pedir intercambio".to_string(),
                SwapAction::Accept => "Wolf: aceptar intercambio".to_string(),
                SwapAction::Decline => "Wolf: rechazar intercambio".to_string(),
                SwapAction::Cancel => "Wolf: cancelar intercambio".to_string(),
            },
        }
    }

    async fn execute_command_inner(
        &self,
        cmd: ClientCommand,
    ) -> Result<KindredState, CommandError> {
        let client = self
            .active_lcu
            .read()
            .await
            .clone()
            .ok_or(CommandError::LcuDisconnected)?;

        match cmd {
            ClientCommand::CreateLobby { queue_id } => {
                if queue_id <= 0 {
                    return Err(CommandError::InvalidInput("queueId inválido".to_string()));
                }
                let body = json!({ "queueId": queue_id });
                client.post_value("/lol-lobby/v2/lobby", Some(&body)).await?;
                self.refresh_lobby(&client).await;
                self.refresh_phase(&client).await;
            }
            ClientCommand::LeaveLobby => {
                client.delete_value("/lol-lobby/v2/lobby").await?;
                self.refresh_lobby(&client).await;
                self.refresh_phase(&client).await;
            }
            ClientCommand::PlayAgain => {
                client.post_value("/lol-lobby/v2/play-again", None).await?;
                self.refresh_phase(&client).await;
                self.refresh_lobby(&client).await;
            }
            ClientCommand::AcceptInvitation { invitation_id } => {
                if let Some(party_id) = invitation_id.strip_prefix("party:") {
                    validate_invitation_id(party_id)?;
                    let encoded = percent_encode_path_segment(party_id.trim());
                    client
                        .post_value(&format!("/lol-lobby/v2/party/{encoded}/join"), None)
                        .await?;
                } else {
                    validate_invitation_id(&invitation_id)?;
                    let encoded = percent_encode_path_segment(invitation_id.trim());
                    client
                        .post_value(
                            &format!("/lol-lobby/v2/received-invitations/{encoded}/accept"),
                            None,
                        )
                        .await?;
                }
                self.refresh_received_invitations(&client, None).await;
                self.refresh_lobby(&client).await;
                self.refresh_phase(&client).await;
            }
            ClientCommand::DeclineInvitation { invitation_id } => {
                if let Some(party_id) = invitation_id.strip_prefix("party:") {
                    validate_invitation_id(party_id)?;
                    let puuid = self
                        .local_puuid
                        .read()
                        .await
                        .clone()
                        .filter(|p| !p.trim().is_empty())
                        .ok_or_else(|| {
                            CommandError::InvalidInput(
                                "No se pudo identificar tu sesión local para rechazar la invitación.".to_string(),
                            )
                        })?;
                    let encoded_party = percent_encode_path_segment(party_id.trim());
                    let encoded_puuid = percent_encode_path_segment(puuid.trim());
                    client
                        .put_value(
                            &format!(
                                "/lol-lobby/v1/parties/{encoded_party}/members/{encoded_puuid}/role"
                            ),
                            Some(&json!("DECLINED")),
                        )
                        .await?;
                } else {
                    validate_invitation_id(&invitation_id)?;
                    let encoded = percent_encode_path_segment(invitation_id.trim());
                    client
                        .post_value(
                            &format!("/lol-lobby/v2/received-invitations/{encoded}/decline"),
                            None,
                        )
                        .await?;
                }
                self.refresh_received_invitations(&client, None).await;
            }
            ClientCommand::InviteFriend { to_summoner_id } => {
                if to_summoner_id <= 0 {
                    return Err(CommandError::InvalidInput(
                        "toSummonerId inválido".to_string(),
                    ));
                }
                let body = json!([{ "toSummonerId": to_summoner_id }]);
                client
                    .post_value("/lol-lobby/v2/lobby/invitations", Some(&body))
                    .await?;
                self.refresh_lobby(&client).await;
            }
            ClientCommand::StartQueue => {
                client
                    .post_value("/lol-lobby/v2/lobby/matchmaking/search", None)
                    .await?;
                self.refresh_lobby(&client).await;
                self.refresh_search(&client).await;
                self.refresh_phase(&client).await;
            }
            ClientCommand::CancelQueue => {
                client
                    .delete_value("/lol-lobby/v2/lobby/matchmaking/search")
                    .await?;
                self.refresh_lobby(&client).await;
                self.refresh_search(&client).await;
                self.refresh_phase(&client).await;
            }
            ClientCommand::SetDraftRoles {
                first_preference,
                second_preference,
            } => {
                let body = json!({
                    "firstPreference": first_preference.to_uppercase(),
                    "secondPreference": second_preference.to_uppercase(),
                });
                client
                    .put_value(
                        "/lol-lobby/v2/lobby/members/localMember/position-preferences",
                        Some(&body),
                    )
                    .await?;
                self.refresh_lobby(&client).await;
            }
            ClientCommand::SetSwiftplaySlots { slots } => {
                if slots.is_empty() || slots.len() > 2 {
                    return Err(CommandError::InvalidInput(
                        "Swiftplay requiere 1 o 2 slots".to_string(),
                    ));
                }
                let body = serde_json::to_value(&slots)
                    .map_err(|e| CommandError::InvalidInput(e.to_string()))?;
                client
                    .put_value(
                        "/lol-lobby/v1/lobby/members/localMember/player-slots",
                        Some(&body),
                    )
                    .await?;
                self.refresh_lobby(&client).await;
            }
            ClientCommand::AcceptReadyCheck => {
                client
                    .post_value("/lol-matchmaking/v1/ready-check/accept", None)
                    .await?;
                self.refresh_ready_check(&client).await;
            }
            ClientCommand::DeclineReadyCheck => {
                client
                    .post_value("/lol-matchmaking/v1/ready-check/decline", None)
                    .await?;
                self.refresh_ready_check(&client).await;
            }
            ClientCommand::HoverChampion {
                action_id,
                champion_id,
            } => {
                let body = json!({ "championId": champion_id, "completed": false });
                client
                    .patch_value(
                        &format!("/lol-champ-select/v1/session/actions/{action_id}"),
                        Some(&body),
                    )
                    .await?;
                self.refresh_champ_select(&client).await;
            }
            ClientCommand::LockAction {
                action_id,
                champion_id,
            } => {
                let body = json!({ "championId": champion_id, "completed": true });
                client
                    .patch_value(
                        &format!("/lol-champ-select/v1/session/actions/{action_id}"),
                        Some(&body),
                    )
                    .await?;
                self.refresh_champ_select(&client).await;
            }
            ClientCommand::SetSummonerSpells {
                spell1_id,
                spell2_id,
            } => {
                let body = json!({ "spell1Id": spell1_id, "spell2Id": spell2_id });
                client
                    .patch_value("/lol-champ-select/v1/session/my-selection", Some(&body))
                    .await?;
                self.refresh_champ_select(&client).await;
            }
            ClientCommand::SetSkin { skin_id } => {
                if skin_id <= 0 {
                    return Err(CommandError::InvalidInput("skinId inválido".to_string()));
                }
                let body = json!({ "selectedSkinId": skin_id });
                client
                    .patch_value("/lol-champ-select/v1/session/my-selection", Some(&body))
                    .await?;
                self.refresh_champ_select(&client).await;
            }
            ClientCommand::SetRunePage { page_id } => {
                let body = Value::Number(page_id.into());
                client
                    .put_value("/lol-perks/v1/currentpage", Some(&body))
                    .await?;
                self.refresh_runes(&client).await;
            }
            ClientCommand::SaveRunePage {
                page_id,
                name,
                primary_style_id,
                sub_style_id,
                selected_perk_ids,
            } => {
                validate_rune_page(primary_style_id, sub_style_id, &selected_perk_ids)?;
                let clean_name = sanitize_rune_page_name(&name);
                self.upsert_rune_page(
                    &client,
                    page_id,
                    &clean_name,
                    primary_style_id,
                    sub_style_id,
                    &selected_perk_ids,
                )
                .await?;
                self.refresh_runes(&client).await;
            }
            ClientCommand::ApplyRecommendedPage {
                name,
                primary_style_id,
                sub_style_id,
                selected_perk_ids,
                summoner_spell_ids,
            } => {
                validate_rune_page(primary_style_id, sub_style_id, &selected_perk_ids)?;
                let clean_name = sanitize_rune_page_name(&name);
                let target_page_id = {
                    let snap = self.snapshot();
                    snap.runes
                        .current_page_id
                        .filter(|id| {
                            snap.runes
                                .pages
                                .iter()
                                .any(|p| p.id == *id && p.is_editable)
                        })
                        .or_else(|| {
                            snap.runes
                                .pages
                                .iter()
                                .find(|p| p.is_editable)
                                .map(|p| p.id)
                        })
                };
                self.upsert_rune_page(
                    &client,
                    target_page_id,
                    &clean_name,
                    primary_style_id,
                    sub_style_id,
                    &selected_perk_ids,
                )
                .await?;
                self.refresh_runes(&client).await;

                if let Some(spells) = summoner_spell_ids {
                    let snap = self.snapshot();
                    if spells.len() == 2
                        && spells[0] > 0
                        && spells[1] > 0
                        && snap.phase == GameflowPhase::ChampSelect
                    {
                        let current_spells = snap
                            .champ_select
                            .as_ref()
                            .and_then(|cs| cs.my_team.iter().find(|p| p.is_local_player))
                            .map(|p| (p.spell1_id, p.spell2_id));
                        let ordered = order_recommended_spells(
                            [spells[0], spells[1]],
                            snap.flash_slot,
                            current_spells,
                        );
                        let body = json!({
                            "spell1Id": ordered[0],
                            "spell2Id": ordered[1],
                        });
                        let _ = client
                            .patch_value("/lol-champ-select/v1/session/my-selection", Some(&body))
                            .await;
                        self.refresh_champ_select(&client).await;
                    }
                }
            }
            ClientCommand::DeleteRunePage { page_id } => {
                if page_id <= 0 {
                    return Err(CommandError::InvalidInput("pageId inválido".to_string()));
                }
                client
                    .delete_value(&format!("/lol-perks/v1/pages/{page_id}"))
                    .await?;
                self.refresh_runes(&client).await;
            }
            ClientCommand::AramReroll => {
                client
                    .post_value("/lol-champ-select/v1/session/my-selection/reroll", None)
                    .await?;
                self.refresh_champ_select_metadata(&client).await;
                self.refresh_champ_select(&client).await;
            }
            ClientCommand::AramBenchSwap { champion_id } => {
                client
                    .post_value(
                        &format!("/lol-champ-select/v1/session/bench/swap/{champion_id}"),
                        None,
                    )
                    .await?;
                self.refresh_champ_select(&client).await;
            }
            ClientCommand::ChampSelectSwap {
                kind,
                swap_id,
                action,
            } => {
                if swap_id <= 0 {
                    return Err(CommandError::InvalidInput("swapId inválido".to_string()));
                }
                let kind_seg = match kind {
                    SwapKind::PickOrder => "pick-order-swaps",
                    SwapKind::Position => "position-swaps",
                    SwapKind::Champion => "champion-swaps",
                };
                let action_seg = match action {
                    SwapAction::Request => "request",
                    SwapAction::Accept => "accept",
                    SwapAction::Decline => "decline",
                    SwapAction::Cancel => "cancel",
                };
                client
                    .post_value(
                        &format!("/lol-champ-select/v1/session/{kind_seg}/{swap_id}/{action_seg}"),
                        None,
                    )
                    .await?;
                self.refresh_champ_select(&client).await;
            }
        }

        Ok(self.snapshot())
    }

    async fn hydrate_initial_state(&self, client: &LcuClient) {
        let client_version = client
            .get_value("/system/v1/builds")
            .await
            .ok()
            .and_then(|v| v.get("version").and_then(Value::as_str).map(String::from));

        if let Ok(summoner) = client.get_value("/lol-summoner/v1/current-summoner").await {
            if let Some(id) = summoner.get("summonerId").and_then(Value::as_i64) {
                if id > 0 {
                    *self.local_summoner_id.write().await = Some(id);
                }
            }
            if let Some(puuid) = summoner.get("puuid").and_then(Value::as_str) {
                let trimmed = puuid.trim();
                if !trimmed.is_empty() {
                    *self.local_puuid.write().await = Some(trimmed.to_string());
                }
            }
        }

        let phase = client
            .get_value("/lol-gameflow/v1/gameflow-phase")
            .await
            .ok()
            .and_then(|v| v.as_str().map(GameflowPhase::from_lcu_str))
            .unwrap_or(GameflowPhase::None);

        let pages_raw = client.get_value("/lol-perks/v1/pages").await.ok();
        let current_raw = client.get_value("/lol-perks/v1/currentpage").await.ok();
        let runes = parse_runes_state(pages_raw.as_ref(), current_raw.as_ref());

        let available_queues = client
            .get_value("/lol-game-queues/v1/queues")
            .await
            .ok()
            .map(|raw| parse_lol_queues(&raw))
            .unwrap_or_default();

        self.update_state(|s| {
            s.lcu_connected = true;
            s.client_version = client_version;
            s.phase = phase.clone();
            s.available_queues = available_queues;
            s.runes = runes;
            true
        });

        self.refresh_received_invitations(client, None).await;
        self.refresh_lobby(client).await;
        self.refresh_search(client).await;
        if phase == GameflowPhase::ReadyCheck {
            self.refresh_ready_check(client).await;
        }
        if phase == GameflowPhase::ChampSelect {
            self.refresh_champ_select_metadata(client).await;
            self.refresh_champ_select(client).await;
        }
        if matches!(
            phase,
            GameflowPhase::InProgress
                | GameflowPhase::Reconnect
                | GameflowPhase::WaitingForStats
                | GameflowPhase::EndOfGame
        ) {
            let is_ended = matches!(phase, GameflowPhase::WaitingForStats | GameflowPhase::EndOfGame);
            self.refresh_active_match(client, is_ended).await;
        }
    }

    async fn refresh_active_match(&self, client: &LcuClient, is_ended: bool) {
        let Ok(raw) = client.get_value("/lol-gameflow/v1/session").await else {
            return;
        };
        let local_id = *self.local_summoner_id.read().await;
        let local_puuid = self.local_puuid.read().await.clone();
        let now_ms = unix_now_ms();
        self.update_state(|s| {
            let next = parse_active_match_summary(
                &raw,
                local_id,
                local_puuid.as_deref(),
                s.active_match.as_ref(),
                now_ms,
                is_ended,
            );
            if next != s.active_match {
                s.active_match = next;
                true
            } else {
                false
            }
        });
    }

    async fn handle_lcu_event(
        &self,
        client: &LcuClient,
        uri: &str,
        event_type: &str,
        data: &Value,
    ) {
        let now_ms = unix_now_ms();

        if uri == "/lol-gameflow/v1/gameflow-phase" {
            if let Some(phase_str) = data.as_str() {
                let next_phase = GameflowPhase::from_lcu_str(phase_str);
                let prev_phase = self.snapshot().phase;
                if prev_phase != next_phase {
                    let is_match_phase = matches!(
                        next_phase,
                        GameflowPhase::InProgress
                            | GameflowPhase::Reconnect
                            | GameflowPhase::WaitingForStats
                            | GameflowPhase::EndOfGame
                    );
                    let is_ended = matches!(
                        next_phase,
                        GameflowPhase::WaitingForStats | GameflowPhase::EndOfGame
                    );
                    self.update_state(|s| {
                        s.phase = next_phase.clone();
                        if next_phase != GameflowPhase::ReadyCheck {
                            s.ready_check = None;
                        }
                        if is_match_phase {
                            if let Some(ref mut m) = s.active_match {
                                if is_ended && m.ended_at_ms.is_none() {
                                    m.ended_at_ms = Some(now_ms);
                                }
                            } else if let Some(cs) = s.champ_select.as_ref() {
                                if let Some(me) = cs.my_team.iter().find(|p| p.is_local_player) {
                                    let q_id = s.lobby.as_ref().map(|l| l.queue_id).unwrap_or(-1);
                                    let mode = s
                                        .lobby
                                        .as_ref()
                                        .map(|l| l.game_mode.clone())
                                        .unwrap_or_default();
                                    s.active_match = Some(ActiveMatchSummary {
                                        queue_id: q_id,
                                        game_mode: mode,
                                        map_id: if cs.is_aram { 12 } else { 11 },
                                        champion_id: me.champion_id,
                                        assigned_position: me.assigned_position.clone(),
                                        spell1_id: me.spell1_id,
                                        spell2_id: me.spell2_id,
                                        started_at_ms: now_ms,
                                        ended_at_ms: is_ended.then_some(now_ms),
                                    });
                                }
                            }
                        } else {
                            s.active_match = None;
                        }
                        if next_phase != GameflowPhase::ChampSelect {
                            s.champ_select = None;
                        }
                        true
                    });

                    let _ = self.events_tx.send(DomainEvent::PhaseChanged {
                        from: prev_phase,
                        to: next_phase.clone(),
                    });

                    if is_match_phase {
                        self.refresh_active_match(client, is_ended).await;
                    }

                    if next_phase == GameflowPhase::ReadyCheck {
                        self.refresh_ready_check(client).await;
                    } else {
                        *self.last_ready_check_active.write().await = false;
                    }

                    if next_phase == GameflowPhase::ChampSelect {
                        self.notified_turns.write().await.clear();
                        self.last_cs_phase.write().await.clear();
                        self.refresh_champ_select_metadata(client).await;
                        self.refresh_champ_select(client).await;
                    } else {
                        self.last_cs_phase.write().await.clear();
                        *self.cs_cache.write().await = ChampSelectCache::empty();
                    }

                    if matches!(
                        next_phase,
                        GameflowPhase::None
                            | GameflowPhase::Lobby
                            | GameflowPhase::WaitingForStats
                            | GameflowPhase::EndOfGame
                    ) {
                        self.refresh_received_invitations(client, None).await;
                    }
                }
            }
            return;
        }

        if uri.starts_with("/lol-game-queues/v1/queues") {
            self.refresh_queues(client).await;
            return;
        }

        if uri == "/lol-gameflow/v1/availability" {
            self.refresh_queues(client).await;
            if self.is_boot_hydration_incomplete().await {
                self.ensure_hydrated_if_incomplete().await;
            }
            return;
        }

        if uri == "/lol-summoner/v1/current-summoner" {
            if data.is_object() {
                self.apply_current_summoner(data).await;
            } else {
                self.refresh_current_summoner(client).await;
            }
            if self.is_boot_hydration_incomplete().await {
                self.ensure_hydrated_if_incomplete().await;
            }
            return;
        }

        if uri == "/lol-lobby/v2/lobby" {
            if event_type == "Delete" {
                self.update_state(|s| {
                    s.lobby = None;
                    if s.phase == GameflowPhase::Lobby {
                        s.phase = GameflowPhase::None;
                    }
                    true
                });
                self.refresh_received_invitations(client, None).await;
                if self.snapshot().available_queues.is_empty() {
                    self.refresh_queues(client).await;
                }
            } else {
                self.apply_lobby_raw(client, data).await;
            }
            return;
        }

        if uri.starts_with("/lol-lobby/v2/received-invitations") {
            let empty_arr = Value::Array(Vec::new());
            let fallback = if event_type == "Delete" {
                Some(&empty_arr)
            } else if data.is_array() {
                Some(data)
            } else {
                None
            };
            self.refresh_received_invitations(client, fallback).await;
            return;
        }

        if uri.starts_with("/lol-lobby/v1/parties") || uri.starts_with("/lol-lobby/v2/party") {
            self.refresh_received_invitations(client, None).await;
            return;
        }

        if uri == "/lol-matchmaking/v1/search" {
            if event_type == "Delete" {
                self.update_state(|s| {
                    if let Some(lobby) = s.lobby.as_mut() {
                        lobby.is_searching = false;
                        lobby.search_elapsed_secs = None;
                        lobby.estimated_queue_secs = None;
                        lobby.penalties.clear();
                        return true;
                    }
                    false
                });
            } else {
                let local_id = *self.local_summoner_id.read().await;
                self.apply_search_state(data, local_id, now_ms);
            }
            return;
        }

        if uri == "/lol-matchmaking/v1/ready-check" {
            if event_type == "Delete" {
                *self.last_ready_check_active.write().await = false;
                self.update_state(|s| {
                    if s.ready_check.is_some() {
                        s.ready_check = None;
                        return true;
                    }
                    false
                });
            } else {
                self.apply_ready_check(data, now_ms).await;
            }
            return;
        }

        if uri == "/lol-champ-select/v1/session" {
            if event_type == "Delete" {
                self.notified_turns.write().await.clear();
                self.last_cs_phase.write().await.clear();
                self.update_state(|s| {
                    s.champ_select = None;
                    true
                });
            } else {
                self.apply_champ_select(client, data, now_ms).await;
            }
            return;
        }

        if uri == "/lol-perks/v1/pages" || uri == "/lol-perks/v1/currentpage" {
            self.refresh_runes(client).await;
        }
    }

    async fn apply_current_summoner(&self, summoner: &Value) {
        if let Some(id) = summoner.get("summonerId").and_then(Value::as_i64) {
            if id > 0 {
                *self.local_summoner_id.write().await = Some(id);
            }
        }
        if let Some(puuid) = summoner.get("puuid").and_then(Value::as_str) {
            let trimmed = puuid.trim();
            if !trimmed.is_empty() {
                *self.local_puuid.write().await = Some(trimmed.to_string());
            }
        }
    }

    async fn refresh_current_summoner(&self, client: &LcuClient) {
        if let Ok(summoner) = client.get_value("/lol-summoner/v1/current-summoner").await {
            self.apply_current_summoner(&summoner).await;
        }
    }

    async fn refresh_queues(&self, client: &LcuClient) {
        if let Ok(raw) = client.get_value("/lol-game-queues/v1/queues").await {
            let parsed = parse_lol_queues(&raw);
            if !parsed.is_empty() {
                self.update_state(|s| {
                    if s.available_queues != parsed {
                        s.available_queues = parsed;
                        return true;
                    }
                    false
                });
            }
        }
    }

    async fn is_boot_hydration_incomplete(&self) -> bool {
        let missing_id = self.local_summoner_id.read().await.is_none();
        let snap = self.snapshot();
        missing_id || snap.available_queues.is_empty() || snap.runes.pages.is_empty()
    }

    /// Reintenta cargar las piezas que pudieron llegar vacías durante el arranque en frío de LoL.
    /// Es un no-op inmediato cuando la hidratación ya está completa.
    pub async fn ensure_hydrated_if_incomplete(&self) {
        let Some(client) = self.active_lcu.read().await.clone() else {
            return;
        };
        if !self.is_boot_hydration_incomplete().await {
            return;
        }
        let now = unix_now_ms();
        let last = self.last_hydration_retry_ms.load(Ordering::Relaxed);
        if now.saturating_sub(last) < 2_000 {
            return;
        }
        self.last_hydration_retry_ms.store(now, Ordering::Relaxed);

        if self.local_summoner_id.read().await.is_none() {
            self.refresh_current_summoner(&client).await;
        }

        let snap = self.snapshot();
        let need_queues = snap.available_queues.is_empty();
        let need_runes = snap.runes.pages.is_empty();

        if need_queues {
            self.refresh_queues(&client).await;
            if !self.snapshot().available_queues.is_empty() {
                self.refresh_received_invitations(&client, None).await;
            }
        }
        if need_runes {
            self.refresh_runes(&client).await;
        }
    }

    async fn refresh_phase(&self, client: &LcuClient) {
        if let Ok(phase_val) = client.get_value("/lol-gameflow/v1/gameflow-phase").await {
            if let Some(phase_str) = phase_val.as_str() {
                let next_phase = GameflowPhase::from_lcu_str(phase_str);
                self.update_state(|s| {
                    if s.phase != next_phase {
                        s.phase = next_phase.clone();
                        if next_phase != GameflowPhase::ReadyCheck {
                            s.ready_check = None;
                        }
                        if next_phase != GameflowPhase::ChampSelect {
                            s.champ_select = None;
                        }
                        return true;
                    }
                    false
                });
            }
        }
    }

    async fn hydrate_lobby_names(&self, client: &LcuClient, lobby_raw: &Value) {
        let inline = extract_inline_lobby_member_names(lobby_raw);
        {
            let mut by_id = self.lobby_names_by_id.write().await;
            let mut by_puuid = self.lobby_names_by_puuid.write().await;
            by_id.extend(inline.by_id);
            by_puuid.extend(inline.by_puuid);
        }

        let mut missing: Vec<(i64, String)> = {
            let by_id = self.lobby_names_by_id.read().await;
            let by_puuid = self.lobby_names_by_puuid.read().await;
            inline
                .unresolved
                .into_iter()
                .filter(|(sid, puuid)| {
                    !((*sid > 0 && by_id.contains_key(sid))
                        || (!puuid.is_empty() && by_puuid.contains_key(puuid)))
                })
                .collect()
        };

        if missing.is_empty() {
            return;
        }

        if let Ok(friends_raw) = client.get_value("/lol-chat/v1/friends").await {
            let (f_ids, f_puuids) = parse_friend_short_name_maps(&friends_raw);
            let mut by_id = self.lobby_names_by_id.write().await;
            let mut by_puuid = self.lobby_names_by_puuid.write().await;
            by_id.extend(f_ids);
            by_puuid.extend(f_puuids);
            missing.retain(|(sid, puuid)| {
                !((*sid > 0 && by_id.contains_key(sid))
                    || (!puuid.is_empty() && by_puuid.contains_key(puuid)))
            });
        }

        for (sid, puuid) in missing {
            let summoner_raw = if sid > 0 {
                client
                    .get_value(&format!("/lol-summoner/v1/summoners/{sid}"))
                    .await
                    .ok()
            } else if !puuid.is_empty() {
                let encoded = percent_encode_path_segment(&puuid);
                client
                    .get_value(&format!("/lol-summoner/v2/summoners/puuid/{encoded}"))
                    .await
                    .ok()
            } else {
                None
            };

            if let Some(raw) = summoner_raw {
                let resolved = ["gameName", "displayName", "summonerName"]
                    .iter()
                    .find_map(|k| raw.get(*k).and_then(Value::as_str))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from);
                if let Some(name) = resolved {
                    if sid > 0 {
                        self.lobby_names_by_id.write().await.insert(sid, name.clone());
                    }
                    if !puuid.is_empty() {
                        self.lobby_names_by_puuid.write().await.insert(puuid, name);
                    }
                }
            }
        }
    }

    async fn apply_lobby_raw(&self, client: &LcuClient, raw: &Value) {
        if let Some(id) = raw.pointer("/localMember/summonerId").and_then(Value::as_i64) {
            if id > 0 {
                *self.local_summoner_id.write().await = Some(id);
            }
        }
        if let Some(puuid) = raw.pointer("/localMember/puuid").and_then(Value::as_str) {
            let trimmed = puuid.trim();
            if !trimmed.is_empty() {
                *self.local_puuid.write().await = Some(trimmed.to_string());
            }
        }
        self.hydrate_lobby_names(client, raw).await;
        let by_id = self.lobby_names_by_id.read().await.clone();
        let by_puuid = self.lobby_names_by_puuid.read().await.clone();
        self.update_state(|s| {
            let lobby = parse_lobby_state_with_names(raw, s.lobby.as_ref(), &by_id, &by_puuid);
            if lobby.queue_id > 0 && s.phase == GameflowPhase::None {
                s.phase = GameflowPhase::Lobby;
            }
            s.lobby = Some(lobby);
            true
        });
    }

    async fn refresh_lobby(&self, client: &LcuClient) {
        match client.get_value("/lol-lobby/v2/lobby").await {
            Ok(raw) => {
                self.apply_lobby_raw(client, &raw).await;
            }
            Err(LcuError::HttpStatus { status, .. }) if status.as_u16() == 404 => {
                self.update_state(|s| {
                    let mut changed = false;
                    if s.lobby.is_some() {
                        s.lobby = None;
                        changed = true;
                    }
                    if s.phase == GameflowPhase::Lobby {
                        s.phase = GameflowPhase::None;
                        changed = true;
                    }
                    changed
                });
            }
            Err(_) => {}
        }
    }

    async fn refresh_search(&self, client: &LcuClient) {
        let now_ms = unix_now_ms();
        let local_id = *self.local_summoner_id.read().await;
        match client.get_value("/lol-matchmaking/v1/search").await {
            Ok(raw) => self.apply_search_state(&raw, local_id, now_ms),
            Err(LcuError::HttpStatus { status, .. }) if status.as_u16() == 404 => {
                // Cuando no está en búsqueda activa, consultar el search-state del lobby para detectar penalizaciones de dodge/baja prioridad.
                if let Ok(state_raw) = client
                    .get_value("/lol-lobby/v2/lobby/matchmaking/search-state")
                    .await
                {
                    self.apply_search_state(&state_raw, local_id, now_ms);
                    return;
                }
                self.update_state(|s| {
                    if let Some(lobby) = s.lobby.as_mut() {
                        if lobby.is_searching || !lobby.penalties.is_empty() {
                            lobby.is_searching = false;
                            lobby.search_elapsed_secs = None;
                            lobby.estimated_queue_secs = None;
                            lobby.penalties.clear();
                            return true;
                        }
                    }
                    false
                });
            }
            Err(_) => {}
        }
    }

    fn apply_search_state(&self, raw: &Value, local_id: Option<i64>, now_ms: u64) {
        let search_state = raw
            .get("searchState")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let is_searching = search_state.eq_ignore_ascii_case("Searching")
            || search_state.eq_ignore_ascii_case("Found");
        let elapsed = raw.get("timeInQueue").and_then(Value::as_f64);
        let estimated = raw.get("estimatedQueueTime").and_then(Value::as_f64);
        let penalties = parse_queue_penalties(raw, local_id, now_ms);

        self.update_state(|s| {
            if let Some(lobby) = s.lobby.as_mut() {
                lobby.is_searching = is_searching;
                lobby.search_elapsed_secs = if is_searching { elapsed } else { None };
                lobby.estimated_queue_secs = if is_searching { estimated } else { None };
                lobby.penalties = penalties;
                return true;
            }
            false
        });
    }

    async fn refresh_ready_check(&self, client: &LcuClient) {
        let now_ms = unix_now_ms();
        match client.get_value("/lol-matchmaking/v1/ready-check").await {
            Ok(raw) => self.apply_ready_check(&raw, now_ms).await,
            Err(_) => {
                *self.last_ready_check_active.write().await = false;
                self.update_state(|s| {
                    if s.ready_check.is_some() {
                        s.ready_check = None;
                        return true;
                    }
                    false
                });
            }
        }
    }

    async fn apply_ready_check(&self, raw: &Value, now_ms: u64) {
        let parsed = parse_ready_check_state(raw, now_ms);
        let is_active = parsed
            .as_ref()
            .map(|r| r.state.eq_ignore_ascii_case("InProgress"))
            .unwrap_or(false);

        let mut prev_active = self.last_ready_check_active.write().await;
        if is_active && !*prev_active {
            if let Some(rc) = &parsed {
                let _ = self.events_tx.send(DomainEvent::ReadyCheckAppeared {
                    ends_at_ms: rc.ends_at_ms,
                });
            }
        }
        *prev_active = is_active;
        drop(prev_active);

        self.update_state(|s| {
            s.ready_check = parsed;
            true
        });
    }

    async fn refresh_champ_select_metadata(&self, client: &LcuClient) {
        let pickable: Vec<i64> = client
            .get_value("/lol-champ-select/v1/pickable-champion-ids")
            .await
            .ok()
            .and_then(|v| v.as_array().cloned())
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_i64)
                    .filter(|id| *id > 0)
                    .collect()
            })
            .unwrap_or_default();

        let bannable: Vec<i64> = client
            .get_value("/lol-champ-select/v1/bannable-champion-ids")
            .await
            .ok()
            .and_then(|v| v.as_array().cloned())
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_i64)
                    .filter(|id| *id > 0)
                    .collect()
            })
            .unwrap_or_default();

        let rerolls = client
            .get_value("/lol-summoner/v1/current-summoner/reroll-points")
            .await
            .ok()
            .and_then(|v| v.get("numberOfRolls").and_then(Value::as_u64))
            .unwrap_or(0) as u32;

        // Detectar Arena (CHERRY, colas 1700/1750, mapa 30).
        let mut is_arena = self
            .snapshot()
            .lobby
            .as_ref()
            .map(|l| l.is_arena)
            .unwrap_or(false);
        if !is_arena {
            if let Ok(gf) = client.get_value("/lol-gameflow/v1/session").await {
                let mode = gf
                    .pointer("/gameData/queue/gameMode")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let qid = gf
                    .pointer("/gameData/queue/id")
                    .and_then(Value::as_i64)
                    .unwrap_or(-1);
                let map_id = gf.pointer("/map/id").and_then(Value::as_i64).unwrap_or(-1);
                is_arena = is_arena_mode(mode, qid) || map_id == 30;
            }
        }

        // Crowd Favorites en Arena (Riot mantiene el typo `favorte` en la LCU).
        let mut crowd_favs: Vec<i64> = client
            .get_value("/lol-lobby-team-builder/champ-select/v1/crowd-favorte-champion-list")
            .await
            .ok()
            .and_then(|v| v.as_array().cloned())
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_i64)
                    .filter(|id| *id > 0)
                    .collect()
            })
            .unwrap_or_default();
        if crowd_favs.is_empty() && is_arena {
            crowd_favs = client
                .get_value("/lol-lobby-team-builder/champ-select/v1/crowd-favorite-champion-list")
                .await
                .ok()
                .and_then(|v| v.as_array().cloned())
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_i64)
                        .filter(|id| *id > 0)
                        .collect()
                })
                .unwrap_or_default();
        }

        // Detectar ID de Bravery (Valentía) en Arena desde all-grid-champions (por defecto -3).
        let mut bravery_id = None;
        if is_arena || !crowd_favs.is_empty() {
            if let Ok(grid) = client
                .get_value("/lol-champ-select/v1/all-grid-champions")
                .await
            {
                if let Some(arr) = grid.as_array() {
                    bravery_id = arr.iter().find_map(|c| {
                        let id = c.get("id").and_then(Value::as_i64)?;
                        let name = c
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_ascii_lowercase();
                        (id == -3 || (id < -1 && (name.contains("bravery") || name.contains("valent"))))
                            .then_some(id)
                    });
                }
            }
            if bravery_id.is_none() && is_arena {
                bravery_id = Some(-3);
            }
        }

        let mut cache = self.cs_cache.write().await;
        cache.is_arena = is_arena;
        if !pickable.is_empty() {
            cache.pickable_champion_ids = pickable;
        }
        if !bannable.is_empty() {
            cache.bannable_champion_ids = bannable;
        }
        if !crowd_favs.is_empty() {
            cache.crowd_favorite_champion_ids = crowd_favs;
        }
        if bravery_id.is_some() {
            cache.bravery_champion_id = bravery_id;
        }
        cache.rerolls_remaining = rerolls;
    }

    async fn refresh_champ_select(&self, client: &LcuClient) {
        let now_ms = unix_now_ms();
        if let Ok(raw) = client.get_value("/lol-champ-select/v1/session").await {
            self.apply_champ_select(client, &raw, now_ms).await;
        }
    }

    async fn apply_champ_select(&self, client: &LcuClient, raw: &Value, now_ms: u64) {
        let incoming_phase = raw
            .pointer("/timer/phase")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();

        let should_refresh_meta = {
            let prev_phase = self.last_cs_phase.read().await;
            let phase_changed = *prev_phase != incoming_phase;
            let cache = self.cs_cache.read().await;
            let empty_lists =
                cache.bannable_champion_ids.is_empty() || cache.pickable_champion_ids.is_empty();
            phase_changed || (empty_lists && incoming_phase == "BAN_PICK")
        };

        if should_refresh_meta {
            *self.last_cs_phase.write().await = incoming_phase;
            self.refresh_champ_select_metadata(client).await;
        }

        let meta = {
            let cache = self.cs_cache.read().await;
            ChampSelectMeta {
                is_arena_hint: cache.is_arena,
                rerolls_remaining: cache.rerolls_remaining,
                pickable_champion_ids: cache.pickable_champion_ids.clone(),
                bannable_champion_ids: cache.bannable_champion_ids.clone(),
                crowd_favorite_champion_ids: cache.crowd_favorite_champion_ids.clone(),
                bravery_champion_id: cache.bravery_champion_id,
            }
        };

        let cs = parse_champ_select_state(raw, now_ms, meta);
        let active_local_actions: Vec<ChampSelectAction> = cs
            .actions
            .iter()
            .filter(|a| a.actor_cell_id == cs.local_cell_id && a.is_in_progress && !a.completed)
            .cloned()
            .collect();

        if !active_local_actions.is_empty() {
            let mut notified = self.notified_turns.write().await;
            for action in active_local_actions {
                if notified.insert(action.id) {
                    let _ = self.events_tx.send(DomainEvent::YourTurnToAct {
                        action_type: action.action_type,
                        ends_at_ms: cs.ends_at_ms,
                    });
                }
            }
        }

        self.update_state(|s| {
            s.champ_select = Some(cs);
            true
        });
    }

    async fn refresh_runes(&self, client: &LcuClient) {
        let pages_raw = client.get_value("/lol-perks/v1/pages").await.ok();
        let current_raw = client.get_value("/lol-perks/v1/currentpage").await.ok();
        let runes = parse_runes_state(pages_raw.as_ref(), current_raw.as_ref());
        self.update_state(|s| {
            s.runes = runes;
            true
        });
    }

    /// Refresca las invitaciones recibidas si hay un cliente LCU conectado y venció `min_interval_ms`.
    pub async fn refresh_received_invitations_throttled(&self, min_interval_ms: u64) {
        let Some(client) = self.active_lcu.read().await.clone() else {
            return;
        };
        let now = unix_now_ms();
        let last = self.last_invitations_refresh_ms.load(Ordering::Relaxed);
        if now.saturating_sub(last) < min_interval_ms {
            return;
        }
        self.refresh_received_invitations(&client, None).await;
    }

    async fn refresh_received_invitations(
        &self,
        client: &LcuClient,
        event_fallback: Option<&Value>,
    ) {
        self.last_invitations_refresh_ms
            .store(unix_now_ms(), Ordering::Relaxed);

        let v2_raw = match client.get_value("/lol-lobby/v2/received-invitations").await {
            Ok(v) => v,
            Err(LcuError::HttpStatus { status, .. }) if status.as_u16() == 404 => {
                Value::Array(Vec::new())
            }
            Err(_) => match event_fallback {
                Some(fallback) => fallback.clone(),
                None => return,
            },
        };

        let has_active_v2 = v2_raw
            .as_array()
            .map(|arr| {
                arr.iter().any(|inv| {
                    let is_self = inv
                        .get("isSelfInvite")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let state = inv
                        .get("state")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    !is_self && is_active_invitation_state(state)
                })
            })
            .unwrap_or(false);

        let party_fallback_raw = if !has_active_v2 {
            client
                .get_value("/lol-lobby/v1/parties/player")
                .await
                .ok()
        } else {
            None
        };

        let has_active_party = party_fallback_raw
            .as_ref()
            .map(|raw| {
                let current_party_id = raw
                    .pointer("/currentParty/partyId")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or_default();
                raw.get("parties")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter().any(|entry| {
                            let role = entry
                                .get("role")
                                .and_then(Value::as_str)
                                .unwrap_or_default();
                            let party_id = entry
                                .get("partyId")
                                .and_then(Value::as_str)
                                .map(str::trim)
                                .unwrap_or_default();
                            role.eq_ignore_ascii_case("INVITED")
                                && !party_id.is_empty()
                                && (current_party_id.is_empty() || party_id != current_party_id)
                        })
                    })
                    .unwrap_or(false)
            })
            .unwrap_or(false);

        let (names_by_id, names_by_puuid) = if has_active_v2 || has_active_party {
            if let Ok(friends_raw) = client.get_value("/lol-chat/v1/friends").await {
                parse_friend_name_maps(&friends_raw)
            } else {
                (HashMap::new(), HashMap::new())
            }
        } else {
            (HashMap::new(), HashMap::new())
        };

        let queues = self.snapshot().available_queues;
        let mut parsed = if has_active_v2 {
            parse_received_invitations(&v2_raw, &queues, &names_by_id, &names_by_puuid)
        } else if let Some(ref raw_party) = party_fallback_raw {
            parse_party_invitations(raw_party, &queues, &names_by_id, &names_by_puuid)
        } else {
            Vec::new()
        };

        for inv in &mut parsed {
            if inv.from_name == "Amigo" && inv.from_summoner_id > 0 {
                if let Ok(summoner) = client
                    .get_value(&format!("/lol-summoner/v1/summoners/{}", inv.from_summoner_id))
                    .await
                {
                    let game_name = summoner
                        .get("gameName")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .unwrap_or_default();
                    let tag_line = summoner
                        .get("tagLine")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .unwrap_or_default();
                    let resolved = if !game_name.is_empty() && !tag_line.is_empty() {
                        Some(format!("{game_name}#{tag_line}"))
                    } else if !game_name.is_empty() {
                        Some(game_name.to_string())
                    } else {
                        summoner
                            .get("displayName")
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_string)
                    };
                    if let Some(name) = resolved {
                        inv.from_name = name;
                    }
                }
            }
        }

        let prev_ids: HashSet<String> = self
            .snapshot()
            .received_invitations
            .into_iter()
            .map(|i| i.invitation_id)
            .collect();
        let new_entries: Vec<String> = parsed
            .iter()
            .filter(|i| !prev_ids.contains(&i.invitation_id))
            .map(|i| format!("Invitación recibida ({})", i.from_name))
            .collect();

        for label in new_entries {
            self.record_activity(label, ActivityOutcome::Info);
        }

        self.update_state(|s| {
            if s.received_invitations != parsed {
                s.received_invitations = parsed;
                return true;
            }
            false
        });
    }

    /// Consulta bajo demanda la lista de amigos de LoL (no se persiste ni se envía en snapshots WS).
    pub async fn fetch_friends(&self) -> Result<Vec<FriendSummary>, CommandError> {
        let client = self
            .active_lcu
            .read()
            .await
            .clone()
            .ok_or(CommandError::LcuDisconnected)?;
        let raw = client.get_value("/lol-chat/v1/friends").await?;
        Ok(parse_friends_list(&raw))
    }

    /// Consulta las páginas de runas/hechizos recomendadas por el cliente para el campeón actual.
    pub async fn fetch_recommended_runes(
        &self,
        champion_id: i64,
        position: &str,
        map_id: i64,
    ) -> Result<Vec<RecommendedRunePage>, CommandError> {
        if champion_id <= 0 {
            return Err(CommandError::InvalidInput("championId inválido".to_string()));
        }
        let client = self
            .active_lcu
            .read()
            .await
            .clone()
            .ok_or(CommandError::LcuDisconnected)?;

        let pos = normalize_lcu_position(position);
        let safe_map = if map_id == 12 { 12 } else { 11 };

        let primary_path =
            format!("/lol-perks/v1/recommended-pages/champion/{champion_id}/position/{pos}/map/{safe_map}");
        let mut parsed = client
            .get_value(&primary_path)
            .await
            .ok()
            .map(|raw| parse_recommended_pages(&raw))
            .unwrap_or_default();

        if parsed.is_empty() && pos != "NONE" {
            let fallback_path =
                format!("/lol-perks/v1/recommended-pages/champion/{champion_id}/position/NONE/map/{safe_map}");
            parsed = client
                .get_value(&fallback_path)
                .await
                .ok()
                .map(|raw| parse_recommended_pages(&raw))
                .unwrap_or_default();
        }

        Ok(parsed)
    }

    /// Consulta las skins y chromas propios/desbloqueados del campeón actual en Champ Select.
    pub async fn fetch_champ_select_skins(&self) -> Result<ChampSelectSkinsResponse, CommandError> {
        let client = self
            .active_lcu
            .read()
            .await
            .clone()
            .ok_or(CommandError::LcuDisconnected)?;

        let selected_skin_id = client
            .get_value("/lol-champ-select/v1/session/my-selection")
            .await
            .ok()
            .and_then(|v| v.get("selectedSkinId").and_then(Value::as_i64))
            .unwrap_or(0);

        let raw = client
            .get_value("/lol-champ-select/v1/skin-carousel-skins")
            .await?;

        Ok(parse_skin_carousel(&raw, selected_skin_id))
    }

    /// Consulta el chat del equipo en modo solo lectura (anonimizado en Champ Select).
    pub async fn fetch_readonly_chat(&self, scope: &str) -> Result<ReadOnlyChatResponse, CommandError> {
        let client = self
            .active_lcu
            .read()
            .await
            .clone()
            .ok_or(CommandError::LcuDisconnected)?;

        let convs = client
            .get_value("/lol-chat/v1/conversations")
            .await?
            .as_array()
            .cloned()
            .unwrap_or_default();

        let is_champ_select = scope == "champSelect";
        let conv_id = convs.iter().find_map(|c| {
            let ty = c.get("type").and_then(Value::as_str).unwrap_or_default();
            let id = c.get("id").and_then(Value::as_str)?;
            if is_champ_select {
                (ty.eq_ignore_ascii_case("championSelect")
                    || id.contains("@champ-select."))
                    .then(|| id.to_string())
            } else {
                (ty.eq_ignore_ascii_case("customGame")
                    || ty.eq_ignore_ascii_case("groupChat")
                    || ty.eq_ignore_ascii_case("party")
                    || id.contains("@lol-pre-game.")
                    || id.contains("@lvl."))
                    .then(|| id.to_string())
            }
        });

        let Some(id) = conv_id else {
            return Ok(ReadOnlyChatResponse {
                available: false,
                messages: Vec::new(),
            });
        };

        let (names_by_id, names_by_puuid) = if is_champ_select {
            // Anonimización estricta en Champ Select: nunca cruzar nombres ni PUUIDs.
            (HashMap::new(), HashMap::new())
        } else {
            if self.lobby_names_by_id.read().await.is_empty()
                && self.lobby_names_by_puuid.read().await.is_empty()
            {
                if let Ok(lobby_raw) = client.get_value("/lol-lobby/v2/lobby").await {
                    self.hydrate_lobby_names(&client, &lobby_raw).await;
                }
            }
            let mut by_id = self.lobby_names_by_id.read().await.clone();
            let mut by_puuid = self.lobby_names_by_puuid.read().await.clone();
            if let Ok(friends_raw) = client.get_value("/lol-chat/v1/friends").await {
                let (f_ids, f_puuids) = parse_friend_short_name_maps(&friends_raw);
                for (k, v) in f_ids {
                    by_id.entry(k).or_insert(v);
                }
                for (k, v) in f_puuids {
                    by_puuid.entry(k).or_insert(v);
                }
            }
            (by_id, by_puuid)
        };

        let encoded_id = percent_encode_path_segment(&id);
        let msgs_raw = client
            .get_value(&format!("/lol-chat/v1/conversations/{encoded_id}/messages"))
            .await?;
        let local_id = *self.local_summoner_id.read().await;
        let local_puuid = self.local_puuid.read().await.clone();
        let messages = parse_chat_messages(
            &msgs_raw,
            local_id,
            local_puuid.as_deref(),
            is_champ_select,
            &names_by_id,
            &names_by_puuid,
        );

        Ok(ReadOnlyChatResponse {
            available: true,
            messages,
        })
    }

    async fn upsert_rune_page(
        &self,
        client: &LcuClient,
        page_id: Option<i64>,
        name: &str,
        primary_style_id: i64,
        sub_style_id: i64,
        selected_perk_ids: &[i64],
    ) -> Result<(), LcuError> {
        let payload = json!({
            "name": name,
            "primaryStyleId": primary_style_id,
            "subStyleId": sub_style_id,
            "selectedPerkIds": selected_perk_ids,
            "current": true,
        });

        if let Some(id) = page_id {
            client
                .put_value(&format!("/lol-perks/v1/pages/{id}"), Some(&payload))
                .await?;
            let id_val = Value::Number(id.into());
            client
                .put_value("/lol-perks/v1/currentpage", Some(&id_val))
                .await?;
        } else {
            let created = client
                .post_value("/lol-perks/v1/pages", Some(&payload))
                .await?;
            if let Some(new_id) = created.get("id").and_then(Value::as_i64) {
                let id_val = Value::Number(new_id.into());
                client
                    .put_value("/lol-perks/v1/currentpage", Some(&id_val))
                    .await?;
            }
        }
        Ok(())
    }

    fn update_state<F>(&self, mutate: F)
    where
        F: FnOnce(&mut KindredState) -> bool,
    {
        self.state_tx.send_if_modified(|state| {
            let changed = mutate(state);
            if changed {
                state.seq = state.seq.saturating_add(1);
                state.server_time_ms = unix_now_ms();
            }
            changed
        });
    }
}

fn validate_invitation_id(raw: &str) -> Result<(), CommandError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.chars().any(char::is_whitespace)
    {
        return Err(CommandError::InvalidInput("invitationId inválido".to_string()));
    }
    Ok(())
}

fn validate_rune_page(
    primary_style_id: i64,
    sub_style_id: i64,
    selected_perk_ids: &[i64],
) -> Result<(), CommandError> {
    if primary_style_id <= 0 || sub_style_id <= 0 || primary_style_id == sub_style_id {
        return Err(CommandError::InvalidInput(
            "las ramas primaria y secundaria deben ser válidas y distintas".to_string(),
        ));
    }
    if selected_perk_ids.len() != 9 || selected_perk_ids.iter().any(|id| *id <= 0) {
        return Err(CommandError::InvalidInput(
            "la página de runas debe incluir 9 runas válidas".to_string(),
        ));
    }
    Ok(())
}

fn sanitize_rune_page_name(name: &str) -> String {
    let clean: String = name.trim().chars().take(28).collect();
    if clean.is_empty() {
        "Wolf Runas".to_string()
    } else {
        clean
    }
}

fn normalize_lcu_position(pos: &str) -> &'static str {
    match pos.trim().to_ascii_uppercase().as_str() {
        "TOP" => "TOP",
        "JUNGLE" => "JUNGLE",
        "MIDDLE" | "MID" => "MIDDLE",
        "BOTTOM" | "ADC" | "BOT" => "BOTTOM",
        "UTILITY" | "SUPPORT" | "SUP" => "UTILITY",
        _ => "NONE",
    }
}

fn percent_encode_path_segment(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_encodes_chat_conversation_id_segment() {
        assert_eq!(
            percent_encode_path_segment("abc-123_def.456~x"),
            "abc-123_def.456~x"
        );
        assert_eq!(
            percent_encode_path_segment("room@champ-select.lan?a=1#b/c%20 d"),
            "room%40champ-select.lan%3Fa%3D1%23b%2Fc%2520%20d"
        );
    }
}
