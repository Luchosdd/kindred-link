import type { FriendSummary } from '../net/types';
import { normalizeSearch } from './champions';

/**
 * Filtra amigos para el modal de invitaciones:
 * - Sin búsqueda: oculta desconectados y muestra primero los disponibles en LoL.
 * - Con búsqueda: busca por `Nombre`, `Tag` o `Nombre#Tag` incluyendo desconectados.
 */
export function filterFriendsForInvite(
  friends: FriendSummary[],
  query: string,
): FriendSummary[] {
  const trimmed = query.trim();
  if (!trimmed) {
    return friends.filter((f) => !f.isOffline);
  }

  const q = normalizeSearch(trimmed);
  if (!q) {
    return friends.filter((f) => !f.isOffline);
  }

  return friends.filter((f) => {
    const riotId = normalizeSearch(`${f.gameName}${f.gameTag}`);
    const name = normalizeSearch(f.gameName);
    const tag = normalizeSearch(f.gameTag);
    return riotId.includes(q) || name.includes(q) || tag.includes(q);
  });
}

export function availabilityLabelEs(friend: FriendSummary): string {
  if (friend.isOffline) return 'Desconectado';
  if (friend.isOnlineLol) {
    switch (friend.availability) {
      case 'chat':
        return 'Disponible en LoL';
      case 'away':
        return 'Ausente en LoL';
      case 'dnd':
        return 'En partida / Ocupado';
      default:
        return 'Conectado en LoL';
    }
  }
  return friend.availability === 'mobile' ? 'En Riot Mobile' : 'Conectado (otro juego)';
}
