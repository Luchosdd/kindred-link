import { useEffect, useMemo, useState } from 'preact/hooks';
import type { FriendSummary } from '../net/types';
import { dispatchCommand, fetchFriendsList, kindredState, pendingCommand } from '../store/session';
import { availabilityLabelEs, filterFriendsForInvite } from '../utils/friends';

interface InviteFriendsModalProps {
  onClose: () => void;
}

export function InviteFriendsModal({ onClose }: InviteFriendsModalProps) {
  const [friends, setFriends] = useState<FriendSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState('');

  const load = async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await fetchFriendsList();
      setFriends(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Error cargando amigos');
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load();
  }, []);

  const outgoingInvites = kindredState.value?.lobby?.invitations ?? [];
  const invitedSet = useMemo(
    () =>
      new Set(
        outgoingInvites
          .filter((i) => i.state.toLowerCase() === 'pending')
          .map((i) => i.toSummonerId),
      ),
    [outgoingInvites],
  );

  const visibleFriends = useMemo(
    () => filterFriendsForInvite(friends, query),
    [friends, query],
  );

  const busy = pendingCommand.value !== null;

  return (
    <div class="modal-backdrop" role="dialog" aria-modal="true" onClick={onClose}>
      <div class="modal-sheet sheet-tall" onClick={(e) => e.stopPropagation()}>
        <div class="phase-banner">
          <p class="section-title">Invitar amigos al lobby</p>
          <div class="header-actions">
            <button
              class="icon-btn"
              type="button"
              aria-label="Actualizar amigos"
              onClick={() => void load()}
            >
              ↻
            </button>
            <button
              class="icon-btn"
              type="button"
              aria-label="Cerrar"
              onClick={onClose}
            >
              ✕
            </button>
          </div>
        </div>

        <input
          class="text-input"
          type="search"
          placeholder="Buscar por Riot ID (Nombre#Tag)…"
          value={query}
          onInput={(e) => setQuery((e.currentTarget as HTMLInputElement).value)}
        />

        {error && <div class="notice-bar error">{error}</div>}

        {loading ? (
          <p class="muted center-text">Cargando lista de amigos…</p>
        ) : visibleFriends.length === 0 ? (
          <p class="muted center-text">
            {query.trim()
              ? 'No se encontraron amigos con ese nombre o tag.'
              : 'No hay amigos conectados ahora. Buscá por Nombre#Tag para ver desconectados.'}
          </p>
        ) : (
          <div class="friends-list">
            {visibleFriends.map((friend) => {
              const invited = invitedSet.has(friend.summonerId);
              const dotClass = friend.isOnlineLol
                ? friend.availability === 'chat'
                  ? 'online'
                  : 'away'
                : friend.isOffline
                  ? 'offline'
                  : 'other';

              return (
                <div class="friend-row" key={friend.summonerId}>
                  <span class={`friend-dot ${dotClass}`} />
                  <div class="friend-meta">
                    <div class="kv-value">
                      {friend.gameName}
                      {friend.gameTag ? (
                        <span class="friend-tag">#{friend.gameTag}</span>
                      ) : null}
                    </div>
                    <div class="muted">{availabilityLabelEs(friend)}</div>
                  </div>
                  <button
                    type="button"
                    class={`btn ${invited ? 'btn-secondary' : 'btn-primary'} btn-sm`}
                    disabled={busy || invited}
                    onClick={() =>
                      void dispatchCommand({
                        type: 'inviteFriend',
                        toSummonerId: friend.summonerId,
                      })
                    }
                  >
                    {invited ? 'Invitado' : 'Invitar'}
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
