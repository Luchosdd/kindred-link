use crate::config::{FlashSlot, FLASH_SPELL_ID};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn unix_now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameflowPhase {
    Disconnected,
    None,
    Lobby,
    Matchmaking,
    ReadyCheck,
    ChampSelect,
    InProgress,
    Reconnect,
    WaitingForStats,
    EndOfGame,
    Unknown(String),
}

impl GameflowPhase {
    pub fn from_lcu_str(raw: &str) -> Self {
        match raw.trim() {
            "None" | "" => Self::None,
            "Lobby" => Self::Lobby,
            "Matchmaking" => Self::Matchmaking,
            "ReadyCheck" => Self::ReadyCheck,
            "ChampSelect" => Self::ChampSelect,
            "InProgress" | "GameStart" => Self::InProgress,
            "Reconnect" => Self::Reconnect,
            "WaitingForStats" => Self::WaitingForStats,
            "PreEndOfGame" | "EndOfGame" => Self::EndOfGame,
            other => Self::Unknown(other.to_string()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwiftplaySlot {
    pub champion_id: i64,
    pub position_preference: String,
    pub spell1: i64,
    pub spell2: i64,
    #[serde(default)]
    pub skin_id: i64,
    #[serde(default = "default_empty_perks")]
    pub perks: String,
}

fn default_empty_perks() -> String {
    r#"{"perkIds":[],"perkStyle":-1,"perkSubStyle":-1}"#.to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueOption {
    pub id: i64,
    pub name: String,
    pub short_name: String,
    pub game_mode: String,
    pub is_ranked: bool,
    pub max_party_size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceivedInvitation {
    pub invitation_id: String,
    pub from_summoner_id: i64,
    pub from_name: String,
    pub queue_id: i64,
    pub queue_name: String,
    pub game_mode: String,
    pub state: String,
    pub can_accept: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutgoingInvitation {
    pub to_summoner_id: i64,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendSummary {
    pub summoner_id: i64,
    pub game_name: String,
    pub game_tag: String,
    pub availability: String,
    pub product: String,
    pub is_online_lol: bool,
    pub is_offline: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueuePenalty {
    pub kind: String,
    pub reason: String,
    pub remaining_secs: f64,
    pub ends_at_ms: u64,
    pub affected_count: usize,
    pub affects_local_player: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChromaOption {
    pub id: i64,
    pub name: String,
    pub colors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkinOption {
    pub id: i64,
    pub champion_id: i64,
    pub skin_num: i64,
    pub name: String,
    pub is_base: bool,
    pub chromas: Vec<ChromaOption>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectSkinsResponse {
    pub selected_skin_id: i64,
    pub skins: Vec<SkinOption>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessageItem {
    pub id: String,
    pub author: String,
    pub body: String,
    pub is_self: bool,
    pub is_system: bool,
    pub timestamp: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadOnlyChatResponse {
    pub available: bool,
    pub messages: Vec<ChatMessageItem>,
}

pub fn is_arena_mode(game_mode: &str, queue_id: i64) -> bool {
    game_mode.eq_ignore_ascii_case("CHERRY") || queue_id == 1700 || queue_id == 1750
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LobbyMemberSummary {
    pub name: String,
    pub is_leader: bool,
    pub is_local_player: bool,
    pub ready: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LobbyState {
    pub queue_id: i64,
    pub game_mode: String,
    pub is_swiftplay: bool,
    #[serde(default)]
    pub is_arena: bool,
    pub can_start_activity: bool,
    pub is_leader: bool,
    pub allowed_invite_others: bool,
    pub is_searching: bool,
    pub search_elapsed_secs: Option<f64>,
    pub estimated_queue_secs: Option<f64>,
    pub member_count: usize,
    pub ready_member_count: usize,
    #[serde(default)]
    pub members: Vec<LobbyMemberSummary>,
    pub first_position: String,
    pub second_position: String,
    pub swiftplay_slots: Vec<SwiftplaySlot>,
    pub invitations: Vec<OutgoingInvitation>,
    pub penalties: Vec<QueuePenalty>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadyCheckState {
    pub state: String,
    pub player_response: String,
    pub timer_secs: f64,
    pub ends_at_ms: u64,
    pub dodge_warning: String,
}

/// Jugador en Champ Select sanitizado según reglas de integridad competitiva de Riot.
/// Nunca contiene `summonerId`, `puuid`, `obfuscatedPuuid`, `gameName`, `tagLine` ni nombres.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectPlayer {
    pub cell_id: i64,
    pub slot_index: usize,
    #[serde(default)]
    pub team_id: i32,
    pub assigned_position: String,
    pub champion_id: i64,
    pub champion_pick_intent: i64,
    pub selected_skin_id: i64,
    pub spell1_id: i64,
    pub spell2_id: i64,
    pub is_local_player: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectAction {
    pub id: i64,
    #[serde(default)]
    pub turn_index: usize,
    pub actor_cell_id: i64,
    pub action_type: String,
    pub champion_id: i64,
    pub completed: bool,
    pub is_in_progress: bool,
    pub is_ally_action: bool,
}

/// Resumen mínimo de la partida en curso o recién finalizada (solo datos propios).
/// Nunca contiene nombres, PUUIDs ni estadísticas de otros jugadores.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveMatchSummary {
    pub queue_id: i64,
    pub game_mode: String,
    pub map_id: i64,
    pub champion_id: i64,
    pub assigned_position: String,
    pub spell1_id: i64,
    pub spell2_id: i64,
    pub started_at_ms: u64,
    pub ended_at_ms: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectBans {
    pub my_team_bans: Vec<i64>,
    pub their_team_bans: Vec<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SwapKind {
    PickOrder,
    Position,
    Champion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectSwap {
    pub id: i64,
    pub cell_id: i64,
    pub kind: SwapKind,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectState {
    pub local_cell_id: i64,
    pub is_custom_game: bool,
    pub is_aram: bool,
    #[serde(default)]
    pub is_arena: bool,
    #[serde(default)]
    pub allow_duplicate_picks: bool,
    pub bench_enabled: bool,
    pub rerolls_remaining: u32,
    pub bench_champion_ids: Vec<i64>,
    #[serde(default)]
    pub crowd_favorite_champion_ids: Vec<i64>,
    #[serde(default)]
    pub bravery_champion_id: Option<i64>,
    pub phase: String,
    pub ends_at_ms: u64,
    pub time_left_ms: i64,
    pub my_team: Vec<ChampSelectPlayer>,
    pub their_team: Vec<ChampSelectPlayer>,
    pub actions: Vec<ChampSelectAction>,
    pub bans: ChampSelectBans,
    pub swaps: Vec<ChampSelectSwap>,
    pub pickable_champion_ids: Vec<i64>,
    pub bannable_champion_ids: Vec<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct ChampSelectMeta {
    pub is_arena_hint: bool,
    pub rerolls_remaining: u32,
    pub pickable_champion_ids: Vec<i64>,
    pub bannable_champion_ids: Vec<i64>,
    pub crowd_favorite_champion_ids: Vec<i64>,
    pub bravery_champion_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunePageSummary {
    pub id: i64,
    pub name: String,
    pub primary_style_id: i64,
    pub sub_style_id: i64,
    pub selected_perk_ids: Vec<i64>,
    pub is_editable: bool,
    pub is_valid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecommendedRunePage {
    pub title: String,
    pub position: String,
    pub primary_style_id: i64,
    pub sub_style_id: i64,
    pub selected_perk_ids: Vec<i64>,
    pub summoner_spell_ids: Vec<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunesState {
    pub current_page_id: Option<i64>,
    pub pages: Vec<RunePageSummary>,
}

/// Snapshot canónico y normalizado que Lamb publica como fuente única de verdad.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KindredState {
    pub seq: u64,
    pub server_time_ms: u64,
    pub lcu_connected: bool,
    pub client_version: Option<String>,
    pub ddragon_version: Option<String>,
    pub locale: String,
    #[serde(default)]
    pub flash_slot: FlashSlot,
    pub phase: GameflowPhase,
    pub available_queues: Vec<QueueOption>,
    pub received_invitations: Vec<ReceivedInvitation>,
    pub lobby: Option<LobbyState>,
    pub ready_check: Option<ReadyCheckState>,
    pub champ_select: Option<ChampSelectState>,
    #[serde(default)]
    pub active_match: Option<ActiveMatchSummary>,
    pub runes: RunesState,
}

impl KindredState {
    pub fn disconnected(locale: String, flash_slot: FlashSlot) -> Self {
        Self {
            seq: 0,
            server_time_ms: unix_now_ms(),
            lcu_connected: false,
            client_version: None,
            ddragon_version: None,
            locale,
            flash_slot,
            phase: GameflowPhase::Disconnected,
            available_queues: Vec::new(),
            received_invitations: Vec::new(),
            lobby: None,
            ready_check: None,
            champ_select: None,
            active_match: None,
            runes: RunesState::default(),
        }
    }
}

/// Extrae el resumen de la partida activa/recién finalizada desde `/lol-gameflow/v1/session`
/// filtrando únicamente al jugador local (sin nombres, PUUIDs ni datos de terceros).
pub fn parse_active_match_summary(
    session_raw: &Value,
    local_summoner_id: Option<i64>,
    local_puuid: Option<&str>,
    prev: Option<&ActiveMatchSummary>,
    now_ms: u64,
    is_ended: bool,
) -> Option<ActiveMatchSummary> {
    let queue_id = session_raw
        .pointer("/gameData/queue/id")
        .and_then(Value::as_i64)
        .filter(|&id| id > 0)
        .or_else(|| prev.map(|p| p.queue_id))
        .unwrap_or(-1);
    let game_mode = session_raw
        .pointer("/gameData/queue/gameMode")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .or_else(|| prev.map(|p| p.game_mode.clone()))
        .unwrap_or_default();
    let map_id = session_raw
        .pointer("/map/id")
        .and_then(Value::as_i64)
        .or_else(|| session_raw.pointer("/gameData/queue/mapId").and_then(Value::as_i64))
        .filter(|&id| id > 0)
        .or_else(|| prev.map(|p| p.map_id))
        .unwrap_or(11);

    let local_puuid_norm = local_puuid
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    let matches_local = |entry: &Value| -> bool {
        let sid = entry.get("summonerId").and_then(Value::as_i64).unwrap_or(0);
        if local_summoner_id.is_some_and(|me| me > 0 && sid == me) {
            return true;
        }
        if let Some(me_puuid) = local_puuid_norm.as_deref() {
            if let Some(entry_puuid) = entry.get("puuid").and_then(Value::as_str) {
                if entry_puuid.trim().eq_ignore_ascii_case(me_puuid) {
                    return true;
                }
            }
        }
        false
    };

    let mut champion_id = prev.map(|p| p.champion_id).unwrap_or(0);
    let mut assigned_position = prev
        .map(|p| p.assigned_position.clone())
        .unwrap_or_default();
    let mut spell1_id = prev.map(|p| p.spell1_id).unwrap_or(0);
    let mut spell2_id = prev.map(|p| p.spell2_id).unwrap_or(0);

    for path in ["/gameData/teamOne", "/gameData/teamTwo"] {
        if let Some(team) = session_raw.pointer(path).and_then(Value::as_array) {
            if let Some(me) = team.iter().find(|entry| matches_local(entry)) {
                if let Some(cid) = me.get("championId").and_then(Value::as_i64) {
                    if cid > 0 {
                        champion_id = cid;
                    }
                }
                if let Some(pos) = me
                    .get("selectedPosition")
                    .or_else(|| me.get("assignedPosition"))
                    .and_then(Value::as_str)
                {
                    let trimmed = pos.trim();
                    if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("NONE") {
                        assigned_position = trimmed.to_string();
                    }
                }
                break;
            }
        }
    }

    if let Some(selections) = session_raw
        .pointer("/gameData/playerChampionSelections")
        .and_then(Value::as_array)
    {
        if let Some(sel) = selections.iter().find(|entry| matches_local(entry)) {
            if let Some(cid) = sel.get("championId").and_then(Value::as_i64) {
                if cid > 0 {
                    champion_id = cid;
                }
            }
            if let Some(s1) = sel.get("spell1Id").and_then(Value::as_i64) {
                if s1 > 0 {
                    spell1_id = s1;
                }
            }
            if let Some(s2) = sel.get("spell2Id").and_then(Value::as_i64) {
                if s2 > 0 {
                    spell2_id = s2;
                }
            }
        }
    }

    if champion_id <= 0 && queue_id <= 0 {
        return prev.cloned();
    }

    let started_at_ms = prev
        .map(|p| p.started_at_ms)
        .filter(|&t| t > 0)
        .or_else(|| {
            session_raw
                .pointer("/gameData/gameStartTime")
                .and_then(Value::as_u64)
                .filter(|&t| t > 1_000_000_000_000)
        })
        .unwrap_or(now_ms);

    let ended_at_ms = if is_ended {
        prev.and_then(|p| p.ended_at_ms).or(Some(now_ms))
    } else {
        None
    };

    Some(ActiveMatchSummary {
        queue_id,
        game_mode,
        map_id,
        champion_id,
        assigned_position,
        spell1_id,
        spell2_id,
        started_at_ms,
        ended_at_ms,
    })
}

/// Ordena un par de hechizos recomendados `[spell1Id, spell2Id]` (D, F) según la preferencia de Flash.
/// - Si la recomendación no incluye Flash (`4`), la devuelve sin cambios.
/// - En `Auto`, respeta el slot donde ya está Flash en la selección actual si existe.
pub fn order_recommended_spells(
    spells: [i64; 2],
    pref: FlashSlot,
    current_spells: Option<(i64, i64)>,
) -> [i64; 2] {
    if spells[0] != FLASH_SPELL_ID && spells[1] != FLASH_SPELL_ID {
        return spells;
    }

    let desired_index = match pref {
        FlashSlot::D => Some(0),
        FlashSlot::F => Some(1),
        FlashSlot::Auto => match current_spells {
            Some((s1, _)) if s1 == FLASH_SPELL_ID => Some(0),
            Some((_, s2)) if s2 == FLASH_SPELL_ID => Some(1),
            _ => None,
        },
    };

    match desired_index {
        Some(0) if spells[1] == FLASH_SPELL_ID => [spells[1], spells[0]],
        Some(1) if spells[0] == FLASH_SPELL_ID => [spells[1], spells[0]],
        _ => spells,
    }
}

fn inline_member_display_name(m: &Value) -> Option<String> {
    for key in ["gameName", "riotIdGameName", "displayName", "summonerName"] {
        if let Some(val) = m.get(key).and_then(Value::as_str) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

pub struct InlineLobbyNames {
    pub by_id: HashMap<i64, String>,
    pub by_puuid: HashMap<String, String>,
    pub unresolved: Vec<(i64, String)>,
}

/// Extrae nombres inline presentes en `/lol-lobby/v2/lobby` y devuelve los miembros
/// `(summoner_id, puuid)` no locales que todavía requieren resolución de nombre.
pub fn extract_inline_lobby_member_names(raw: &Value) -> InlineLobbyNames {
    let mut by_id = HashMap::new();
    let mut by_puuid = HashMap::new();
    let mut unresolved = Vec::new();

    let local_id = raw
        .pointer("/localMember/summonerId")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let local_puuid = raw
        .pointer("/localMember/puuid")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();

    if let Some(local) = raw.get("localMember") {
        if let Some(name) = inline_member_display_name(local) {
            if local_id > 0 {
                by_id.insert(local_id, name.clone());
            }
            if !local_puuid.is_empty() {
                by_puuid.insert(local_puuid.clone(), name);
            }
        }
    }

    if let Some(arr) = raw.get("members").and_then(Value::as_array) {
        for m in arr {
            let sid = m.get("summonerId").and_then(Value::as_i64).unwrap_or(0);
            let puuid = m
                .get("puuid")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_default();
            let is_local = (local_id > 0 && sid == local_id)
                || (!local_puuid.is_empty() && !puuid.is_empty() && puuid == local_puuid);

            if let Some(name) = inline_member_display_name(m) {
                if sid > 0 {
                    by_id.insert(sid, name.clone());
                }
                if !puuid.is_empty() {
                    by_puuid.insert(puuid.clone(), name);
                }
            } else if !is_local && (sid > 0 || !puuid.is_empty()) {
                unresolved.push((sid, puuid));
            }
        }
    }

    InlineLobbyNames {
        by_id,
        by_puuid,
        unresolved,
    }
}

/// Normaliza `/lol-lobby/v2/lobby` a `LobbyState` (sin IDs personales).
#[cfg(test)]
pub fn parse_lobby_state(raw: &Value, prev: Option<&LobbyState>) -> LobbyState {
    let empty_ids = HashMap::new();
    let empty_puuids = HashMap::new();
    parse_lobby_state_with_names(raw, prev, &empty_ids, &empty_puuids)
}

/// Normaliza `/lol-lobby/v2/lobby` a `LobbyState` resolviendo nombres visibles del grupo
/// (sin exponer `summonerId` ni `puuid` en el snapshot).
pub fn parse_lobby_state_with_names(
    raw: &Value,
    prev: Option<&LobbyState>,
    names_by_id: &HashMap<i64, String>,
    names_by_puuid: &HashMap<String, String>,
) -> LobbyState {
    let queue_id = raw
        .pointer("/gameConfig/queueId")
        .and_then(Value::as_i64)
        .unwrap_or(-1);
    let game_mode = raw
        .pointer("/gameConfig/gameMode")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let is_swiftplay = game_mode.eq_ignore_ascii_case("SWIFTPLAY") || queue_id == 480;
    let is_arena = is_arena_mode(&game_mode, queue_id);
    let can_start_activity = raw
        .get("canStartActivity")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let is_leader = raw
        .pointer("/localMember/isLeader")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let allowed_invite_others = raw
        .pointer("/localMember/allowedInviteOthers")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let invitations = raw
        .get("invitations")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|inv| {
                    let to_summoner_id = inv.get("toSummonerId").and_then(Value::as_i64)?;
                    let state = inv
                        .get("state")
                        .and_then(Value::as_str)
                        .unwrap_or("Pending")
                        .to_string();
                    Some(OutgoingInvitation {
                        to_summoner_id,
                        state,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let local_id = raw
        .pointer("/localMember/summonerId")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let local_puuid = raw
        .pointer("/localMember/puuid")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();

    let members_arr = raw.get("members").and_then(Value::as_array);
    let member_count = members_arr.map(Vec::len).unwrap_or(0);
    let ready_member_count = members_arr
        .map(|arr| {
            arr.iter()
                .filter(|m| m.get("ready").and_then(Value::as_bool).unwrap_or(false))
                .count()
        })
        .unwrap_or(0);

    let members = members_arr
        .map(|arr| {
            arr.iter()
                .enumerate()
                .map(|(idx, m)| {
                    let sid = m.get("summonerId").and_then(Value::as_i64).unwrap_or(0);
                    let puuid = m
                        .get("puuid")
                        .and_then(Value::as_str)
                        .map(|s| s.trim().to_ascii_lowercase())
                        .unwrap_or_default();
                    let is_local_player = (local_id > 0 && sid == local_id)
                        || (!local_puuid.is_empty() && !puuid.is_empty() && puuid == local_puuid);
                    let member_is_leader = m
                        .get("isLeader")
                        .and_then(Value::as_bool)
                        .unwrap_or(is_local_player && is_leader);
                    let ready = m.get("ready").and_then(Value::as_bool).unwrap_or(false);

                    let name = if is_local_player {
                        "Tú".to_string()
                    } else {
                        inline_member_display_name(m)
                            .or_else(|| {
                                (sid > 0).then(|| names_by_id.get(&sid).cloned()).flatten()
                            })
                            .or_else(|| {
                                (!puuid.is_empty())
                                    .then(|| names_by_puuid.get(&puuid).cloned())
                                    .flatten()
                            })
                            .unwrap_or_else(|| format!("Jugador {}", idx + 1))
                    };

                    LobbyMemberSummary {
                        name,
                        is_leader: member_is_leader,
                        is_local_player,
                        ready,
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let first_position = raw
        .pointer("/localMember/firstPositionPreference")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let second_position = raw
        .pointer("/localMember/secondPositionPreference")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();

    let swiftplay_slots = raw
        .pointer("/localMember/playerSlots")
        .and_then(parse_swiftplay_slots)
        .unwrap_or_default();

    let is_searching = prev.map(|p| p.is_searching).unwrap_or(false);
    let search_elapsed_secs = prev.and_then(|p| p.search_elapsed_secs);
    let estimated_queue_secs = prev.and_then(|p| p.estimated_queue_secs);
    let penalties = prev.map(|p| p.penalties.clone()).unwrap_or_default();

    LobbyState {
        queue_id,
        game_mode,
        is_swiftplay,
        is_arena,
        can_start_activity,
        is_leader,
        allowed_invite_others,
        is_searching,
        search_elapsed_secs,
        estimated_queue_secs,
        member_count,
        ready_member_count,
        members,
        first_position,
        second_position,
        swiftplay_slots,
        invitations,
        penalties,
    }
}

/// Extrae esperas/penalizaciones por abandono o baja prioridad (propias y de compañeros de lobby).
pub fn parse_queue_penalties(
    raw: &Value,
    local_summoner_id: Option<i64>,
    now_ms: u64,
) -> Vec<QueuePenalty> {
    let mut out = Vec::new();

    if let Some(lp) = raw.get("lowPriorityData").and_then(Value::as_object) {
        let remaining = lp
            .get("penaltyTimeRemaining")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        if remaining > 0.5 {
            let ids = parse_i64_array(lp.get("penalizedSummonerIds"));
            let affects_local = local_summoner_id
                .map(|me| ids.contains(&me))
                .unwrap_or(!ids.is_empty());
            let reason = lp
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            out.push(QueuePenalty {
                kind: "lowPriority".to_string(),
                reason,
                remaining_secs: remaining,
                ends_at_ms: now_ms.saturating_add((remaining * 1000.0) as u64),
                affected_count: ids.len().max(1),
                affects_local_player: affects_local,
            });
        }
    }

    if let Some(errors) = raw.get("errors").and_then(Value::as_array) {
        for err in errors {
            let remaining = err
                .get("penaltyTimeRemaining")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            if remaining <= 0.5 {
                continue;
            }
            let error_type = err
                .get("errorType")
                .and_then(Value::as_str)
                .unwrap_or("QUEUE_PENALTY")
                .to_string();
            let penalized_id = err
                .get("penalizedSummonerId")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let affects_local = if penalized_id > 0 {
                local_summoner_id == Some(penalized_id)
            } else {
                true
            };
            let kind = if error_type.to_ascii_uppercase().contains("DODGE") {
                "dodge".to_string()
            } else {
                "queuePenalty".to_string()
            };
            out.push(QueuePenalty {
                kind,
                reason: error_type,
                remaining_secs: remaining,
                ends_at_ms: now_ms.saturating_add((remaining * 1000.0) as u64),
                affected_count: 1,
                affects_local_player: affects_local,
            });
        }
    }

    out
}

/// Normaliza `/lol-champ-select/v1/skin-carousel-skins` reteniendo solo skins/chromas propios o desbloqueados.
pub fn parse_skin_carousel(raw: &Value, selected_skin_id: i64) -> ChampSelectSkinsResponse {
    let Some(arr) = raw.as_array() else {
        return ChampSelectSkinsResponse {
            selected_skin_id,
            skins: Vec::new(),
        };
    };

    let mut skins = Vec::new();
    for item in arr {
        let unlocked = item
            .get("unlocked")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            || item
                .pointer("/ownership/owned")
                .and_then(Value::as_bool)
                .unwrap_or(false);
        let is_base = item.get("isBase").and_then(Value::as_bool).unwrap_or(false);
        let disabled = item.get("disabled").and_then(Value::as_bool).unwrap_or(false);
        if (!unlocked && !is_base) || disabled {
            continue;
        }
        let Some(id) = item.get("id").and_then(Value::as_i64) else {
            continue;
        };
        if id <= 0 {
            continue;
        }
        let champion_id = item
            .get("championId")
            .and_then(Value::as_i64)
            .unwrap_or(id / 1000);
        let skin_num = id % 1000;
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Aspecto")
            .to_string();

        let chromas = item
            .get("childSkins")
            .and_then(Value::as_array)
            .map(|children| {
                children
                    .iter()
                    .filter_map(|c| {
                        let c_unlocked = c
                            .get("unlocked")
                            .and_then(Value::as_bool)
                            .unwrap_or(false)
                            || c.pointer("/ownership/owned")
                                .and_then(Value::as_bool)
                                .unwrap_or(false);
                        let c_disabled =
                            c.get("disabled").and_then(Value::as_bool).unwrap_or(false);
                        if !c_unlocked || c_disabled {
                            return None;
                        }
                        let cid = c.get("id").and_then(Value::as_i64)?;
                        let cname = c
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("Chroma")
                            .to_string();
                        let colors = c
                            .get("colors")
                            .and_then(Value::as_array)
                            .map(|cols| {
                                cols.iter()
                                    .filter_map(Value::as_str)
                                    .map(String::from)
                                    .collect()
                            })
                            .unwrap_or_default();
                        Some(ChromaOption {
                            id: cid,
                            name: cname,
                            colors,
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        skins.push(SkinOption {
            id,
            champion_id,
            skin_num,
            name,
            is_base,
            chromas,
        });
    }

    ChampSelectSkinsResponse {
        selected_skin_id,
        skins,
    }
}

fn extract_sender_puuid(msg: &Value) -> Option<String> {
    for key in ["fromPid", "fromId"] {
        if let Some(raw) = msg.get(key).and_then(Value::as_str) {
            let head = raw.split('@').next().unwrap_or_default().trim();
            if !head.is_empty() && !head.chars().all(|c| c.is_ascii_digit()) {
                return Some(head.to_ascii_lowercase());
            }
        }
    }
    None
}

/// Normaliza mensajes de `/lol-chat/v1/conversations/{id}/messages` en modo solo lectura.
/// Cuando `anonymize == true` (Champ Select), nunca expone nombres reales ni Riot IDs.
pub fn parse_chat_messages(
    raw: &Value,
    local_summoner_id: Option<i64>,
    local_puuid: Option<&str>,
    anonymize: bool,
    lobby_names_by_id: &HashMap<i64, String>,
    lobby_names_by_puuid: &HashMap<String, String>,
) -> Vec<ChatMessageItem> {
    let Some(arr) = raw.as_array() else {
        return Vec::new();
    };

    let local_puuid_norm = local_puuid
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    let mut alias_map: HashMap<String, String> = HashMap::new();
    let mut next_alias = 1usize;

    let mut items = Vec::new();
    for m in arr {
        let raw_body = m
            .get("body")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim();
        if raw_body.is_empty() {
            continue;
        }
        let msg_type = m
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("chat");
        let is_joined = raw_body.eq_ignore_ascii_case("joined_room");
        let is_left = raw_body.eq_ignore_ascii_case("left_room");
        let is_room_event = is_joined || is_left;
        // En MUC/XMPP de la LCU los mensajes normales de jugadores llegan como `groupchat`.
        let is_system = msg_type.eq_ignore_ascii_case("system") || is_room_event;

        let from_summoner_id = m
            .get("fromSummonerId")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let from_puuid = extract_sender_puuid(m);

        let is_self = local_summoner_id
            .map(|me| me > 0 && me == from_summoner_id)
            .unwrap_or(false)
            || local_puuid_norm
                .as_deref()
                .is_some_and(|me| from_puuid.as_deref().is_some_and(|fp| fp == me));

        let resolved_name = if anonymize {
            None
        } else {
            (from_summoner_id > 0)
                .then(|| lobby_names_by_id.get(&from_summoner_id).cloned())
                .flatten()
                .or_else(|| {
                    from_puuid
                        .as_deref()
                        .and_then(|p| lobby_names_by_puuid.get(p).cloned())
                })
        };

        let body = if is_joined {
            if is_self {
                "Te uniste a la sala".to_string()
            } else if let Some(ref name) = resolved_name {
                format!("{name} se unió a la sala")
            } else {
                "Un compañero se unió a la sala".to_string()
            }
        } else if is_left {
            if is_self {
                "Saliste de la sala".to_string()
            } else if let Some(ref name) = resolved_name {
                format!("{name} salió de la sala")
            } else {
                "Un compañero salió de la sala".to_string()
            }
        } else {
            raw_body.to_string()
        };

        let author = if is_system {
            "Sistema".to_string()
        } else if is_self {
            "Tú".to_string()
        } else if anonymize {
            let alias_key = if from_summoner_id > 0 {
                format!("id:{from_summoner_id}")
            } else if let Some(ref p) = from_puuid {
                format!("p:{p}")
            } else {
                "unknown".to_string()
            };
            alias_map
                .entry(alias_key)
                .or_insert_with(|| {
                    let label = format!("Compañero {next_alias}");
                    next_alias += 1;
                    label
                })
                .clone()
        } else {
            resolved_name.unwrap_or_else(|| "Compañero".to_string())
        };

        let id = m
            .get("id")
            .and_then(Value::as_str)
            .map(String::from)
            .unwrap_or_else(|| format!("{from_summoner_id}-{}", items.len()));
        let timestamp = m
            .get("timestamp")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();

        items.push(ChatMessageItem {
            id,
            author,
            body,
            is_self: !is_system && is_self,
            is_system,
            timestamp,
        });
    }

    if items.len() > 30 {
        items.split_off(items.len() - 30)
    } else {
        items
    }
}

/// Filtra `/lol-game-queues/v1/queues` devolviendo únicamente colas PvP visibles y disponibles
/// de League of Legends (excluye TFT y tutoriales), priorizando las colas principales.
pub fn parse_lol_queues(raw: &Value) -> Vec<QueueOption> {
    let Some(arr) = raw.as_array() else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for q in arr {
        let available = q
            .get("queueAvailability")
            .and_then(Value::as_str)
            .map(|s| s.eq_ignore_ascii_case("Available"))
            .unwrap_or(false);
        let visible = q.get("isVisible").and_then(Value::as_bool).unwrap_or(false);
        let is_pvp = q
            .get("category")
            .and_then(Value::as_str)
            .map(|s| s.eq_ignore_ascii_case("PvP"))
            .unwrap_or(false);
        let game_mode = q
            .get("gameMode")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();

        if !available
            || !visible
            || !is_pvp
            || game_mode.eq_ignore_ascii_case("TFT")
            || game_mode.to_ascii_uppercase().starts_with("TUTORIAL")
        {
            continue;
        }

        let Some(id) = q.get("id").and_then(Value::as_i64) else {
            continue;
        };
        let name = q
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        if name.is_empty() {
            continue;
        }
        let short_name = q
            .get("shortName")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&name)
            .to_string();

        out.push(QueueOption {
            id,
            name,
            short_name,
            game_mode,
            is_ranked: q.get("isRanked").and_then(Value::as_bool).unwrap_or(false),
            max_party_size: q
                .get("maximumParticipantListSize")
                .and_then(Value::as_u64)
                .unwrap_or(5) as u32,
        });
    }

    out.sort_by_key(|q| (queue_sort_rank(q.id), q.id));
    out
}

fn queue_sort_rank(queue_id: i64) -> u8 {
    match queue_id {
        480 => 0, // Partida Casual (Swiftplay)
        400 => 1, // Normal Draft
        420 => 2, // Solo/Dúo
        440 => 3, // Flexible
        450 => 4, // ARAM
        _ => 10,
    }
}

/// Indica si el estado de una invitación recibida representa una invitación activa.
pub fn is_active_invitation_state(state: &str) -> bool {
    state.eq_ignore_ascii_case("Pending") || state.eq_ignore_ascii_case("Requested")
}

/// Construye mapas internos `(summoner_id -> display_name, puuid -> display_name)` desde
/// `/lol-chat/v1/friends` para resolver el remitente de invitaciones sin exponer PUUIDs.
pub fn parse_friend_name_maps(raw: &Value) -> (HashMap<i64, String>, HashMap<String, String>) {
    build_friend_name_maps(raw, true)
}

/// Igual que `parse_friend_name_maps`, pero conservando nombres cortos (`gameName` sin `#tag`)
/// y `puuid` normalizado en minúsculas para mostrar integrantes del Lobby y mensajes de chat.
pub fn parse_friend_short_name_maps(
    raw: &Value,
) -> (HashMap<i64, String>, HashMap<String, String>) {
    build_friend_name_maps(raw, false)
}

fn build_friend_name_maps(
    raw: &Value,
    include_tag: bool,
) -> (HashMap<i64, String>, HashMap<String, String>) {
    let mut by_id = HashMap::new();
    let mut by_puuid = HashMap::new();
    let Some(arr) = raw.as_array() else {
        return (by_id, by_puuid);
    };

    for f in arr {
        let game_name = f
            .get("gameName")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .or_else(|| f.get("name").and_then(Value::as_str))
            .unwrap_or_default()
            .trim();
        if game_name.is_empty() {
            continue;
        }
        let game_tag = f
            .get("gameTag")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim();
        let display = if include_tag && !game_tag.is_empty() {
            format!("{game_name}#{game_tag}")
        } else {
            game_name.to_string()
        };

        if let Some(id) = f.get("summonerId").and_then(Value::as_i64) {
            if id > 0 {
                by_id.insert(id, display.clone());
            }
        }
        if let Some(puuid) = f.get("puuid").and_then(Value::as_str) {
            let trimmed = puuid.trim();
            if !trimmed.is_empty() {
                let key = if include_tag {
                    trimmed.to_string()
                } else {
                    trimmed.to_ascii_lowercase()
                };
                by_puuid.insert(key, display);
            }
        }
    }

    (by_id, by_puuid)
}

fn fallback_queue_name(queue_id: i64, game_mode: &str, queues: &[QueueOption]) -> String {
    if let Some(q) = queues.iter().find(|q| q.id == queue_id) {
        return q.name.clone();
    }
    match queue_id {
        400 => "Normal Reclutamiento".to_string(),
        420 => "Clasificatoria Solo/Dúo".to_string(),
        440 => "Clasificatoria Flexible".to_string(),
        450 => "ARAM".to_string(),
        480 => "Partida Casual".to_string(),
        1700 | 1750 => "Arena".to_string(),
        2400 => "ARAM: Caos".to_string(),
        _ => {
            if !game_mode.trim().is_empty() {
                game_mode.trim().to_string()
            } else if queue_id > 0 {
                format!("Cola #{queue_id}")
            } else {
                "Partida de LoL".to_string()
            }
        }
    }
}

/// Normaliza `/lol-lobby/v2/received-invitations`, conservando invitaciones activas
/// (`Pending` o `Requested`) y descartando auto-invitaciones.
pub fn parse_received_invitations(
    raw: &Value,
    queues: &[QueueOption],
    names_by_id: &HashMap<i64, String>,
    names_by_puuid: &HashMap<String, String>,
) -> Vec<ReceivedInvitation> {
    let Some(arr) = raw.as_array() else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for inv in arr {
        if inv
            .get("isSelfInvite")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            continue;
        }
        let state = inv
            .get("state")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        if !is_active_invitation_state(&state) {
            continue;
        }

        let Some(invitation_id) = inv
            .get("invitationId")
            .or_else(|| inv.get("id"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
        else {
            continue;
        };
        let from_summoner_id = inv
            .get("fromSummonerId")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let from_puuid = inv
            .get("fromPuuid")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or_default();
        let from_name = inv
            .get("fromSummonerName")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| names_by_id.get(&from_summoner_id).cloned())
            .or_else(|| {
                if from_puuid.is_empty() {
                    None
                } else {
                    names_by_puuid.get(from_puuid).cloned()
                }
            })
            .unwrap_or_else(|| "Amigo".to_string());
        let queue_id = inv
            .pointer("/gameConfig/queueId")
            .and_then(Value::as_i64)
            .unwrap_or(-1);
        let game_mode = inv
            .pointer("/gameConfig/gameMode")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let queue_name = fallback_queue_name(queue_id, &game_mode, queues);
        let can_accept = inv
            .get("canAcceptInvitation")
            .and_then(Value::as_bool)
            .unwrap_or(true);

        out.push(ReceivedInvitation {
            invitation_id,
            from_summoner_id,
            from_name,
            queue_id,
            queue_name,
            game_mode,
            state,
            can_accept,
        });
    }

    out
}

/// Fallback: extrae invitaciones activas de `/lol-lobby/v1/parties/player`
/// cuando el servicio moderno de Parties lista una invitación con `role: "INVITED"`.
pub fn parse_party_invitations(
    raw: &Value,
    queues: &[QueueOption],
    names_by_id: &HashMap<i64, String>,
    names_by_puuid: &HashMap<String, String>,
) -> Vec<ReceivedInvitation> {
    let current_party_id = raw
        .pointer("/currentParty/partyId")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default();

    let Some(parties) = raw.get("parties").and_then(Value::as_array) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for entry in parties {
        let role = entry
            .get("role")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !role.eq_ignore_ascii_case("INVITED") {
            continue;
        }
        let party_id = entry
            .get("partyId")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or_default();
        if party_id.is_empty() || (!current_party_id.is_empty() && party_id == current_party_id) {
            continue;
        }
        let invite_context = entry
            .get("inviteContext")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or_default();
        if !invite_context.is_empty() && !invite_context.eq_ignore_ascii_case("LOL") {
            continue;
        }

        let from_summoner_id = entry
            .get("invitedBySummonerId")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let from_puuid = entry
            .get("invitedByPuuid")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or_default();
        let from_name = names_by_id
            .get(&from_summoner_id)
            .cloned()
            .or_else(|| {
                if from_puuid.is_empty() {
                    None
                } else {
                    names_by_puuid.get(from_puuid).cloned()
                }
            })
            .unwrap_or_else(|| "Amigo".to_string());

        let queue_id = entry
            .pointer("/gameMode/queueId")
            .and_then(Value::as_i64)
            .unwrap_or(-1);
        let game_mode = entry
            .pointer("/gameMode/gameType")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let queue_name = fallback_queue_name(queue_id, &game_mode, queues);

        out.push(ReceivedInvitation {
            invitation_id: format!("party:{party_id}"),
            from_summoner_id,
            from_name,
            queue_id,
            queue_name,
            game_mode,
            state: "Pending".to_string(),
            can_accept: true,
        });
    }

    out
}

/// Normaliza `/lol-chat/v1/friends` para el selector de invitaciones del lobby.
/// Prioriza amigos disponibles en LoL -> ausentes/en partida en LoL -> otros conectados -> desconectados.
pub fn parse_friends_list(raw: &Value) -> Vec<FriendSummary> {
    let Some(arr) = raw.as_array() else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for f in arr {
        let summoner_id = f.get("summonerId").and_then(Value::as_i64).unwrap_or(0);
        if summoner_id <= 0 {
            continue;
        }
        let game_name = f
            .get("gameName")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .or_else(|| f.get("name").and_then(Value::as_str))
            .unwrap_or_default()
            .to_string();
        if game_name.is_empty() {
            continue;
        }
        let game_tag = f
            .get("gameTag")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let availability = f
            .get("availability")
            .and_then(Value::as_str)
            .unwrap_or("offline")
            .to_ascii_lowercase();
        let product = f
            .get("product")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();

        let is_offline = availability == "offline";
        let is_online_lol = !is_offline && product == "league_of_legends";

        out.push(FriendSummary {
            summoner_id,
            game_name,
            game_tag,
            availability,
            product,
            is_online_lol,
            is_offline,
        });
    }

    out.sort_by_key(|f| {
        let rank = if f.is_online_lol && f.availability == "chat" {
            0u8
        } else if f.is_online_lol {
            1u8
        } else if !f.is_offline {
            2u8
        } else {
            3u8
        };
        (rank, f.game_name.to_lowercase(), f.game_tag.to_lowercase())
    });
    out
}

pub fn parse_swiftplay_slots(raw: &Value) -> Option<Vec<SwiftplaySlot>> {
    let arr = raw.as_array()?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        if let Ok(slot) = serde_json::from_value::<SwiftplaySlot>(item.clone()) {
            out.push(slot);
        }
    }
    Some(out)
}

/// Normaliza `/lol-matchmaking/v1/ready-check` a `ReadyCheckState`.
pub fn parse_ready_check_state(raw: &Value, now_ms: u64) -> Option<ReadyCheckState> {
    let state = raw.get("state").and_then(Value::as_str)?.to_string();
    if state.eq_ignore_ascii_case("Invalid") {
        return None;
    }

    let player_response = raw
        .get("playerResponse")
        .and_then(Value::as_str)
        .unwrap_or("None")
        .to_string();
    let timer_secs = raw.get("timer").and_then(Value::as_f64).unwrap_or(0.0);
    let ends_at_ms = now_ms.saturating_add((timer_secs.max(0.0) * 1000.0) as u64);
    let dodge_warning = raw
        .get("dodgeWarning")
        .and_then(Value::as_str)
        .unwrap_or("None")
        .to_string();

    Some(ReadyCheckState {
        state,
        player_response,
        timer_secs,
        ends_at_ms,
        dodge_warning,
    })
}

/// Normaliza `/lol-champ-select/v1/session` eliminando **todo** identificador personal
/// para respetar la política de anonimato en Ranked de Riot Games.
pub fn parse_champ_select_state(
    raw: &Value,
    now_ms: u64,
    meta: ChampSelectMeta,
) -> ChampSelectState {
    let local_cell_id = raw
        .get("localPlayerCellId")
        .and_then(Value::as_i64)
        .unwrap_or(-1);
    let is_custom_game = raw
        .get("isCustomGame")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let session_queue_id = raw.get("queueId").and_then(Value::as_i64).unwrap_or(-1);
    let allow_duplicate_picks = raw
        .get("allowDuplicatePicks")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let bench_enabled = raw
        .get("benchEnabled")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let bench_champion_ids = raw
        .get("benchChampions")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.get("championId").and_then(Value::as_i64))
                .filter(|id| *id > 0)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let timer = raw.get("timer");
    let phase = timer
        .and_then(|t| t.get("phase"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let time_left_ms = timer
        .and_then(|t| t.get("adjustedTimeLeftInPhase"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let ends_at_ms = timer
        .and_then(|t| t.get("internalNowInEpochMs"))
        .and_then(Value::as_u64)
        .map(|epoch| epoch.saturating_add(time_left_ms.max(0) as u64))
        .unwrap_or_else(|| now_ms.saturating_add(time_left_ms.max(0) as u64));

    let my_team = parse_cs_team(raw.get("myTeam"), local_cell_id);
    let their_team = parse_cs_team(raw.get("theirTeam"), -9999);

    let is_arena = meta.is_arena_hint
        || is_arena_mode("", session_queue_id)
        || (their_team.len() > 5 && my_team.len() <= 3);
    let bravery_champion_id = if is_arena {
        meta.bravery_champion_id.or(Some(-3))
    } else {
        meta.bravery_champion_id
    };

    let actions = raw
        .get("actions")
        .and_then(Value::as_array)
        .map(|groups| {
            let mut out = Vec::new();
            for (turn_index, group) in groups.iter().enumerate() {
                if let Some(items) = group.as_array() {
                    for action in items {
                        if let Some(parsed) = parse_cs_action(action, turn_index) {
                            out.push(parsed);
                        }
                    }
                }
            }
            out
        })
        .unwrap_or_default();

    let bans = ChampSelectBans {
        my_team_bans: parse_i64_array(raw.pointer("/bans/myTeamBans")),
        their_team_bans: parse_i64_array(raw.pointer("/bans/theirTeamBans")),
    };

    let mut swaps = Vec::new();
    swaps.extend(parse_swap_list(raw.get("pickOrderSwaps"), SwapKind::PickOrder));
    swaps.extend(parse_swap_list(raw.get("positionSwaps"), SwapKind::Position));
    swaps.extend(parse_swap_list(
        raw.get("championSwaps").or_else(|| raw.get("trades")),
        SwapKind::Champion,
    ));

    ChampSelectState {
        local_cell_id,
        is_custom_game,
        is_aram: bench_enabled,
        is_arena,
        allow_duplicate_picks,
        bench_enabled,
        rerolls_remaining: meta.rerolls_remaining,
        bench_champion_ids,
        crowd_favorite_champion_ids: meta.crowd_favorite_champion_ids,
        bravery_champion_id,
        phase,
        ends_at_ms,
        time_left_ms,
        my_team,
        their_team,
        actions,
        bans,
        swaps,
        pickable_champion_ids: meta.pickable_champion_ids,
        bannable_champion_ids: meta.bannable_champion_ids,
    }
}

fn parse_swap_list(val: Option<&Value>, kind: SwapKind) -> Vec<ChampSelectSwap> {
    let Some(arr) = val.and_then(Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| {
            let id = item.get("id").and_then(Value::as_i64)?;
            if id <= 0 {
                return None;
            }
            let cell_id = item.get("cellId").and_then(Value::as_i64).unwrap_or(-1);
            let state = item
                .get("state")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_uppercase())
                .filter(|s| !s.is_empty())?;
            Some(ChampSelectSwap {
                id,
                cell_id,
                kind,
                state,
            })
        })
        .collect()
}

fn parse_cs_team(team: Option<&Value>, local_cell_id: i64) -> Vec<ChampSelectPlayer> {
    let Some(arr) = team.and_then(Value::as_array) else {
        return Vec::new();
    };

    arr.iter()
        .enumerate()
        .map(|(idx, p)| {
            let cell_id = p.get("cellId").and_then(Value::as_i64).unwrap_or(-1);
            let team_id = p
                .get("team")
                .or_else(|| p.get("subteamId"))
                .and_then(Value::as_i64)
                .unwrap_or(0) as i32;
            ChampSelectPlayer {
                cell_id,
                slot_index: idx + 1,
                team_id,
                assigned_position: p
                    .get("assignedPosition")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                champion_id: p.get("championId").and_then(Value::as_i64).unwrap_or(0),
                champion_pick_intent: p
                    .get("championPickIntent")
                    .and_then(Value::as_i64)
                    .unwrap_or(0),
                selected_skin_id: p
                    .get("selectedSkinId")
                    .and_then(Value::as_i64)
                    .unwrap_or(0),
                spell1_id: p.get("spell1Id").and_then(Value::as_i64).unwrap_or(0),
                spell2_id: p.get("spell2Id").and_then(Value::as_i64).unwrap_or(0),
                is_local_player: cell_id == local_cell_id,
            }
        })
        .collect()
}

fn parse_cs_action(raw: &Value, turn_index: usize) -> Option<ChampSelectAction> {
    Some(ChampSelectAction {
        id: raw.get("id").and_then(Value::as_i64)?,
        turn_index,
        actor_cell_id: raw.get("actorCellId").and_then(Value::as_i64).unwrap_or(-1),
        action_type: raw
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        champion_id: raw.get("championId").and_then(Value::as_i64).unwrap_or(0),
        completed: raw
            .get("completed")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        is_in_progress: raw
            .get("isInProgress")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        is_ally_action: raw
            .get("isAllyAction")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

fn parse_i64_array(val: Option<&Value>) -> Vec<i64> {
    val.and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_i64)
                .filter(|id| *id > 0)
                .collect()
        })
        .unwrap_or_default()
}

/// Normaliza `/lol-perks/v1/pages` y `/lol-perks/v1/currentpage`.
pub fn parse_runes_state(pages_raw: Option<&Value>, current_raw: Option<&Value>) -> RunesState {
    let current_page_id = current_raw
        .and_then(|c| c.get("id"))
        .and_then(Value::as_i64);

    let pages = pages_raw
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|p| {
                    Some(RunePageSummary {
                        id: p.get("id").and_then(Value::as_i64)?,
                        name: p
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("Sin nombre")
                            .to_string(),
                        primary_style_id: p
                            .get("primaryStyleId")
                            .and_then(Value::as_i64)
                            .unwrap_or(0),
                        sub_style_id: p.get("subStyleId").and_then(Value::as_i64).unwrap_or(0),
                        selected_perk_ids: parse_i64_array(p.get("selectedPerkIds")),
                        is_editable: p
                            .get("isEditable")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                        is_valid: p.get("isValid").and_then(Value::as_bool).unwrap_or(true),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    RunesState {
        current_page_id,
        pages,
    }
}

/// Normaliza `/lol-perks/v1/recommended-pages/champion/{id}/position/{pos}/map/{mapId}`.
pub fn parse_recommended_pages(raw: &Value) -> Vec<RecommendedRunePage> {
    let Some(arr) = raw.as_array() else {
        return Vec::new();
    };

    arr.iter()
        .filter_map(|item| {
            let primary_style_id = item
                .get("primaryPerkStyleId")
                .or_else(|| item.get("primaryStyleId"))
                .and_then(Value::as_i64)?;
            let sub_style_id = item
                .get("secondaryPerkStyleId")
                .or_else(|| item.get("subStyleId"))
                .and_then(Value::as_i64)?;
            if primary_style_id <= 0 || sub_style_id <= 0 {
                return None;
            }

            let selected_perk_ids = if let Some(perks) = item.get("perks").and_then(Value::as_array)
            {
                perks
                    .iter()
                    .filter_map(|p| p.get("id").and_then(Value::as_i64).or_else(|| p.as_i64()))
                    .filter(|id| *id > 0)
                    .collect::<Vec<_>>()
            } else {
                parse_i64_array(item.get("selectedPerkIds"))
            };
            if selected_perk_ids.len() != 9 {
                return None;
            }

            let title = item
                .get("title")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .or_else(|| item.get("recommendationId").and_then(Value::as_str))
                .unwrap_or("Recomendada")
                .to_string();

            let position = item
                .get("position")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();

            let summoner_spell_ids = if let Some(ids) = item.get("summonerSpellIds") {
                parse_i64_array(Some(ids))
            } else if let Some(summs) = item.get("summoners").and_then(Value::as_array) {
                summs
                    .iter()
                    .filter_map(|s| s.get("id").and_then(Value::as_i64).or_else(|| s.as_i64()))
                    .filter(|id| *id > 0)
                    .collect()
            } else if let Some(obj) = item.get("summoners").and_then(Value::as_object) {
                let mut out = Vec::new();
                for k in ["firstSpellId", "secondSpellId", "spell1Id", "spell2Id"] {
                    if let Some(id) = obj.get(k).and_then(Value::as_i64) {
                        if id > 0 && !out.contains(&id) {
                            out.push(id);
                        }
                    }
                }
                out
            } else {
                let mut out = Vec::new();
                for k in ["primarySummonerSpellId", "secondarySummonerSpellId"] {
                    if let Some(id) = item.get(k).and_then(Value::as_i64) {
                        if id > 0 {
                            out.push(id);
                        }
                    }
                }
                out
            };

            Some(RecommendedRunePage {
                title,
                position,
                primary_style_id,
                sub_style_id,
                selected_perk_ids,
                summoner_spell_ids,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn champ_select_filters_out_all_personal_identifiers_for_riot_integrity() {
        let raw_session = json!({
            "localPlayerCellId": 2,
            "isCustomGame": false,
            "benchEnabled": false,
            "timer": {
                "phase": "BAN_PICK",
                "adjustedTimeLeftInPhase": 25000,
                "internalNowInEpochMs": 1_700_000_000_000u64
            },
            "myTeam": [
                {
                    "cellId": 1,
                    "assignedPosition": "top",
                    "championId": 0,
                    "championPickIntent": 86,
                    "spell1Id": 4,
                    "spell2Id": 12,
                    "summonerId": 999888777,
                    "puuid": "secret-puuid-ally-1",
                    "obfuscatedPuuid": "obf-puuid-1",
                    "obfuscatedSummonerId": 111222333,
                    "gameName": "HiddenAlly",
                    "tagLine": "LAS",
                    "summonerName": "HiddenAlly#LAS",
                    "displayName": "HiddenAlly"
                },
                {
                    "cellId": 2,
                    "assignedPosition": "jungle",
                    "championId": 203,
                    "championPickIntent": 0,
                    "spell1Id": 4,
                    "spell2Id": 11,
                    "summonerId": 555666777,
                    "puuid": "secret-puuid-self"
                }
            ],
            "theirTeam": [
                {
                    "cellId": 6,
                    "assignedPosition": "middle",
                    "championId": 103,
                    "championPickIntent": 0,
                    "spell1Id": 4,
                    "spell2Id": 14,
                    "puuid": "enemy-puuid-secret"
                }
            ],
            "actions": [
                [
                    {
                        "id": 10,
                        "actorCellId": 2,
                        "type": "pick",
                        "championId": 203,
                        "completed": false,
                        "isInProgress": true,
                        "isAllyAction": true
                    }
                ]
            ],
            "bans": {
                "myTeamBans": [157, 0],
                "theirTeamBans": [55]
            }
        });

        let state = parse_champ_select_state(
            &raw_session,
            1_700_000_000_000,
            ChampSelectMeta {
                pickable_champion_ids: vec![203],
                bannable_champion_ids: vec![157],
                ..Default::default()
            },
        );
        let serialized = serde_json::to_string(&state).unwrap();

        for forbidden in [
            "summonerId",
            "puuid",
            "obfuscatedPuuid",
            "obfuscatedSummonerId",
            "gameName",
            "tagLine",
            "summonerName",
            "displayName",
            "999888777",
            "secret-puuid-ally-1",
            "obf-puuid-1",
            "HiddenAlly",
            "enemy-puuid-secret",
        ] {
            assert!(
                !serialized.contains(forbidden),
                "dato prohibido filtrado en ChampSelectState: {forbidden}"
            );
        }

        assert_eq!(state.my_team.len(), 2);
        assert_eq!(state.my_team[0].slot_index, 1);
        assert!(!state.my_team[0].is_local_player);
        assert!(state.my_team[1].is_local_player);
        assert_eq!(state.bans.my_team_bans, vec![157]);
        assert_eq!(state.bans.their_team_bans, vec![55]);
    }

    #[test]
    fn parses_real_captured_swiftplay_player_slots_sample() {
        let sample = include_str!("../../../docs/lcu-contracts/swiftplay-player-slots.sample.json");
        let parsed: Value = serde_json::from_str(sample).unwrap();

        let lobby_raw = json!({
            "canStartActivity": true,
            "gameConfig": {
                "queueId": parsed["queueId"],
                "gameMode": parsed["gameMode"]
            },
            "localMember": {
                "isLeader": true,
                "firstPositionPreference": "",
                "secondPositionPreference": "",
                "playerSlots": parsed["playerSlots"]
            },
            "members": [
                { "ready": true }
            ]
        });

        let lobby = parse_lobby_state(&lobby_raw, None);
        assert!(lobby.is_swiftplay);
        assert_eq!(lobby.queue_id, 480);
        assert_eq!(lobby.member_count, 1);
        assert_eq!(lobby.ready_member_count, 1);
        assert_eq!(lobby.swiftplay_slots.len(), 2);
        assert_eq!(lobby.swiftplay_slots[0].position_preference, "MIDDLE");
        assert_eq!(lobby.swiftplay_slots[1].position_preference, "BOTTOM");
        assert_eq!(
            lobby.swiftplay_slots[0].perks,
            r#"{"perkIds":[],"perkStyle":-1,"perkSubStyle":-1}"#
        );
    }

    #[test]
    fn parses_draft_lobby_position_preferences() {
        let lobby_raw = json!({
            "canStartActivity": true,
            "gameConfig": { "queueId": 420, "gameMode": "CLASSIC" },
            "localMember": {
                "isLeader": true,
                "firstPositionPreference": "JUNGLE",
                "secondPositionPreference": "MIDDLE"
            },
            "members": [{ "ready": true }, { "ready": false }]
        });

        let lobby = parse_lobby_state(&lobby_raw, None);
        assert!(!lobby.is_swiftplay);
        assert_eq!(lobby.queue_id, 420);
        assert_eq!(lobby.first_position, "JUNGLE");
        assert_eq!(lobby.second_position, "MIDDLE");
        assert_eq!(lobby.member_count, 2);
        assert_eq!(lobby.ready_member_count, 1);
    }

    #[test]
    fn parses_lol_queues_excluding_tft_tutorial_and_hidden() {
        let raw = json!([
            { "id": 1090, "name": "TFT Normal", "gameMode": "TFT", "category": "PvP", "queueAvailability": "Available", "isVisible": true },
            { "id": 2000, "name": "Tutorial", "gameMode": "TUTORIAL_MODULE_1", "category": "PvP", "queueAvailability": "Available", "isVisible": true },
            { "id": 4700, "name": "Hidden", "gameMode": "CLASSIC", "category": "PvP", "queueAvailability": "Available", "isVisible": false },
            { "id": 450, "name": "ARAM", "shortName": "ARAM", "gameMode": "ARAM", "category": "PvP", "queueAvailability": "Available", "isVisible": true, "isRanked": false, "maximumParticipantListSize": 5 },
            { "id": 480, "name": "Partida Casual", "shortName": "Partida Casual", "gameMode": "SWIFTPLAY", "category": "PvP", "queueAvailability": "Available", "isVisible": true, "isRanked": false, "maximumParticipantListSize": 5 },
            { "id": 420, "name": "Clasificatoria Solo/Dúo", "shortName": "Solo/Dúo", "gameMode": "CLASSIC", "category": "PvP", "queueAvailability": "Available", "isVisible": true, "isRanked": true, "maximumParticipantListSize": 2 },
            { "id": 2400, "name": "ARAM: Caos", "shortName": "ARAM: Caos", "gameMode": "KIWI", "category": "PvP", "queueAvailability": "Available", "isVisible": true, "isRanked": false, "maximumParticipantListSize": 5 }
        ]);

        let parsed = parse_lol_queues(&raw);
        let ids: Vec<i64> = parsed.iter().map(|q| q.id).collect();
        assert_eq!(ids, vec![480, 420, 450, 2400]);
    }

    #[test]
    fn sorts_friends_prioritizing_online_lol_and_parses_pending_invitations() {
        let friends_raw = json!([
            { "summonerId": 1, "gameName": "Zeta", "gameTag": "LAS", "availability": "offline", "product": "" },
            { "summonerId": 2, "gameName": "Beta", "gameTag": "LAS", "availability": "dnd", "product": "league_of_legends" },
            { "summonerId": 3, "gameName": "Alpha", "gameTag": "LAS", "availability": "chat", "product": "league_of_legends" },
            { "summonerId": 4, "gameName": "Gamma", "gameTag": "LAS", "availability": "mobile", "product": "riot_mobile" }
        ]);

        let friends = parse_friends_list(&friends_raw);
        let ids: Vec<i64> = friends.iter().map(|f| f.summoner_id).collect();
        assert_eq!(ids, vec![3, 2, 4, 1]);
        assert!(friends[0].is_online_lol);
        assert!(friends[3].is_offline);

        let (by_id, by_puuid) = parse_friend_name_maps(&friends_raw);
        let queues = vec![QueueOption {
            id: 420,
            name: "Clasificatoria Solo/Dúo".to_string(),
            short_name: "Solo/Dúo".to_string(),
            game_mode: "CLASSIC".to_string(),
            is_ranked: true,
            max_party_size: 2,
        }];
        let inv_raw = json!([
            {
                "invitationId": "inv-1",
                "fromSummonerId": 3,
                "state": "Pending",
                "canAcceptInvitation": true,
                "gameConfig": { "queueId": 420, "gameMode": "CLASSIC" }
            },
            {
                "invitationId": "inv-2",
                "fromSummonerId": 1,
                "state": "Accepted",
                "gameConfig": { "queueId": 420, "gameMode": "CLASSIC" }
            }
        ]);

        let invs = parse_received_invitations(&inv_raw, &queues, &by_id, &by_puuid);
        assert_eq!(invs.len(), 1);
        assert_eq!(invs[0].from_name, "Alpha#LAS");
        assert_eq!(invs[0].queue_name, "Clasificatoria Solo/Dúo");
    }

    #[test]
    fn parses_requested_invites_id_fallback_puuid_names_and_skips_self() {
        let friends_raw = json!([
            { "summonerId": 0, "puuid": "puuid-amigo", "gameName": "KindredFan", "gameTag": "LAS", "availability": "chat", "product": "league_of_legends" }
        ]);
        let (by_id, by_puuid) = parse_friend_name_maps(&friends_raw);
        let inv_raw = json!([
            {
                "id": "inv-req-1",
                "fromSummonerId": 0,
                "fromPuuid": "puuid-amigo",
                "fromSummonerName": "",
                "state": "Requested",
                "isSelfInvite": false,
                "canAcceptInvitation": true,
                "gameConfig": { "queueId": 1750, "gameMode": "CHERRY" }
            },
            {
                "invitationId": "inv-self",
                "fromSummonerId": 99,
                "state": "Pending",
                "isSelfInvite": true,
                "gameConfig": { "queueId": 420, "gameMode": "CLASSIC" }
            }
        ]);

        let invs = parse_received_invitations(&inv_raw, &[], &by_id, &by_puuid);
        assert_eq!(invs.len(), 1);
        assert_eq!(invs[0].invitation_id, "inv-req-1");
        assert_eq!(invs[0].from_name, "KindredFan#LAS");
        assert_eq!(invs[0].queue_name, "Arena");
        assert_eq!(invs[0].state, "Requested");
    }

    #[test]
    fn parses_party_invitations_and_excludes_current_or_non_invited_parties() {
        let mut by_id = HashMap::new();
        by_id.insert(42, "DuoPartner#LAS".to_string());
        let mut by_puuid = HashMap::new();
        by_puuid.insert("puuid-leader".to_string(), "Leader#LAS".to_string());

        let raw = json!({
            "currentParty": { "partyId": "party-current" },
            "parties": [
                {
                    "partyId": "party-current",
                    "role": "LEADER",
                    "inviteContext": "LOL"
                },
                {
                    "partyId": "party-self-dup",
                    "role": "INVITED",
                    "inviteContext": "LOL"
                },
                {
                    "partyId": "party-valid-1",
                    "role": "INVITED",
                    "inviteContext": "LOL",
                    "invitedBySummonerId": 42,
                    "invitedByPuuid": "puuid-other",
                    "gameMode": { "queueId": 450, "gameType": "ARAM" }
                },
                {
                    "partyId": "party-valid-2",
                    "role": "INVITED",
                    "inviteContext": "",
                    "invitedBySummonerId": 0,
                    "invitedByPuuid": "puuid-leader",
                    "gameMode": { "queueId": -1, "gameType": "" }
                },
                {
                    "partyId": "party-tft",
                    "role": "INVITED",
                    "inviteContext": "TFT"
                }
            ]
        });

        let mut filtered = raw.clone();
        filtered["parties"].as_array_mut().unwrap().retain(|p| p["partyId"] != "party-self-dup");

        let invs = parse_party_invitations(&filtered, &[], &by_id, &by_puuid);
        assert_eq!(invs.len(), 2);
        assert_eq!(invs[0].invitation_id, "party:party-valid-1");
        assert_eq!(invs[0].from_name, "DuoPartner#LAS");
        assert_eq!(invs[0].queue_name, "ARAM");
        assert_eq!(invs[1].invitation_id, "party:party-valid-2");
        assert_eq!(invs[1].from_name, "Leader#LAS");
        assert_eq!(invs[1].queue_name, "Partida de LoL");

        // También confirma que si currentParty coincide con el partyId aunque tenga role INVITED se ignora.
        let mut same = raw;
        same["currentParty"]["partyId"] = json!("party-self-dup");
        let invs_same = parse_party_invitations(&same, &[], &by_id, &by_puuid);
        assert!(!invs_same.iter().any(|i| i.invitation_id == "party:party-self-dup"));
    }

    #[test]
    fn parses_pick_order_position_and_champion_swaps() {
        let raw_session = json!({
            "localPlayerCellId": 2,
            "myTeam": [],
            "theirTeam": [],
            "actions": [],
            "pickOrderSwaps": [
                { "id": 1, "cellId": 0, "state": "RECEIVED" },
                { "id": 2, "cellId": 3, "state": "AVAILABLE" }
            ],
            "positionSwaps": [
                { "id": 5, "cellId": 1, "state": "SENT" }
            ],
            "championSwaps": [
                { "id": 9, "cellId": 4, "state": "available" },
                { "id": -1, "cellId": 4, "state": "INVALID" }
            ]
        });

        let state = parse_champ_select_state(&raw_session, 1_000, ChampSelectMeta::default());
        assert_eq!(state.swaps.len(), 4);
        assert_eq!(state.swaps[0].kind, SwapKind::PickOrder);
        assert_eq!(state.swaps[0].state, "RECEIVED");
        assert_eq!(state.swaps[1].kind, SwapKind::PickOrder);
        assert_eq!(state.swaps[1].state, "AVAILABLE");
        assert_eq!(state.swaps[2].kind, SwapKind::Position);
        assert_eq!(state.swaps[2].state, "SENT");
        assert_eq!(state.swaps[3].kind, SwapKind::Champion);
        assert_eq!(state.swaps[3].state, "AVAILABLE");
    }

    #[test]
    fn parses_recommended_rune_pages_and_selected_perk_ids() {
        let pages_raw = json!([
            {
                "id": 100,
                "name": "Kindred Jungla",
                "primaryStyleId": 8000,
                "subStyleId": 8100,
                "selectedPerkIds": [8005, 9111, 9104, 8299, 8143, 8106, 5005, 5008, 5001],
                "isEditable": true,
                "isValid": true
            }
        ]);
        let runes = parse_runes_state(Some(&pages_raw), Some(&json!({ "id": 100 })));
        assert_eq!(runes.pages[0].selected_perk_ids.len(), 9);

        let rec_raw = json!([
            {
                "title": "Precisión · Estrategia ofensiva",
                "position": "JUNGLE",
                "primaryPerkStyleId": 8000,
                "secondaryPerkStyleId": 8100,
                "perks": [
                    { "id": 8005 }, { "id": 9111 }, { "id": 9104 }, { "id": 8299 },
                    { "id": 8143 }, { "id": 8106 }, { "id": 5005 }, { "id": 5008 }, { "id": 5001 }
                ],
                "summonerSpellIds": [4, 11]
            },
            {
                "title": "Incompleta",
                "primaryPerkStyleId": 8000,
                "secondaryPerkStyleId": 8100,
                "perks": [{ "id": 8005 }]
            }
        ]);

        let recs = parse_recommended_pages(&rec_raw);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].primary_style_id, 8000);
        assert_eq!(recs[0].sub_style_id, 8100);
        assert_eq!(recs[0].selected_perk_ids.len(), 9);
        assert_eq!(recs[0].summoner_spell_ids, vec![4, 11]);
    }

    #[test]
    fn parses_queue_penalties_skins_and_anonymized_chat() {
        let search_raw = json!({
            "lowPriorityData": {
                "penaltyTimeRemaining": 185.0,
                "penalizedSummonerIds": [42, 99],
                "reason": "QUEUE_DODGER"
            },
            "errors": [
                {
                    "errorType": "QUEUE_DODGER",
                    "penaltyTimeRemaining": 60.0,
                    "penalizedSummonerId": 99
                }
            ]
        });
        let penalties = parse_queue_penalties(&search_raw, Some(42), 1_000);
        assert_eq!(penalties.len(), 2);
        assert_eq!(penalties[0].kind, "lowPriority");
        assert!(penalties[0].affects_local_player);
        assert_eq!(penalties[0].affected_count, 2);
        assert_eq!(penalties[1].kind, "dodge");
        assert!(!penalties[1].affects_local_player);

        let skins_raw = json!([
            {
                "id": 203000,
                "championId": 203,
                "name": "Kindred",
                "isBase": true,
                "unlocked": true,
                "childSkins": []
            },
            {
                "id": 203001,
                "championId": 203,
                "name": "Kindred Fuego Sombrío",
                "isBase": false,
                "unlocked": true,
                "childSkins": [
                    {
                        "id": 203002,
                        "name": "Rubí",
                        "unlocked": true,
                        "colors": ["#ff0000", "#111111"]
                    },
                    {
                        "id": 203003,
                        "name": "Bloqueada",
                        "unlocked": false,
                        "colors": ["#00ff00"]
                    }
                ]
            },
            {
                "id": 203004,
                "championId": 203,
                "name": "No adquirida",
                "isBase": false,
                "unlocked": false
            }
        ]);
        let skins = parse_skin_carousel(&skins_raw, 203001);
        assert_eq!(skins.selected_skin_id, 203001);
        assert_eq!(skins.skins.len(), 2);
        assert_eq!(skins.skins[1].skin_num, 1);
        assert_eq!(skins.skins[1].chromas.len(), 1);
        assert_eq!(skins.skins[1].chromas[0].id, 203002);

        let chat_raw = json!([
            { "id": "1", "type": "system", "fromSummonerId": 0, "body": "Entró a la sala" },
            { "id": "2", "type": "chat", "fromSummonerId": 42, "body": "voy jg" },
            { "id": "3", "type": "chat", "fromSummonerId": 77, "body": "swap?" }
        ]);
        let anon = parse_chat_messages(
            &chat_raw,
            Some(42),
            None,
            true,
            &HashMap::new(),
            &HashMap::new(),
        );
        assert_eq!(anon.len(), 3);
        assert_eq!(anon[0].author, "Sistema");
        assert_eq!(anon[1].author, "Tú");
        assert_eq!(anon[2].author, "Compañero 1");
    }

    #[test]
    fn resolves_lobby_member_names_and_translates_room_events_safely() {
        let lobby_raw = json!({
            "canStartActivity": true,
            "gameConfig": { "queueId": 400, "gameMode": "CLASSIC" },
            "localMember": {
                "isLeader": false,
                "summonerId": 10,
                "puuid": "PUUID-ME"
            },
            "members": [
                { "summonerId": 10, "puuid": "PUUID-ME", "isLeader": false, "ready": false },
                { "summonerId": 20, "puuid": "puuid-inline", "gameName": "AnaInline", "isLeader": true, "ready": false },
                { "summonerId": 30, "puuid": "puuid-by-id", "isLeader": false, "ready": false },
                { "summonerId": 40, "puuid": "PUUID-BY-PID", "isLeader": false, "ready": false }
            ]
        });

        let mut by_id = HashMap::new();
        by_id.insert(30, "Juan".to_string());
        let mut by_puuid = HashMap::new();
        by_puuid.insert("puuid-by-pid".to_string(), "Pedro".to_string());

        let lobby = parse_lobby_state_with_names(&lobby_raw, None, &by_id, &by_puuid);
        assert_eq!(lobby.members.len(), 4);
        assert_eq!(lobby.members[0].name, "Tú");
        assert!(lobby.members[0].is_local_player);
        assert_eq!(lobby.members[1].name, "AnaInline");
        assert!(lobby.members[1].is_leader);
        assert_eq!(lobby.members[2].name, "Juan");
        assert_eq!(lobby.members[3].name, "Pedro");
        let lobby_json = serde_json::to_string(&lobby).unwrap();
        assert!(!lobby_json.contains("puuid-inline"));
        assert!(!lobby_json.contains("PUUID-ME"));

        let chat_raw = json!([
            { "id": "1", "type": "system", "fromSummonerId": 0, "fromPid": "PUUID-BY-PID@la2.pvp.net", "body": "joined_room" },
            { "id": "2", "type": "system", "fromSummonerId": 30, "body": "left_room" },
            { "id": "3", "type": "groupchat", "fromSummonerId": 30, "body": "sale flex?" },
            { "id": "4", "type": "groupchat", "fromSummonerId": 0, "fromPid": "PUUID-ME@la2.pvp.net", "body": "dale!" },
            { "id": "5", "type": "system", "fromSummonerId": 0, "fromPid": "PUUID-ME@la2.pvp.net", "body": "joined_room" }
        ]);

        let lobby_msgs = parse_chat_messages(
            &chat_raw,
            Some(10),
            Some("puuid-me"),
            false,
            &by_id,
            &by_puuid,
        );
        assert_eq!(lobby_msgs[0].body, "Pedro se unió a la sala");
        assert!(lobby_msgs[0].is_system);
        assert_eq!(lobby_msgs[1].body, "Juan salió de la sala");
        assert_eq!(lobby_msgs[2].author, "Juan");
        assert!(!lobby_msgs[2].is_system);
        assert_eq!(lobby_msgs[3].author, "Tú");
        assert!(lobby_msgs[3].is_self);
        assert!(!lobby_msgs[3].is_system);
        assert_eq!(lobby_msgs[4].body, "Te uniste a la sala");

        // En Champ Select (anonymize = true) nunca filtra nombres ni PUUIDs.
        let cs_msgs = parse_chat_messages(
            &chat_raw,
            Some(10),
            Some("puuid-me"),
            true,
            &by_id,
            &by_puuid,
        );
        assert_eq!(cs_msgs[0].body, "Un compañero se unió a la sala");
        assert_eq!(cs_msgs[1].body, "Un compañero salió de la sala");
        assert_eq!(cs_msgs[2].author, "Compañero 1");
        assert!(!cs_msgs[2].is_system);
        let cs_json = serde_json::to_string(&cs_msgs).unwrap();
        assert!(!cs_json.contains("Juan"));
        assert!(!cs_json.contains("Pedro"));
        assert!(!cs_json.contains("PUUID"));
    }

    #[test]
    fn parses_arena_lobby_and_champ_select_with_subteams_bravery_and_crowd_favorites() {
        let lobby_raw = json!({
            "gameConfig": { "queueId": 1750, "gameMode": "CHERRY" },
            "canStartActivity": true,
            "localMember": { "isLeader": true, "allowedInviteOthers": true },
            "members": [{ "ready": true }]
        });
        let lobby = parse_lobby_state(&lobby_raw, None);
        assert!(lobby.is_arena);

        let cs_raw = json!({
            "queueId": 1750,
            "localPlayerCellId": 0,
            "allowDuplicatePicks": true,
            "myTeam": [
                { "cellId": 0, "team": 1, "championId": -3, "puuid": "hidden-1" },
                { "cellId": 1, "team": 1, "championId": 103, "summonerId": 999 }
            ],
            "theirTeam": [
                { "cellId": 2, "team": 2, "championId": 103 },
                { "cellId": 3, "team": 2, "championId": 203 },
                { "cellId": 4, "team": 3, "championId": 157 },
                { "cellId": 5, "team": 3, "championId": 55 }
            ],
            "actions": [],
            "bans": { "myTeamBans": [], "theirTeamBans": [] }
        });
        let cs = parse_champ_select_state(
            &cs_raw,
            1_000,
            ChampSelectMeta {
                is_arena_hint: true,
                crowd_favorite_champion_ids: vec![103, 203],
                ..Default::default()
            },
        );
        assert!(cs.is_arena);
        assert!(cs.allow_duplicate_picks);
        assert_eq!(cs.bravery_champion_id, Some(-3));
        assert_eq!(cs.crowd_favorite_champion_ids, vec![103, 203]);
        assert_eq!(cs.their_team[0].team_id, 2);
        assert_eq!(cs.their_team[2].team_id, 3);
        let serialized = serde_json::to_string(&cs).unwrap();
        assert!(!serialized.contains("hidden-1"));
        assert!(!serialized.contains("999"));
    }

    #[test]
    fn order_recommended_spells_respects_flash_slot_preference() {
        // Flash = 4, Ignite = 14, Ghost = 6, Smite = 11
        assert_eq!(
            order_recommended_spells([4, 14], FlashSlot::Auto, Some((4, 12))),
            [4, 14]
        );
        assert_eq!(
            order_recommended_spells([4, 14], FlashSlot::Auto, Some((12, 4))),
            [14, 4]
        );
        assert_eq!(
            order_recommended_spells([14, 4], FlashSlot::Auto, Some((4, 12))),
            [4, 14]
        );
        assert_eq!(
            order_recommended_spells([4, 14], FlashSlot::Auto, Some((6, 11))),
            [4, 14]
        );
        assert_eq!(
            order_recommended_spells([4, 14], FlashSlot::Auto, None),
            [4, 14]
        );
        assert_eq!(
            order_recommended_spells([14, 4], FlashSlot::D, Some((12, 4))),
            [4, 14]
        );
        assert_eq!(
            order_recommended_spells([4, 14], FlashSlot::F, Some((4, 12))),
            [14, 4]
        );
        assert_eq!(
            order_recommended_spells([6, 11], FlashSlot::F, Some((12, 4))),
            [6, 11]
        );
    }

    #[test]
    fn parses_active_match_summary_for_local_player_only_and_preserves_turn_index() {
        let session = json!({
            "map": { "id": 11 },
            "gameData": {
                "queue": { "id": 420, "gameMode": "CLASSIC", "mapId": 11 },
                "teamOne": [
                    { "summonerId": 999, "puuid": "other-puuid", "championId": 157, "summonerName": "OtherPlayer" },
                    { "summonerId": 42, "puuid": "ME-PUUID", "championId": 203, "selectedPosition": "JUNGLE", "summonerName": "MeName" }
                ],
                "teamTwo": [
                    { "summonerId": 777, "puuid": "enemy-puuid", "championId": 55, "summonerName": "EnemyPlayer" }
                ],
                "playerChampionSelections": [
                    { "summonerId": 999, "puuid": "other-puuid", "championId": 157, "spell1Id": 4, "spell2Id": 14 },
                    { "summonerId": 42, "puuid": "me-puuid", "championId": 203, "spell1Id": 11, "spell2Id": 4 }
                ]
            }
        });

        let active = parse_active_match_summary(&session, Some(42), Some("me-puuid"), None, 10_000, false)
            .expect("debe parsear resumen");
        assert_eq!(active.queue_id, 420);
        assert_eq!(active.champion_id, 203);
        assert_eq!(active.assigned_position, "JUNGLE");
        assert_eq!(active.spell1_id, 11);
        assert_eq!(active.spell2_id, 4);
        assert_eq!(active.started_at_ms, 10_000);
        assert_eq!(active.ended_at_ms, None);

        let ended = parse_active_match_summary(&session, Some(42), Some("me-puuid"), Some(&active), 50_000, true)
            .expect("debe congelar ended_at_ms");
        assert_eq!(ended.started_at_ms, 10_000);
        assert_eq!(ended.ended_at_ms, Some(50_000));

        let serialized = serde_json::to_string(&ended).unwrap();
        for forbidden in ["OtherPlayer", "EnemyPlayer", "MeName", "other-puuid", "enemy-puuid", "me-puuid", "999", "777"] {
            assert!(!serialized.contains(forbidden), "no debe filtrar {forbidden}");
        }

        let cs_raw = json!({
            "localPlayerCellId": 0,
            "myTeam": [{ "cellId": 0 }],
            "theirTeam": [{ "cellId": 1 }],
            "actions": [
                [{ "id": 1, "actorCellId": 0, "type": "ban", "championId": 0, "completed": true, "isInProgress": false }],
                [{ "id": 2, "actorCellId": 1, "type": "pick", "championId": 0, "completed": false, "isInProgress": true }]
            ],
            "bans": { "myTeamBans": [], "theirTeamBans": [] }
        });
        let cs = parse_champ_select_state(&cs_raw, 1_000, ChampSelectMeta::default());
        assert_eq!(cs.actions[0].turn_index, 0);
        assert_eq!(cs.actions[1].turn_index, 1);
    }
}
