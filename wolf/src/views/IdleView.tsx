import { useEffect, useState } from 'preact/hooks';
import { phaseLabelEs } from '../net/types';
import {
  assetUrl,
  catalog,
  dispatchCommand,
  getSyncedNowMs,
  kindredState,
  pendingCommand,
  rescanBusy,
  triggerLcuRescan,
  triggerManualResync,
} from '../store/session';
import { formatMmSs, getQueueDisplay, roleLabelEs } from '../utils/champions';

export function IdleView() {
  const state = kindredState.value;
  const phase = state?.phase ?? 'Disconnected';
  const isLolDisconnected = !state?.lcuConnected || phase === 'Disconnected';
  const busy = pendingCommand.value !== null;
  const queues = state?.availableQueues ?? [];
  const activeMatch = state?.activeMatch ?? null;
  const cat = catalog.value;
  const [tick, setTick] = useState(0);

  const isInMatch = phase === 'InProgress' || phase === 'Reconnect';
  const isPostGame =
    Boolean(state?.lcuConnected) && (phase === 'EndOfGame' || phase === 'WaitingForStats');

  useEffect(() => {
    if (!activeMatch || activeMatch.endedAtMs !== null || !isInMatch) {
      return;
    }
    const id = setInterval(() => setTick((t) => t + 1), 1000);
    return () => clearInterval(id);
  }, [activeMatch?.startedAtMs, activeMatch?.endedAtMs, isInMatch]);

  void tick;
  const matchElapsedSecs = activeMatch
    ? Math.max(
        0,
        Math.floor(
          ((activeMatch.endedAtMs ?? getSyncedNowMs()) - activeMatch.startedAtMs) / 1000,
        ),
      )
    : 0;
  const matchChamp =
    activeMatch && activeMatch.championId > 0
      ? (cat?.champions.find((c) => c.key === activeMatch.championId) ?? null)
      : null;
  const matchSpell1 =
    activeMatch && activeMatch.spell1Id > 0
      ? (cat?.spells.find((s) => s.key === activeMatch.spell1Id) ?? null)
      : null;
  const matchSpell2 =
    activeMatch && activeMatch.spell2Id > 0
      ? (cat?.spells.find((s) => s.key === activeMatch.spell2Id) ?? null)
      : null;
  const matchQueue = activeMatch
    ? getQueueDisplay(activeMatch.queueId, activeMatch.gameMode, queues)
    : null;
  const showMatchSummary = Boolean(
    state?.lcuConnected && activeMatch && (isInMatch || isPostGame),
  );

  const title = isLolDisconnected
    ? 'Cliente de League of Legends no detectado — en espera'
    : phaseLabelEs(phase);

  const message = isLolDisconnected
    ? 'Abrí League of Legends en tu PC. Lamb escucha en segundo plano y se conecta apenas inicie el cliente.'
    : phase === 'InProgress'
      ? 'Partida en curso. Cuando vuelvas al cliente, Wolf retomará el control del lobby automáticamente.'
      : phase === 'Reconnect'
        ? 'Tu partida está esperando reconexión en la PC.'
        : phase === 'WaitingForStats' || phase === 'EndOfGame'
          ? 'Finalizando partida. Tocá «Jugar de nuevo» para volver con tu equipo o elegí otra cola abajo.'
          : phase === 'None' && queues.length === 0
            ? 'Cliente de LoL iniciando — esperando a que se habiliten las colas de juego…'
            : 'Cliente conectado y listo. Elegí una cola de League of Legends para crear un lobby.';

  const canCreateLobby =
    Boolean(state?.lcuConnected) && phase !== 'InProgress' && phase !== 'Reconnect';

  return (
    <>
      {showMatchSummary && activeMatch && matchQueue && (
        <section class="card match-summary-card">
          <div class="phase-banner">
            <div>
              <p class="section-title">
                {isPostGame ? 'Resumen de partida' : 'Partida en curso'}
              </p>
              <div class="hero-subtitle">{matchQueue.title} · {matchQueue.subtitle}</div>
            </div>
            <span class={`match-timer-pill ${isInMatch ? 'live' : ''}`}>
              {isInMatch && <span class="pulse-dot" />}
              {formatMmSs(matchElapsedSecs)}
            </span>
          </div>

          <div class="match-summary-body">
            <div class="slot-avatar match-avatar">
              {matchChamp ? (
                <img src={assetUrl(matchChamp.image)} alt={matchChamp.name} />
              ) : (
                '✦'
              )}
            </div>
            <div class="match-summary-meta">
              <div class="kv-value">
                {matchChamp ? matchChamp.name : 'Campeón en partida'}
              </div>
              <div class="muted">
                {activeMatch.assignedPosition && activeMatch.assignedPosition !== 'UNSELECTED'
                  ? roleLabelEs(activeMatch.assignedPosition)
                  : isPostGame
                    ? 'Duración final'
                    : 'Cronómetro activo'}
              </div>
            </div>
            {(matchSpell1 || matchSpell2) && (
              <div class="match-spells">
                {matchSpell1 && (
                  <img src={assetUrl(matchSpell1.image)} alt={matchSpell1.name} />
                )}
                {matchSpell2 && (
                  <img src={assetUrl(matchSpell2.image)} alt={matchSpell2.name} />
                )}
              </div>
            )}
          </div>
        </section>
      )}

      {isPostGame && (
        <section class="card">
          <div class="phase-banner">
            <div>
              <p class="section-title">Fin de partida</p>
              <div class="phase-label">¿Otra partida?</div>
            </div>
          </div>
          <p class="muted">Volvé directo al lobby con tu equipo en la misma cola.</p>
          <button
            type="button"
            class="btn btn-ivory cta-btn"
            disabled={busy}
            onClick={() => void dispatchCommand({ type: 'playAgain' })}
          >
            {pendingCommand.value === 'playAgain' ? 'Volviendo al lobby…' : 'Jugar de nuevo'}
          </button>
        </section>
      )}

      {canCreateLobby && queues.length > 0 && (
        <section class="card">
          <div class="phase-banner">
            <div>
              <p class="section-title">Crear lobby</p>
              <div class="phase-label">{phaseLabelEs(phase)}</div>
            </div>
          </div>
          <div class="queue-grid">
            {queues.map((q) => (
              <button
                key={q.id}
                type="button"
                class={`queue-card ${q.isRanked ? 'ranked' : ''}`}
                disabled={busy}
                onClick={() => void dispatchCommand({ type: 'createLobby', queueId: q.id })}
              >
                <div class="queue-name">{q.name}</div>
                <div class="queue-meta">
                  {q.isRanked ? 'Clasificatoria' : q.gameMode} · hasta {q.maxPartySize}
                </div>
              </button>
            ))}
          </div>
        </section>
      )}

      <section class="card idle-card">
        <div class="idle-icon">✦</div>
        <h2 class="idle-title">{title}</h2>
        <p class="muted">{message}</p>
        <div class="kv-grid" style="width: 100%">
          <div class="kv-item">
            <div class="kv-label">Cliente LoL</div>
            <div class="kv-value">{state?.lcuConnected ? 'Conectado' : 'En espera'}</div>
          </div>
          <div class="kv-item">
            <div class="kv-label">Data Dragon</div>
            <div class="kv-value">
              {state?.ddragonVersion ?? '—'} · {state?.locale ?? 'es_MX'}
            </div>
          </div>
        </div>
        {isLolDisconnected && (
          <button
            class="btn btn-ivory"
            type="button"
            style="width: 100%"
            disabled={rescanBusy.value}
            onClick={() => void triggerLcuRescan()}
          >
            {rescanBusy.value ? 'Buscando cliente…' : 'Buscar cliente'}
          </button>
        )}
        <button
          class="btn btn-secondary"
          type="button"
          style="width: 100%"
          onClick={() => void triggerManualResync()}
        >
          Actualizar estado
        </button>
      </section>
    </>
  );
}
