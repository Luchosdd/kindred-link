use crate::core::state::{SwapKind, SwiftplaySlot};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SwapAction {
    Request,
    Accept,
    Decline,
    Cancel,
}

/// Comandos explícitos e iniciados manualmente por el usuario desde Wolf.
/// Ningún evento de la LCU dispara automáticamente estos comandos (regla de Riot).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ClientCommand {
    #[serde(rename_all = "camelCase")]
    CreateLobby {
        queue_id: i64,
    },
    LeaveLobby,
    PlayAgain,
    #[serde(rename_all = "camelCase")]
    AcceptInvitation {
        invitation_id: String,
    },
    #[serde(rename_all = "camelCase")]
    DeclineInvitation {
        invitation_id: String,
    },
    #[serde(rename_all = "camelCase")]
    InviteFriend {
        to_summoner_id: i64,
    },
    StartQueue,
    CancelQueue,
    #[serde(rename_all = "camelCase")]
    SetDraftRoles {
        first_preference: String,
        second_preference: String,
    },
    #[serde(rename_all = "camelCase")]
    SetSwiftplaySlots {
        slots: Vec<SwiftplaySlot>,
    },
    AcceptReadyCheck,
    DeclineReadyCheck,
    #[serde(rename_all = "camelCase")]
    HoverChampion {
        action_id: i64,
        champion_id: i64,
    },
    #[serde(rename_all = "camelCase")]
    LockAction {
        action_id: i64,
        champion_id: i64,
    },
    #[serde(rename_all = "camelCase")]
    SetSummonerSpells {
        spell1_id: i64,
        spell2_id: i64,
    },
    #[serde(rename_all = "camelCase")]
    SetSkin {
        skin_id: i64,
    },
    #[serde(rename_all = "camelCase")]
    SetRunePage {
        page_id: i64,
    },
    #[serde(rename_all = "camelCase")]
    SaveRunePage {
        page_id: Option<i64>,
        name: String,
        primary_style_id: i64,
        sub_style_id: i64,
        selected_perk_ids: Vec<i64>,
    },
    #[serde(rename_all = "camelCase")]
    ApplyRecommendedPage {
        name: String,
        primary_style_id: i64,
        sub_style_id: i64,
        selected_perk_ids: Vec<i64>,
        summoner_spell_ids: Option<Vec<i64>>,
    },
    #[serde(rename_all = "camelCase")]
    DeleteRunePage {
        page_id: i64,
    },
    AramReroll,
    #[serde(rename_all = "camelCase")]
    AramBenchSwap {
        champion_id: i64,
    },
    #[serde(rename_all = "camelCase")]
    ChampSelectSwap {
        kind: SwapKind,
        swap_id: i64,
        action: SwapAction,
    },
}
