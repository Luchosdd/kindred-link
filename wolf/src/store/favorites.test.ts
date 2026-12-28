import { beforeEach, describe, expect, it } from 'vitest';
import type { ChampionSummary } from '../net/types';
import {
  clearFavorites,
  favoriteChampionIds,
  FAVORITES_STORAGE_KEY,
  reloadFavoritesFromStorage,
  sortChampionsWithFavorites,
  toggleFavorite,
} from './favorites';

function installMemoryStorage(): void {
  const store = new Map<string, string>();
  Object.defineProperty(globalThis, 'localStorage', {
    configurable: true,
    value: {
      getItem: (k: string) => store.get(k) ?? null,
      setItem: (k: string, v: string) => {
        store.set(k, v);
      },
      removeItem: (k: string) => {
        store.delete(k);
      },
      clear: () => store.clear(),
    },
  });
}

const SAMPLE_CHAMPS: ChampionSummary[] = [
  { id: 'Zed', key: 238, name: 'Zed', title: '', tags: [], image: 'img/champion/Zed.png' },
  { id: 'Ahri', key: 103, name: 'Ahri', title: '', tags: [], image: 'img/champion/Ahri.png' },
  {
    id: 'Kindred',
    key: 203,
    name: 'Kindred',
    title: '',
    tags: [],
    image: 'img/champion/Kindred.png',
  },
  { id: 'Aatrox', key: 266, name: 'Aatrox', title: '', tags: [], image: 'img/champion/Aatrox.png' },
];

describe('favorites store', () => {
  beforeEach(() => {
    installMemoryStorage();
    clearFavorites();
  });

  it('toggles and persists favorite champions in localStorage', () => {
    expect(toggleFavorite(203)).toBe(true);
    expect(toggleFavorite(238)).toBe(true);
    expect(JSON.parse(localStorage.getItem(FAVORITES_STORAGE_KEY)!)).toEqual([203, 238]);

    reloadFavoritesFromStorage();
    expect(favoriteChampionIds.value).toEqual([203, 238]);

    expect(toggleFavorite(203)).toBe(false);
    expect(favoriteChampionIds.value).toEqual([238]);
  });

  it('pins favorites to the top keeping alphabetical Spanish order', () => {
    const sorted = sortChampionsWithFavorites(SAMPLE_CHAMPS, [238, 203]);
    expect(sorted.map((c) => c.id)).toEqual(['Kindred', 'Zed', 'Aatrox', 'Ahri']);
  });
});
