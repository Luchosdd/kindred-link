import type {
  ChampionSummary,
  ChampSelectPlayer,
  ChampSelectState,
  QueueOption,
  SpellSummary,
} from '../net/types';
import { sortChampionsWithFavorites } from '../store/favorites';

export interface RoleOption {
  code: string;
  label: string;
  shortLabel: string;
}

export const ROLE_OPTIONS: RoleOption[] = [
  { code: 'TOP', label: 'Top', shortLabel: 'Top' },
  { code: 'JUNGLE', label: 'Jungla', shortLabel: 'Jungla' },
  { code: 'MIDDLE', label: 'Mid', shortLabel: 'Mid' },
  { code: 'BOTTOM', label: 'Bot', shortLabel: 'Bot' },
  { code: 'UTILITY', label: 'Soporte', shortLabel: 'Sup' },
  { code: 'FILL', label: 'Comodín', shortLabel: 'Fill' },
];

const QUEUE_DISPLAY_MAP: Record<number, { title: string; subtitle: string }> = {
  400: { title: 'Normal Reclutamiento', subtitle: 'Grieta del Invocador' },
  420: { title: 'Clasificatoria Solo/Dúo', subtitle: 'Grieta del Invocador' },
  430: { title: 'Normal a Ciegas', subtitle: 'Grieta del Invocador' },
  440: { title: 'Clasificatoria Flexible', subtitle: 'Grieta del Invocador' },
  450: { title: 'ARAM', subtitle: 'Abismo de los Lamentos' },
  480: { title: 'Partida Casual', subtitle: 'Grieta del Invocador' },
  490: { title: 'Partida Rápida', subtitle: 'Grieta del Invocador' },
  1700: { title: 'Arena', subtitle: 'Anillos de Ira' },
  1750: { title: 'Arena', subtitle: 'Anillos de Ira' },
  2400: { title: 'ARAM: Caos', subtitle: 'Abismo de los Lamentos' },
  4320: { title: 'Jade', subtitle: 'Grieta del Invocador' },
};

export function getQueueDisplay(
  queueId: number,
  gameMode: string,
  availableQueues?: QueueOption[],
): { title: string; subtitle: string } {
  const mapped = QUEUE_DISPLAY_MAP[queueId];
  if (mapped) {
    return mapped;
  }

  const fromApi = availableQueues?.find((q) => q.id === queueId);
  const modeUpper = (gameMode || fromApi?.gameMode || '').toUpperCase();
  const subtitle =
    modeUpper === 'ARAM' || modeUpper === 'KIWI'
      ? 'Abismo de los Lamentos'
      : modeUpper === 'CHERRY'
        ? 'Anillos de Ira'
        : 'Grieta del Invocador';

  const title = fromApi?.name || (queueId > 0 ? `Cola ${queueId}` : gameMode || 'Lobby');
  return { title, subtitle };
}

export const SWIFTPLAY_ROLE_OPTIONS: RoleOption[] = ROLE_OPTIONS.filter((r) => r.code !== 'FILL');

export const CHAMPION_TAG_FILTERS: Array<{ code: string; label: string }> = [
  { code: 'Fighter', label: 'Luchador' },
  { code: 'Mage', label: 'Mago' },
  { code: 'Assassin', label: 'Asesino' },
  { code: 'Marksman', label: 'Tirador' },
  { code: 'Tank', label: 'Tanque' },
  { code: 'Support', label: 'Soporte' },
];

const CLASSIC_SPELL_KEYS = new Set([1, 3, 4, 6, 7, 11, 12, 14, 21]);
const ARAM_SPELL_KEYS = new Set([1, 3, 4, 6, 7, 13, 14, 21, 32]);

export function roleLabelEs(code: string): string {
  if (!code || code === 'UNSELECTED') {
    return 'Sin elegir';
  }
  const normalized = code.toUpperCase();
  return ROLE_OPTIONS.find((r) => r.code === normalized)?.label ?? code;
}

/**
 * Normaliza cadenas eliminando tildes, espacios y puntuación para búsqueda rápida
 * (`"kaisa"` coincide con `"Kai'Sa"`, `"nunu"` con `"Nunu y Willump"`).
 */
export function normalizeSearch(text: string): string {
  return text
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[^a-z0-9]/g, '');
}

export interface ChampionFilterOptions {
  query: string;
  tag: string | null;
  favorites: ReadonlySet<number> | readonly number[];
  onlyFavorites: boolean;
  allowedIds?: ReadonlySet<number> | null;
}

export function filterAndSortChampions(
  champions: ChampionSummary[],
  opts: ChampionFilterOptions,
): ChampionSummary[] {
  const favSet = opts.favorites instanceof Set ? opts.favorites : new Set(opts.favorites);
  const q = normalizeSearch(opts.query);

  const filtered = champions.filter((champ) => {
    if (opts.allowedIds && opts.allowedIds.size > 0 && !opts.allowedIds.has(champ.key)) {
      return false;
    }
    if (opts.onlyFavorites && !favSet.has(champ.key)) {
      return false;
    }
    if (opts.tag && !champ.tags.includes(opts.tag)) {
      return false;
    }
    if (q) {
      const hayName = normalizeSearch(champ.name);
      const hayId = normalizeSearch(champ.id);
      if (!hayName.includes(q) && !hayId.includes(q)) {
        return false;
      }
    }
    return true;
  });

  return sortChampionsWithFavorites(filtered, favSet);
}

