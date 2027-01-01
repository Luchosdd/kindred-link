import { useEffect, useMemo, useState } from 'preact/hooks';
import { ChampionPicker } from '../components/ChampionPicker';
import { ReadOnlyChatDrawer } from '../components/ReadOnlyChatDrawer';
import { RunePicker } from '../components/RunePicker';
import { SkinPicker } from '../components/SkinPicker';
import { SpellPicker } from '../components/SpellPicker';
import type { ChampSelectSwap, SwapKind } from '../net/types';
import {
  assetUrl,
  catalog,
  dispatchCommand,
  getRemainingSeconds,
  kindredState,
  pendingCommand,
} from '../store/session';
import {
  computePickedChampionIds,
  computeTurnStatus,
  groupArenaRivalTeams,
  roleLabelEs,
  sanitizeAllowedChampionIds,
} from '../utils/champions';

function swapKindLabel(kind: SwapKind): string {
  switch (kind) {
    case 'pickOrder':
      return 'orden de pick';
    case 'position':
      return 'rol';
    case 'champion':
      return 'campeón';
  }
}

function swapKindShort(kind: SwapKind): string {
  switch (kind) {
    case 'pickOrder':
      return 'Orden';
    case 'position':
      return 'Rol';
    case 'champion':
      return 'Campeón';
  }
}

type TabKey = 'champions' | 'loadout' | 'teams';

function csPhaseLabel(phase: string): string {
  switch (phase) {
    case 'PLANNING':
      return 'Planificación';
    case 'BAN_PICK':
      return 'Baneos y selecciones';
    case 'FINALIZATION':
      return 'Preparación final';
    default:
      return phase || 'Selección';
  }
}

