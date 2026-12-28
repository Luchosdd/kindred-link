use crate::core::state::GameflowPhase;
use serde::{Deserialize, Serialize};

/// Eventos de dominio emitidos por flanco (edge-triggered).
/// En Fase 2 permitirán despachar notificaciones push (Ready Check, turno en Champ Select)
/// sin acoplar la lógica de la LCU al transporte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum DomainEvent {
    LcuConnected,
    LcuDisconnected,
    PhaseChanged {
        from: GameflowPhase,
        to: GameflowPhase,
    },
    #[serde(rename_all = "camelCase")]
    ReadyCheckAppeared {
        ends_at_ms: u64,
    },
    #[serde(rename_all = "camelCase")]
    YourTurnToAct {
        action_type: String,
        ends_at_ms: u64,
    },
}