/**
 * Calcula un par válido de roles Draft/Ranked:
 * - Si el rol primario es `FILL`, el secundario pasa a `UNSELECTED`.
 * - Si se elige el mismo rol ya asignado al otro slot, los intercambia.
 */
export function computeDraftRolePair(
  currentFirst: string,
  currentSecond: string,
  slot: 'first' | 'second',
  nextRole: string,
): { firstPreference: string; secondPreference: string } {
  const first = (currentFirst || 'UNSELECTED').toUpperCase();
  const second = (currentSecond || 'UNSELECTED').toUpperCase();
  const next = nextRole.toUpperCase();

  if (slot === 'first') {
    if (next === 'FILL') {
      return { firstPreference: 'FILL', secondPreference: 'UNSELECTED' };
    }
    if (next === second) {
      return { firstPreference: next, secondPreference: first === 'FILL' ? 'UNSELECTED' : first };
    }
    return { firstPreference: next, secondPreference: second === 'FILL' ? 'UNSELECTED' : second };
  }

  // slot === 'second'
  if (first === 'FILL') {
    return { firstPreference: next, secondPreference: 'UNSELECTED' };
  }
  if (next === 'FILL') {
    return { firstPreference: first, secondPreference: 'FILL' };
  }
  if (next === first) {
    return { firstPreference: second === 'UNSELECTED' ? first : second, secondPreference: next };
  }
  return { firstPreference: first, secondPreference: next };
}

export function filterStandardSpells(spells: SpellSummary[], isAram: boolean): SpellSummary[] {
  const allow = isAram ? ARAM_SPELL_KEYS : CLASSIC_SPELL_KEYS;
  return spells.filter((s) => allow.has(s.key));
}

/**
 * Filtra IDs positivos y descarta listas incompletas o sentinela (`[-1]`, `[]`)
 * que la LCU suele devolver al inicio de Champ Select antes de la fase de baneos.
 */
export function sanitizeAllowedChampionIds(
  ids: readonly number[],
  minValidCount: number,
): Set<number> | null {
  const valid = ids.filter((id) => Number.isInteger(id) && id > 0);
  if (valid.length < minValidCount) {
    return null;
  }
  return new Set(valid);
}

/**
 * Calcula los campeones que no pueden volver a elegirse en Champ Select.
 * En Arena (o cuando `allowDuplicatePicks` es true) solo bloquea los picks de tu propio equipo.
 */
export function computePickedChampionIds(
  cs: ChampSelectState,
  isBanTurn: boolean,
): Set<number> {
  const set = new Set<number>();
  if (isBanTurn) {
    return set;
  }
  for (const p of cs.myTeam) {
    if (p.championId > 0 && !p.isLocalPlayer) {
      set.add(p.championId);
    }
  }
  if (!cs.isArena && !cs.allowDuplicatePicks) {
    for (const p of cs.theirTeam) {
      if (p.championId > 0) {
        set.add(p.championId);
      }
    }
  }
  return set;
}

/**
 * Agrupa los rivales de Arena en subequipos (dúos o tríos) usando `teamId` si está disponible
 * o dividiendo por bloques del tamaño del equipo aliado.
 */
export function groupArenaRivalTeams(
  theirTeam: ChampSelectPlayer[],
  allyTeamSize: number,
): Array<{ teamLabel: string; members: ChampSelectPlayer[] }> {
  if (theirTeam.length === 0) {
    return [];
  }

  const distinctTeamIds = new Set(
    theirTeam.map((p) => p.teamId ?? 0).filter((id) => id > 0),
  );

  if (distinctTeamIds.size > 1) {
    const groups = new Map<number, ChampSelectPlayer[]>();
    for (const p of theirTeam) {
      const key = p.teamId && p.teamId > 0 ? p.teamId : 0;
      const list = groups.get(key) ?? [];
      list.push(p);
      groups.set(key, list);
    }
    return Array.from(groups.values()).map((members, idx) => ({
      teamLabel: `Equipo ${idx + 2}`,
      members,
    }));
  }

  const chunkSize = Math.max(2, allyTeamSize || 2);
  const out: Array<{ teamLabel: string; members: ChampSelectPlayer[] }> = [];
  for (let i = 0; i < theirTeam.length; i += chunkSize) {
    out.push({
      teamLabel: `Equipo ${out.length + 2}`,
      members: theirTeam.slice(i, i + chunkSize),
    });
  }
  return out;
}

export function formatMmSs(totalSecs: number): string {
  const safe = Math.max(0, Math.floor(totalSecs));
  const mins = Math.floor(safe / 60);
  const secs = safe % 60;
  return `${mins}:${secs.toString().padStart(2, '0')}`;
}
