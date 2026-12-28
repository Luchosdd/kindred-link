import { useEffect, useState } from 'preact/hooks';
import {
  dispatchCommand,
  getRemainingSeconds,
  kindredState,
  pendingCommand,
} from '../store/session';

export function ReadyCheckOverlay() {
  const state = kindredState.value;
  const rc = state?.readyCheck;
  const [tick, setTick] = useState(0);

  const active =
    state?.phase === 'ReadyCheck' && (!rc || rc.state.toLowerCase() === 'inprogress');

  useEffect(() => {
    if (!active) {
      return;
    }
    const id = setInterval(() => setTick((t) => t + 1), 250);
    return () => clearInterval(id);
  }, [active]);

  if (!active) {
    return null;
  }

  void tick;
  const remaining = rc ? getRemainingSeconds(rc.endsAtMs) : 12;
  const progressPct = Math.min(100, Math.max(0, (remaining / 12) * 100));
  const response = rc?.playerResponse ?? 'None';
  const busy = pendingCommand.value !== null;

  return (
    <div class="ready-overlay" role="dialog" aria-modal="true" aria-label="Partida encontrada">
      <div class="ready-card">
        <img class="ready-logo" src="/icons/icon-192.png" alt="Wolf" />
        <h2 class="ready-title">¡Partida encontrada!</h2>
        <div class="ready-timer">{remaining}s</div>
        <div class="ready-progress">
          <div class="ready-progress-fill" style={`width: ${progressPct}%`} />
        </div>

        {response === 'Accepted' ? (
          <div class="notice-bar info">✓ Partida aceptada — esperando a los demás jugadores…</div>
        ) : response === 'Declined' ? (
          <div class="notice-bar warn">Partida rechazada.</div>
        ) : (
          <div class="ready-actions">
            <button
              class="btn btn-accept"
              type="button"
              disabled={busy}
              onClick={() =>
                void dispatchCommand({ type: 'acceptReadyCheck' }, { expectedPhase: 'ReadyCheck' })
              }
            >
              {pendingCommand.value === 'acceptReadyCheck' ? 'Aceptando…' : 'Aceptar partida'}
            </button>
            <button
              class="btn btn-danger"
              type="button"
              disabled={busy}
              onClick={() =>
                void dispatchCommand(
                  { type: 'declineReadyCheck' },
                  { expectedPhase: 'ReadyCheck' },
                )
              }
            >
              {pendingCommand.value === 'declineReadyCheck' ? 'Rechazando…' : 'Rechazar'}
            </button>
            {(rc?.dodgeWarning === 'Warning' || rc?.dodgeWarning === 'Penalty') && (
              <div class="notice-bar warn">
                Rechazar ahora puede aplicar una penalización de espera en cola.
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