export function ChampSelectView() {
  const state = kindredState.value;
  const cs = state?.champSelect;
  const cat = catalog.value;
  const [tab, setTab] = useState<TabKey>('champions');
  const [tick, setTick] = useState(0);

  useEffect(() => {
    if (!cs) {
      return;
    }
    const id = setInterval(() => setTick((t) => t + 1), 500);
    return () => clearInterval(id);
  }, [cs?.endsAtMs]);

  const pickableSet = useMemo(
    () => (cs ? sanitizeAllowedChampionIds(cs.pickableChampionIds, 1) : null),
    [cs?.pickableChampionIds],
  );
  const bannableSet = useMemo(
    // En LoL se puede banear cualquier campeón; si la LCU devuelve [-1] o una lista
    // incompleta al entrar a planificación, mostrar los 173 campeones de Data Dragon.
    () => (cs ? sanitizeAllowedChampionIds(cs.bannableChampionIds, 20) : null),
    [cs?.bannableChampionIds],
  );

  // Turno real confirmado por la LCU (sin confirmación optimista).
  const activeLocalAction =
    cs?.actions.find(
      (a) => a.actorCellId === cs.localCellId && a.isInProgress && !a.completed,
    ) ?? null;
  const isBanTurn = activeLocalAction?.actionType === 'ban';

  const bannedSet = useMemo(() => {
    const set = new Set<number>();
    if (!cs) return set;
    for (const id of cs.bans.myTeamBans) if (id > 0) set.add(id);
    for (const id of cs.bans.theirTeamBans) if (id > 0) set.add(id);
    return set;
  }, [cs?.bans]);

  const pickedSet = useMemo(
    () => (cs ? computePickedChampionIds(cs, isBanTurn) : new Set<number>()),
    [cs, isBanTurn],
  );
  const crowdFavSet = useMemo(() => {
    const set = new Set<number>();
    if (!cs?.crowdFavoriteChampionIds) return set;
    for (const id of cs.crowdFavoriteChampionIds) if (id > 0) set.add(id);
    return set;
  }, [cs?.crowdFavoriteChampionIds]);

  if (!cs) {
    return (
      <section class="card">
        <p class="section-title">Selección de campeones</p>
        <p class="muted">Sincronizando sesión de Champ Select…</p>
      </section>
    );
  }

  void tick;
  const remaining = getRemainingSeconds(cs.endsAtMs);
  const findChamp = (id: number) => cat?.champions.find((c) => c.key === id) ?? null;
  const localPlayer = cs.myTeam.find((p) => p.isLocalPlayer) ?? null;

  const planningPickAction =
    cs.phase === 'PLANNING'
      ? (cs.actions.find(
          (a) => a.actorCellId === cs.localCellId && a.actionType === 'pick' && !a.completed,
        ) ?? null)
      : null;

  const targetAction = activeLocalAction ?? planningPickAction;
  const busy = pendingCommand.value !== null;

  const aramActive = cs.isAram || cs.benchEnabled;
  const isArena = Boolean(cs.isArena || state?.lobby?.isArena);
  const braveryId = isArena ? (cs.braveryChampionId ?? -3) : null;
  const isBraverySelected = braveryId !== null && targetAction?.championId === braveryId;
  const canLockAction =
    activeLocalAction !== null &&
    (activeLocalAction.championId > 0 ||
      (braveryId !== null && activeLocalAction.championId === braveryId));
  const rivalArenaTeams = isArena ? groupArenaRivalTeams(cs.theirTeam, cs.myTeam.length) : [];

  const turnStatus = computeTurnStatus(cs);
  const turnBanner = turnStatus.headline;

  const confirmedChampion =
    targetAction && targetAction.championId > 0 ? findChamp(targetAction.championId) : null;

  const allowedIds = isBanTurn ? bannableSet : pickableSet;

  const incomingSwaps = (cs.swaps ?? []).filter((s) => s.state === 'RECEIVED');
  const sentSwaps = (cs.swaps ?? []).filter((s) => s.state === 'SENT');
  const allyLabelForCell = (cellId: number) => {
    const ally = cs.myTeam.find((p) => p.cellId === cellId);
    if (!ally) return 'Aliado';
    const role = ally.assignedPosition ? ` · ${roleLabelEs(ally.assignedPosition)}` : '';
    return `Aliado ${ally.slotIndex}${role}`;
  };

  const triggerSwap = (swap: ChampSelectSwap, action: 'request' | 'accept' | 'decline' | 'cancel') => {
    void dispatchCommand(
      {
        type: 'champSelectSwap',
        kind: swap.kind,
        swapId: swap.id,
        action,
      },
      { expectedPhase: 'ChampSelect' },
    );
  };

  return (
    <>
      {incomingSwaps.length > 0 && (
        <section class="invites-stack" aria-label="Solicitudes de intercambio">
          {incomingSwaps.map((swap) => (
            <div class="card swap-incoming-card" key={`${swap.kind}-${swap.id}`}>
              <div>
                <p class="section-title">Solicitud de intercambio</p>
                <div class="kv-value">{allyLabelForCell(swap.cellId)}</div>
                <div class="muted">Quiere cambiar {swapKindLabel(swap.kind)}</div>
              </div>
              <div class="invite-actions">
                <button
                  type="button"
                  class="btn btn-ivory btn-sm"
                  disabled={busy}
                  onClick={() => triggerSwap(swap, 'accept')}
                >
                  Aceptar
                </button>
                <button
                  type="button"
                  class="btn btn-secondary btn-sm"
                  disabled={busy}
                  onClick={() => triggerSwap(swap, 'decline')}
                >
                  Rechazar
                </button>
              </div>
            </div>
          ))}
        </section>
      )}

      {sentSwaps.length > 0 && (
        <section class="invites-stack" aria-label="Intercambios enviados">
          {sentSwaps.map((swap) => (
            <div class="swap-sent-bar" key={`${swap.kind}-${swap.id}`}>
              <span class="muted">
                Esperando respuesta de {allyLabelForCell(swap.cellId)} ({swapKindLabel(swap.kind)})…
              </span>
              <button
                type="button"
                class="ghost-link-btn subtle-danger"
                disabled={busy}
                onClick={() => triggerSwap(swap, 'cancel')}
              >
                Cancelar
              </button>
            </div>
          ))}
        </section>
      )}

      <section
        class={`card cs-header ${
          activeLocalAction
            ? isBanTurn
              ? 'turn-ban'
              : 'turn-pick'
            : turnStatus.kind === 'nextUp'
              ? 'turn-soon'
              : ''
        }`}
      >
        <div class="phase-banner">
          <div>
            <p class="section-title">{csPhaseLabel(cs.phase)}</p>
            <div class="phase-label">{turnBanner}</div>
            {(turnStatus.badge || turnStatus.detail) && (
              <div class="turn-meta-row">
                {turnStatus.badge && (
                  <span
                    class={`turn-pill ${turnStatus.kind === 'nextUp' ? 'soon' : ''}`}
                  >
                    {turnStatus.badge}
                  </span>
                )}
                {turnStatus.detail && (
                  <span class="turn-detail">{turnStatus.detail}</span>
                )}
              </div>
            )}
          </div>
          <div class="timer-badge">{remaining}s</div>
        </div>

        {/* Confirmación real del turno actual (solo lo que devolvió la LCU) */}
        {targetAction && (
          <div class="confirm-bar">
            <div class="slot-avatar">
              {isBraverySelected ? (
                '🎲'
              ) : confirmedChampion ? (
                <img src={assetUrl(confirmedChampion.image)} alt={confirmedChampion.name} />
              ) : (
                '?'
              )}
            </div>
            <div class="confirm-meta">
              <div class="kv-label">
                {pendingCommand.value === 'hoverChampion'
                  ? 'Confirmando con el cliente…'
                  : isBanTurn
                    ? 'Baneo actual en cliente'
                    : 'Preselección confirmada'}
              </div>
              <div class="kv-value">
                {isBraverySelected
                  ? 'Valentía (aleatorio)'
                  : confirmedChampion
                    ? confirmedChampion.name
                    : 'Sin seleccionar'}
              </div>
            </div>
            {activeLocalAction && (
              <button
                type="button"
                class={`btn ${isBanTurn ? 'btn-danger' : 'btn-primary'} lock-btn`}
                disabled={busy || !canLockAction}
                onClick={() =>
                  void dispatchCommand(
                    {
                      type: 'lockAction',
                      actionId: activeLocalAction.id,
                      championId: activeLocalAction.championId,
                    },
                    { expectedPhase: 'ChampSelect', expectedActionId: activeLocalAction.id },
                  )
                }
              >
                {pendingCommand.value === 'lockAction'
                  ? 'Fijando…'
                  : isBanTurn
                    ? 'Banear'
                    : 'Fijar'}
              </button>
            )}
          </div>
        )}
      </section>

      {aramActive && (
        <section class="card">
          <div class="phase-banner">
            <p class="section-title">Banca ARAM</p>
            <button
              type="button"
              class="btn btn-secondary btn-sm"
              disabled={busy || cs.rerollsRemaining === 0}
              onClick={() =>
                void dispatchCommand({ type: 'aramReroll' }, { expectedPhase: 'ChampSelect' })
              }
            >
              Cambiar dado ({cs.rerollsRemaining})
            </button>
          </div>
          {cs.benchChampionIds.length === 0 ? (
            <p class="muted">No hay campeones en la banca.</p>
          ) : (
            <div class="bench-row">
              {cs.benchChampionIds.map((id) => {
                const champ = findChamp(id);
                return (
                  <button
                    key={id}
                    type="button"
                    class="bench-btn"
                    disabled={busy}
                    onClick={() =>
                      void dispatchCommand(
                        { type: 'aramBenchSwap', championId: id },
                        { expectedPhase: 'ChampSelect' },
                      )
                    }
                  >
                    {champ ? (
                      <img src={assetUrl(champ.image)} alt={champ.name} />
                    ) : (
                      <span>{id}</span>
                    )}
                    <span>{champ?.name ?? id}</span>
                  </button>
                );
              })}
            </div>
          )}
        </section>
      )}

      <div class="tab-bar">
        <button
          type="button"
          class={`tab-btn ${tab === 'champions' ? 'active' : ''}`}
          onClick={() => setTab('champions')}
        >
          Campeones
        </button>
        <button
          type="button"
          class={`tab-btn ${tab === 'loadout' ? 'active' : ''}`}
          onClick={() => setTab('loadout')}
        >
          {isArena ? 'Skins' : 'Hechizos, Runas y Skins'}
        </button>
        <button
          type="button"
          class={`tab-btn ${tab === 'teams' ? 'active' : ''}`}
          onClick={() => setTab('teams')}
        >
          Equipos
        </button>
      </div>

      {tab === 'champions' && (
        <section class="card">
          <ChampionPicker
            selectedChampionId={targetAction?.championId}
            allowedIds={allowedIds}
            bannedIds={bannedSet}
            pickedIds={pickedSet}
            crowdFavoriteIds={crowdFavSet}
            braveryChampionId={braveryId}
            showBravery={isArena && !isBanTurn}
            disabled={busy || !targetAction}
            onSelect={(championId) => {
              if (!targetAction) {
                return;
              }
              void dispatchCommand(
                {
                  type: 'hoverChampion',
                  actionId: targetAction.id,
                  championId,
                },
                { expectedPhase: 'ChampSelect', expectedActionId: targetAction.id },
              );
            }}
          />
        </section>
      )}

      {tab === 'loadout' && (
        <>
          {localPlayer && localPlayer.championId > 0 ? (
            <SkinPicker
              championId={localPlayer.championId}
              selectedSkinId={localPlayer.selectedSkinId}
            />
          ) : (
            isArena && (
              <section class="card">
                <p class="section-title">Skins</p>
                <p class="muted">
                  Elegí tu campeón (distinto de Valentía) para seleccionar una skin o chroma.
                </p>
              </section>
            )
          )}
          {!isArena && localPlayer && (
            <section class="card">
              <p class="section-title">Hechizos de invocador</p>
              <SpellPicker
                spell1Id={localPlayer.spell1Id}
                spell2Id={localPlayer.spell2Id}
                isAram={aramActive}
                disabled={busy}
                onChange={(spell1Id, spell2Id) =>
                  void dispatchCommand(
                    { type: 'setSummonerSpells', spell1Id, spell2Id },
                    { expectedPhase: 'ChampSelect' },
                  )
                }
              />
            </section>
          )}
          {!isArena && (
            <RunePicker
              championId={localPlayer?.championId || localPlayer?.championPickIntent || 0}
              position={localPlayer?.assignedPosition ?? ''}
              isAram={aramActive}
            />
          )}
        </>
      )}

      {tab === 'teams' && (
        <section class="card">
          <p class="section-title">{isArena ? 'Tu equipo' : 'Equipo aliado (anonimizado)'}</p>
          <div class="team-list">
            {cs.myTeam.map((p) => {
              const rawId = p.championId || p.championPickIntent;
              const isPlayerBravery = isArena && rawId === -3;
              const champ = rawId > 0 ? findChamp(rawId) : null;
              const allySwaps = p.isLocalPlayer
                ? []
                : (cs.swaps ?? []).filter(
                    (s) =>
                      s.cellId === p.cellId &&
                      (s.state === 'AVAILABLE' || s.state === 'SENT'),
                  );
              return (
                <div class={`ally-block ${p.isLocalPlayer ? 'self-block' : ''}`} key={p.cellId}>
                  <div class={`slot-row ${p.isLocalPlayer ? 'self-row' : ''}`}>
                    <div class="slot-avatar">
                      {isPlayerBravery ? (
                        '🎲'
                      ) : champ ? (
                        <img src={assetUrl(champ.image)} alt={champ.name} />
                      ) : (
                        p.slotIndex
                      )}
                    </div>
                    <div>
                      <div class="kv-value">
                        {p.isLocalPlayer ? 'Tú' : `Aliado ${p.slotIndex}`}
                        {isPlayerBravery
                          ? ' · Valentía'
                          : champ
                            ? ` · ${champ.name}`
                            : ''}
                      </div>
                      {(!isArena || p.assignedPosition) && (
                        <div class="muted">{roleLabelEs(p.assignedPosition)}</div>
                      )}
                    </div>
                  </div>
                  {allySwaps.length > 0 && (
                    <div class="ally-swap-pills">
                      {allySwaps.map((swap) => (
                        <button
                          key={`${swap.kind}-${swap.id}`}
                          type="button"
                          class={`swap-pill ${swap.state === 'SENT' ? 'sent' : ''}`}
                          disabled={busy}
                          onClick={() =>
                            triggerSwap(swap, swap.state === 'SENT' ? 'cancel' : 'request')
                          }
                        >
                          {swap.state === 'SENT'
                            ? `Cancelar ${swapKindShort(swap.kind)}`
                            : `⇄ ${swapKindShort(swap.kind)}`}
                        </button>
                      ))}
                    </div>
                  )}
                </div>
              );
            })}
          </div>

          <p class="section-title" style="margin-top: 8px">
            {isArena ? 'Equipos rivales' : 'Equipo enemigo'}
          </p>
          {isArena ? (
            <div class="arena-rival-groups">
              {rivalArenaTeams.map((group) => (
                <div class="arena-team-group" key={group.teamLabel}>
                  <div class="arena-team-label">{group.teamLabel}</div>
                  <div class="team-list">
                    {group.members.map((p) => {
                      const isRivalBravery = p.championId === -3;
                      const champ = p.championId > 0 ? findChamp(p.championId) : null;
                      return (
                        <div class="slot-row" key={p.cellId}>
                          <div class="slot-avatar">
                            {isRivalBravery ? (
                              '🎲'
                            ) : champ ? (
                              <img src={assetUrl(champ.image)} alt={champ.name} />
                            ) : (
                              p.slotIndex
                            )}
                          </div>
                          <div>
                            <div class="kv-value">
                              {`Rival ${p.slotIndex}`}
                              {isRivalBravery
                                ? ' · Valentía'
                                : champ
                                  ? ` · ${champ.name}`
                                  : ''}
                            </div>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                </div>
              ))}
            </div>
          ) : (
            <div class="team-list">
              {cs.theirTeam.map((p) => {
                const champ = findChamp(p.championId);
                return (
                  <div class="slot-row" key={p.cellId}>
                    <div class="slot-avatar">
                      {champ ? <img src={assetUrl(champ.image)} alt={champ.name} /> : p.slotIndex}
                    </div>
                    <div>
                      <div class="kv-value">
                        {`Enemigo ${p.slotIndex}`}
                        {champ ? ` · ${champ.name}` : ''}
                      </div>
                      <div class="muted">{roleLabelEs(p.assignedPosition)}</div>
                    </div>
                  </div>
                );
              })}
            </div>
          )}

          {(cs.bans.myTeamBans.length > 0 || cs.bans.theirTeamBans.length > 0) && (
            <>
              <p class="section-title" style="margin-top: 8px">
                Baneos
              </p>
              <div class="bans-row">
                {[...cs.bans.myTeamBans, ...cs.bans.theirTeamBans].map((id, idx) => {
                  const champ = findChamp(id);
                  return (
                    <div class="ban-pill" key={`${id}-${idx}`} title={champ?.name ?? String(id)}>
                      {champ ? <img src={assetUrl(champ.image)} alt={champ.name} /> : id}
                    </div>
                  );
                })}
              </div>
            </>
          )}
        </section>
      )}

      <ReadOnlyChatDrawer scope="champSelect" />
    </>
  );
}
