import { useEffect, useState } from 'preact/hooks';
import { ChampionPicker } from '../components/ChampionPicker';
import { InviteFriendsModal } from '../components/InviteFriendsModal';
import { ReadOnlyChatDrawer } from '../components/ReadOnlyChatDrawer';
import { RoleIcon } from '../components/RoleIcon';
import { RunePicker } from '../components/RunePicker';
import { SpellPicker } from '../components/SpellPicker';
import { phaseKey, type SwiftplaySlot } from '../net/types';
import {
  assetUrl,
  catalog,
  dispatchCommand,
  getRemainingSeconds,
  getSyncedNowMs,
  kindredState,
  pendingCommand,
} from '../store/session';
import {
  computeDraftRolePair,
  formatMmSs,
  getQueueDisplay,
  ROLE_OPTIONS,
  roleLabelEs,
  SWIFTPLAY_ROLE_OPTIONS,
} from '../utils/champions';

export function LobbyView() {
  const state = kindredState.value;
  const lobby = state?.lobby;
  const cat = catalog.value;
  const [editingSlotIdx, setEditingSlotIdx] = useState<number | null>(null);
  const [activeRoleSlot, setActiveRoleSlot] = useState<'first' | 'second'>('first');
  const [inviteOpen, setInviteOpen] = useState(false);
  const [searchBase, setSearchBase] = useState<{ secs: number; atMs: number } | null>(null);
  const [nowMs, setNowMs] = useState(() => Date.now());

  useEffect(() => {
    if (!lobby?.isSearching) {
      setSearchBase(null);
      return;
    }
    setSearchBase({ secs: lobby.searchElapsedSecs ?? 0, atMs: Date.now() });
    setNowMs(Date.now());
  }, [lobby?.isSearching, lobby?.searchElapsedSecs]);

  useEffect(() => {
    if (!lobby?.isSearching && !lobby?.penalties?.length) {
      return;
    }
    const id = setInterval(() => setNowMs(Date.now()), 1000);
    return () => clearInterval(id);
  }, [lobby?.isSearching, lobby?.penalties?.length]);

  if (!state || !lobby) {
    return null;
  }

  const busy = pendingCommand.value !== null;
  const guard = { expectedPhase: phaseKey(state.phase) };
  const findChamp = (key: number) => cat?.champions.find((c) => c.key === key) ?? null;
  const queueDisplay = getQueueDisplay(lobby.queueId, lobby.gameMode, state.availableQueues);

  const displayElapsed = searchBase
    ? searchBase.secs + Math.max(0, (nowMs - searchBase.atMs) / 1000)
    : (lobby.searchElapsedSecs ?? 0);

  const updateSwiftplaySlot = (index: number, patch: Partial<SwiftplaySlot>) => {
    const nextSlots = lobby.swiftplaySlots.map((slot, idx) =>
      idx === index ? { ...slot, ...patch } : slot,
    );
    void dispatchCommand({ type: 'setSwiftplaySlots', slots: nextSlots }, guard);
  };

  const activeSlotRole =
    activeRoleSlot === 'first' ? lobby.firstPosition : lobby.secondPosition;

  const isQueueRoleEligible =
    !lobby.isSwiftplay && lobby.gameMode.toUpperCase() === 'CLASSIC' && lobby.queueId !== 450;
  const isArena = Boolean(
    lobby.isArena ||
      lobby.gameMode.toUpperCase() === 'CHERRY' ||
      lobby.queueId === 1700 ||
      lobby.queueId === 1750,
  );
  const queueMaxParty =
    state.availableQueues.find((q) => q.id === lobby.queueId)?.maxPartySize ??
    (isArena ? 2 : 5);
  const memberBadgeText =
    lobby.memberCount > queueMaxParty
      ? `${lobby.memberCount}`
      : `${lobby.memberCount}/${queueMaxParty}`;
  const lobbyMembers = lobby.members ?? [];

  return (
    <>
      {(lobby.penalties ?? []).length > 0 && (
        <section class="invites-stack" aria-label="Penalizaciones de cola">
          {lobby.penalties.map((pen, idx) => {
            const left = getRemainingSeconds(pen.endsAtMs, getSyncedNowMs());
            const title = pen.affectsLocalPlayer
              ? pen.kind === 'lowPriority'
                ? 'Cola de baja prioridad'
                : 'Espera por abandono (dodge)'
              : pen.kind === 'lowPriority'
                ? 'Compañero en baja prioridad'
                : 'Compañero con espera de dodge';
            return (
              <div class="penalty-banner" key={`${pen.kind}-${idx}`}>
                <div>
                  <div class="penalty-title">{title}</div>
                  <div class="muted">
                    {pen.affectsLocalPlayer
                      ? 'Tu cuenta debe esperar antes de entrar en cola'
                      : `Afecta a ${pen.affectedCount} ${pen.affectedCount === 1 ? 'jugador' : 'jugadores'} del lobby`}
                  </div>
                </div>
                <span class="penalty-timer">{formatMmSs(left)}</span>
              </div>
            );
          })}
        </section>
      )}

      <section class="card hero-card">
        <div class="hero-top">
          <div>
            <h1 class="hero-title">{queueDisplay.title}</h1>
            <p class="hero-subtitle">{queueDisplay.subtitle}</p>
          </div>
          <span class="member-pill">{memberBadgeText}</span>
        </div>

        {lobbyMembers.length > 0 && (
          <div class="lobby-members-row" aria-label="Integrantes del grupo">
            {lobbyMembers.map((member, idx) => (
              <span
                key={`${member.name}-${idx}`}
                class={`lobby-member-chip ${member.isLocalPlayer ? 'self' : ''}`}
              >
                {member.isLeader && lobby.memberCount > 1 && (
                  <span class="lobby-leader-mark" aria-label="Líder">
                    ★
                  </span>
                )}
                {member.name}
              </span>
            ))}
          </div>
        )}

        {lobby.isSearching && (
          <div class="search-status">
            <span class="pulse-dot" />
            <span>
              En cola · {formatMmSs(displayElapsed)}
              {lobby.estimatedQueueSecs
                ? ` · est. ${formatMmSs(lobby.estimatedQueueSecs)}`
                : ''}
            </span>
          </div>
        )}

        {lobby.isSearching ? (
          <button
            class="btn btn-cancel-pill cta-btn"
            type="button"
            disabled={busy}
            onClick={() => void dispatchCommand({ type: 'cancelQueue' })}
          >
            {pendingCommand.value === 'cancelQueue' ? 'Cancelando…' : 'Cancelar búsqueda'}
          </button>
        ) : (
          <button
            class="btn btn-ivory cta-btn"
            type="button"
            disabled={busy || !lobby.isLeader || !lobby.canStartActivity}
            onClick={() => void dispatchCommand({ type: 'startQueue' }, guard)}
          >
            {pendingCommand.value === 'startQueue' ? 'Iniciando cola…' : 'Buscar partida'}
          </button>
        )}

        {!lobby.isLeader && !lobby.isSearching && (
          <p class="muted center-text">Solo el líder del grupo puede iniciar la búsqueda.</p>
        )}

        <div class="lobby-secondary-actions">
          {lobby.allowedInviteOthers ? (
            <button
              class="pill-action-btn invite"
              type="button"
              disabled={busy}
              onClick={() => setInviteOpen(true)}
            >
              + Invitar amigos
            </button>
          ) : (
            <span />
          )}
          <button
            class="pill-action-btn leave"
            type="button"
            disabled={busy || lobby.isSearching}
            onClick={() => void dispatchCommand({ type: 'leaveLobby' })}
          >
            Salir del lobby
          </button>
        </div>
      </section>

      {lobby.isSwiftplay ? (
        <section class="section-block">
          <p class="section-title">Slots de Partida Casual</p>
          {lobby.swiftplaySlots.map((slot, idx) => {
            const champ = slot.championId > 0 ? findChamp(slot.championId) : null;
            return (
              <div class="card swiftplay-slot" key={idx}>
                <button
                  type="button"
                  class="slot-champ-btn"
                  disabled={busy || lobby.isSearching}
                  onClick={() => setEditingSlotIdx(idx)}
                >
                  <div class="slot-avatar">
                    {champ ? <img src={assetUrl(champ.image)} alt={champ.name} /> : idx + 1}
                  </div>
                  <div class="slot-champ-info">
                    <div class="kv-value">{champ ? champ.name : 'Elegir campeón'}</div>
                    <div class="muted">
                      Slot {idx + 1} · {roleLabelEs(slot.positionPreference)}
                    </div>
                  </div>
                  <span class="chevron">›</span>
                </button>

                <div class="role-orbit-row five">
                  {SWIFTPLAY_ROLE_OPTIONS.map((role) => {
                    const selected = slot.positionPreference === role.code;
                    return (
                      <button
                        key={role.code}
                        type="button"
                        class="role-orbit-item"
                        disabled={busy || lobby.isSearching}
                        onClick={() =>
                          updateSwiftplaySlot(idx, { positionPreference: role.code })
                        }
                      >
                        <span class={`role-circle ${selected ? 'active' : ''}`}>
                          <RoleIcon role={role.code} size={20} />
                        </span>
                        <span class={`role-caption ${selected ? 'active' : ''}`}>
                          {role.shortLabel}
                        </span>
                      </button>
                    );
                  })}
                </div>

                <SpellPicker
                  spell1Id={slot.spell1}
                  spell2Id={slot.spell2}
                  disabled={busy || lobby.isSearching}
                  onChange={(spell1, spell2) => updateSwiftplaySlot(idx, { spell1, spell2 })}
                />
              </div>
            );
          })}
        </section>
      ) : (
        isQueueRoleEligible && (
          <section class="section-block">
            <p class="section-title">Roles</p>

            <div class="role-pair-chips">
              <button
                type="button"
                class={`role-slot-card ${activeRoleSlot === 'first' ? 'selected' : ''}`}
                disabled={busy || lobby.isSearching}
                onClick={() => setActiveRoleSlot('first')}
              >
                <span class="role-slot-icon">
                  <RoleIcon role={lobby.firstPosition} size={24} />
                </span>
                <span class="role-slot-text">
                  <span class="role-slot-label">Primario</span>
                  <span class="role-slot-value">{roleLabelEs(lobby.firstPosition)}</span>
                </span>
              </button>

              <button
                type="button"
                class={`role-slot-card ${activeRoleSlot === 'second' ? 'selected' : ''} ${
                  lobby.firstPosition === 'FILL' ? 'muted-slot' : ''
                }`}
                disabled={busy || lobby.isSearching}
                onClick={() => setActiveRoleSlot('second')}
              >
                <span class="role-slot-icon">
                  <RoleIcon role={lobby.secondPosition} size={24} />
                </span>
                <span class="role-slot-text">
                  <span class="role-slot-label">Secundario</span>
                  <span class="role-slot-value">
                    {lobby.firstPosition === 'FILL'
                      ? '—'
                      : roleLabelEs(lobby.secondPosition)}
                  </span>
                </span>
              </button>
            </div>

            <div class="role-orbit-row six">
              {ROLE_OPTIONS.map((role) => {
                const isActive = activeSlotRole === role.code;
                const isOther =
                  activeRoleSlot === 'first'
                    ? lobby.secondPosition === role.code
                    : lobby.firstPosition === role.code;
                return (
                  <button
                    key={role.code}
                    type="button"
                    class="role-orbit-item"
                    disabled={busy || lobby.isSearching}
                    aria-label={`Asignar ${role.label} como rol ${
                      activeRoleSlot === 'first' ? 'primario' : 'secundario'
                    }`}
                    onClick={() => {
                      const pair = computeDraftRolePair(
                        lobby.firstPosition,
                        lobby.secondPosition,
                        activeRoleSlot,
                        role.code,
                      );
                      void dispatchCommand({ type: 'setDraftRoles', ...pair }, guard);
                    }}
                  >
                    <span
                      class={`role-circle ${isActive ? 'active' : isOther ? 'secondary' : ''}`}
                    >
                      <RoleIcon role={role.code} size={20} />
                    </span>
                    <span class={`role-caption ${isActive ? 'active' : ''}`}>
                      {role.shortLabel}
                    </span>
                  </button>
                );
              })}
            </div>
          </section>
        )
      )}

      {!isArena && (
        <RunePicker
          championId={lobby.isSwiftplay ? lobby.swiftplaySlots[0]?.championId ?? 0 : 0}
          position={lobby.isSwiftplay ? lobby.swiftplaySlots[0]?.positionPreference ?? '' : ''}
        />
      )}

      <ReadOnlyChatDrawer scope="lobby" />

      {editingSlotIdx !== null && lobby.swiftplaySlots[editingSlotIdx] && (
        <div
          class="modal-backdrop"
          role="dialog"
          aria-modal="true"
          onClick={() => setEditingSlotIdx(null)}
        >
          <div class="modal-sheet sheet-tall" onClick={(e) => e.stopPropagation()}>
            <div class="phase-banner">
              <p class="section-title">Elegir campeón · Slot {editingSlotIdx + 1}</p>
              <button
                class="ghost-icon-btn"
                type="button"
                aria-label="Cerrar selector"
                onClick={() => setEditingSlotIdx(null)}
              >
                ✕
              </button>
            </div>
            <ChampionPicker
              selectedChampionId={lobby.swiftplaySlots[editingSlotIdx].championId}
              disabled={busy}
              onSelect={(championId) => {
                updateSwiftplaySlot(editingSlotIdx, { championId });
                setEditingSlotIdx(null);
              }}
            />
          </div>
        </div>
      )}

      {inviteOpen && <InviteFriendsModal onClose={() => setInviteOpen(false)} />}
    </>
  );
}
