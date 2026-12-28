import { signal } from '@preact/signals';
import type { ChampionSummary } from '../net/types';

export const FAVORITES_STORAGE_KEY = 'kindred.wolf.favorites.v1';

function loadInitialFavorites(): number[] {
  if (typeof localStorage === 'undefined') {
    return [];
  }
  try {
    const raw = localStorage.getItem(FAVORITES_STORAGE_KEY);
    if (!raw) {
      return [];
    }
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) {
      return [];
    }
    return Array.from(
      new Set(parsed.filter((v): v is number => typeof v === 'number' && Number.isInteger(v) && v > 0)),
    );
  } catch {
    return [];
  }
}

function persistFavorites(ids: number[]): void {
  if (typeof localStorage === 'undefined') {
    return;
  }
  try {
    localStorage.setItem(FAVORITES_STORAGE_KEY, JSON.stringify(ids));
  } catch {
    // Ignorar errores de cuota o modo privado.
  }
}

export const favoriteChampionIds = signal<number[]>(loadInitialFavorites());

export function toggleFavorite(championId: number): boolean {
  if (!Number.isInteger(championId) || championId <= 0) {
    return false;
  }
  const current = favoriteChampionIds.value;
  let next: number[];
  let added: boolean;
  if (current.includes(championId)) {
    next = current.filter((id) => id !== championId);
    added = false;
  } else {
    next = [...current, championId];
    added = true;
  }
  favoriteChampionIds.value = next;
  persistFavorites(next);
  return added;
}

export function isFavorite(championId: number): boolean {
  return favoriteChampionIds.value.includes(championId);
}

export function clearFavorites(): void {
  favoriteChampionIds.value = [];
  persistFavorites([]);
}

export function reloadFavoritesFromStorage(): void {
  favoriteChampionIds.value = loadInitialFavorites();
}

/**
 * Ordena campeones fijando los favoritos (*mains*) arriba de todo,
 * preservando el orden alfabético en español dentro de cada grupo.
 */
export function sortChampionsWithFavorites(
  champions: ChampionSummary[],
  favorites: ReadonlySet<number> | readonly number[],
): ChampionSummary[] {
  const favSet = favorites instanceof Set ? favorites : new Set(favorites);
  return [...champions].sort((a, b) => {
    const aFav = favSet.has(a.key);
    const bFav = favSet.has(b.key);
    if (aFav !== bFav) {
      return aFav ? -1 : 1;
    }
    return a.name.localeCompare(b.name, 'es');
  });
}
