import { useMemo, useState } from 'preact/hooks';
import { favoriteChampionIds, toggleFavorite } from '../store/favorites';
import { assetUrl, catalog } from '../store/session';
import { CHAMPION_TAG_FILTERS, filterAndSortChampions } from '../utils/champions';

interface ChampionPickerProps {
  selectedChampionId?: number;
  allowedIds?: ReadonlySet<number> | null;
  unavailableIds?: ReadonlySet<number> | null;
  bannedIds?: ReadonlySet<number> | null;
  pickedIds?: ReadonlySet<number> | null;
  crowdFavoriteIds?: ReadonlySet<number> | null;
  braveryChampionId?: number | null;
  showBravery?: boolean;
  disabled?: boolean;
  onSelect: (championId: number) => void;
}

export function ChampionPicker({
  selectedChampionId,
  allowedIds = null,
  unavailableIds = null,
  bannedIds = null,
  pickedIds = null,
  crowdFavoriteIds = null,
  braveryChampionId = null,
  showBravery = false,
  disabled = false,
  onSelect,
}: ChampionPickerProps) {
  const [query, setQuery] = useState('');
  const [activeTag, setActiveTag] = useState<string | null>(null);
  const [onlyFavorites, setOnlyFavorites] = useState(false);
  const [onlyCrowdFavs, setOnlyCrowdFavs] = useState(false);

  const champions = catalog.value?.champions ?? [];
  const favs = favoriteChampionIds.value;

  const list = useMemo(() => {
    const base = filterAndSortChampions(champions, {
      query,
      tag: activeTag,
      favorites: favs,
      onlyFavorites,
      allowedIds,
    });
    if (onlyCrowdFavs && crowdFavoriteIds && crowdFavoriteIds.size > 0) {
      return base.filter((c) => crowdFavoriteIds.has(c.key));
    }
    return base;
  }, [champions, query, activeTag, favs, onlyFavorites, onlyCrowdFavs, crowdFavoriteIds, allowedIds]);

  const favSet = useMemo(() => new Set(favs), [favs]);

  if (!catalog.value) {
    return <p class="muted">Cargando catálogo de campeones desde Lamb…</p>;
  }

  return (
    <div class="champ-picker">
      <div class="search-row">
        <input
          class="text-input search-input"
          type="search"
          placeholder="Buscar campeón (ej: Kindred, Kai'Sa)…"
          value={query}
          onInput={(e) => setQuery((e.currentTarget as HTMLInputElement).value)}
        />
        {query && (
          <button
            class="icon-btn"
            type="button"
            aria-label="Limpiar búsqueda"
            onClick={() => setQuery('')}
          >
            ✕
          </button>
        )}
      </div>

      {showBravery && braveryChampionId !== null && (
        <button
          type="button"
          class={`bravery-btn ${selectedChampionId === braveryChampionId ? 'selected' : ''}`}
          disabled={disabled}
          onClick={() => onSelect(braveryChampionId)}
        >
          <span class="bravery-dice" aria-hidden="true">🎲</span>
          <span class="bravery-copy">
            <strong>Valentía</strong>
            <span class="muted">Campeón aleatorio (Arena)</span>
          </span>
        </button>
      )}

      <div class="chip-scroll">
        <button
          type="button"
          class={`chip ${!activeTag && !onlyFavorites && !onlyCrowdFavs ? 'active' : ''}`}
          onClick={() => {
            setActiveTag(null);
            setOnlyFavorites(false);
            setOnlyCrowdFavs(false);
          }}
        >
          Todos
        </button>
        {crowdFavoriteIds && crowdFavoriteIds.size > 0 && (
          <button
            type="button"
            class={`chip ${onlyCrowdFavs ? 'active crowd' : ''}`}
            onClick={() => setOnlyCrowdFavs((v) => !v)}
          >
            🔥 Público ({crowdFavoriteIds.size})
          </button>
        )}
        <button
          type="button"
          class={`chip ${onlyFavorites ? 'active fav' : ''}`}
          onClick={() => setOnlyFavorites((v) => !v)}
        >
          ★ Mains ({favs.length})
        </button>
        {CHAMPION_TAG_FILTERS.map((tag) => (
          <button
            key={tag.code}
            type="button"
            class={`chip ${activeTag === tag.code ? 'active' : ''}`}
            onClick={() => setActiveTag((prev) => (prev === tag.code ? null : tag.code))}
          >
            {tag.label}
          </button>
        ))}
      </div>

      {list.length === 0 ? (
        <p class="muted center-text">No hay campeones que coincidan con el filtro.</p>
      ) : (
        <div class="champ-grid">
          {list.map((champ) => {
            const isFav = favSet.has(champ.key);
            const isCrowdFav = !isBanClass(bannedIds, champ.key) && (crowdFavoriteIds?.has(champ.key) ?? false);
            const isSelected = selectedChampionId === champ.key;
            const isBanned = bannedIds?.has(champ.key) ?? false;
            const isPicked = !isBanned && (pickedIds?.has(champ.key) ?? false);
            const isUnavailable = isBanned || isPicked || (unavailableIds?.has(champ.key) ?? false);
            const stateClass = isBanned
              ? 'banned'
              : isPicked
                ? 'picked'
                : isUnavailable
                  ? 'unavailable'
                  : '';
            return (
              <div
                key={champ.key}
                role="button"
                tabIndex={disabled || isUnavailable ? -1 : 0}
                class={`champ-card ${isSelected ? 'selected' : ''} ${isCrowdFav ? 'crowd-fav' : ''} ${stateClass}`}
                onClick={() => {
                  if (!disabled && !isUnavailable) {
                    onSelect(champ.key);
                  }
                }}
              >
                {isCrowdFav && (
                  <span class="crowd-fav-badge" title="Favorito del público">
                    🔥
                  </span>
                )}
                <button
                  type="button"
                  class={`fav-star ${isFav ? 'active' : ''}`}
                  aria-label={isFav ? `Quitar ${champ.name} de favoritos` : `Marcar ${champ.name} como favorito`}
                  onClick={(e) => {
                    e.stopPropagation();
                    toggleFavorite(champ.key);
                  }}
                >
                  {isFav ? '★' : '☆'}
                </button>
                <div class="champ-img-wrap">
                  <img
                    class="champ-img"
                    src={assetUrl(champ.image)}
                    alt={champ.name}
                    loading="lazy"
                  />
                  {isBanned && (
                    <svg class="champ-ban-slash" viewBox="0 0 52 52" aria-hidden="true">
                      <line x1="8" y1="8" x2="44" y2="44" stroke="#f43f5e" stroke-width="3" stroke-linecap="round" />
                      <line x1="44" y1="8" x2="8" y2="44" stroke="#f43f5e" stroke-width="2" stroke-opacity="0.45" stroke-linecap="round" />
                    </svg>
                  )}
                  {isPicked && <span class="champ-status-tag">Elegido</span>}
                </div>
                <span class="champ-name">{champ.name}</span>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}

function isBanClass(bannedIds: ReadonlySet<number> | null, id: number): boolean {
  return bannedIds?.has(id) ?? false;
}
