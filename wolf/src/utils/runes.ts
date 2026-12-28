import type { RunePerkSummary, RuneStyleSummary } from '../net/types';

export interface StatShardOption {
  id: number;
  label: string;
  short: string;
}

export interface StatShardRow {
  title: string;
  options: StatShardOption[];
}

export const STAT_SHARD_ROWS: StatShardRow[] = [
  {
    title: 'Ofensiva',
    options: [
      { id: 5008, label: 'Fuerza adaptable', short: '+9 Adapt.' },
      { id: 5005, label: 'Velocidad de ataque', short: '+10% VA' },
      { id: 5007, label: 'Aceleración de habilidad', short: '+8 AH' },
    ],
  },
  {
    title: 'Flexible',
    options: [
      { id: 5008, label: 'Fuerza adaptable', short: '+9 Adapt.' },
      { id: 5010, label: 'Velocidad de movimiento', short: '+2% VM' },
      { id: 5001, label: 'Vida progresiva', short: '+10–180 HP' },
    ],
  },
  {
    title: 'Defensiva',
    options: [
      { id: 5011, label: 'Vida fija', short: '+65 HP' },
      { id: 5013, label: 'Tenacidad y resistencia', short: '+10% Ten.' },
      { id: 5001, label: 'Vida progresiva', short: '+10–180 HP' },
    ],
  },
];

export function findPerkRowIndex(style: RuneStyleSummary, perkId: number): number {
  for (let i = 1; i < style.slots.length; i++) {
    if (style.slots[i].some((r) => r.id === perkId)) {
      return i;
    }
  }
  return -1;
}

/**
 * Aplica la regla oficial de Riot para la rama secundaria:
 * 2 runas pertenecientes a 2 filas distintas (entre slots[1..3]).
 */
export function toggleSecondaryPerk(
  style: RuneStyleSummary,
  currentPair: [number, number],
  chosenPerkId: number,
): [number, number] {
  const chosenRow = findPerkRowIndex(style, chosenPerkId);
  if (chosenRow === -1) {
    return currentPair;
  }

  const [first, second] = currentPair;
  if (first === chosenPerkId || second === chosenPerkId) {
    return currentPair;
  }

  const firstRow = findPerkRowIndex(style, first);
  const secondRow = findPerkRowIndex(style, second);

  if (firstRow === chosenRow) {
    return [chosenPerkId, second];
  }
  if (secondRow === chosenRow) {
    return [first, chosenPerkId];
  }

  // Si ya había 2 filas ocupadas, desplaza la más antigua.
  return [second, chosenPerkId];
}

export function defaultPrimaryPerks(style: RuneStyleSummary): [number, number, number, number] {
  return [
    style.slots[0]?.[0]?.id ?? 0,
    style.slots[1]?.[0]?.id ?? 0,
    style.slots[2]?.[0]?.id ?? 0,
    style.slots[3]?.[0]?.id ?? 0,
  ];
}

export function defaultSecondaryPerks(style: RuneStyleSummary): [number, number] {
  return [style.slots[1]?.[0]?.id ?? 0, style.slots[2]?.[0]?.id ?? 0];
}

export function buildDefaultSelection(
  primaryStyle: RuneStyleSummary,
  subStyle: RuneStyleSummary,
): number[] {
  return [...defaultPrimaryPerks(primaryStyle), ...defaultSecondaryPerks(subStyle), 5008, 5008, 5001];
}

export function isValidRuneSelection(
  primaryStyleId: number,
  subStyleId: number,
  perkIds: readonly number[],
): boolean {
  if (primaryStyleId <= 0 || subStyleId <= 0 || primaryStyleId === subStyleId) {
    return false;
  }
  if (perkIds.length !== 9) {
    return false;
  }
  return perkIds.every((id) => Number.isInteger(id) && id > 0);
}

export function findPerkById(
  styles: readonly RuneStyleSummary[],
  perkId: number,
): RunePerkSummary | null {
  for (const s of styles) {
    for (const slot of s.slots ?? []) {
      const found = slot.find((p) => p.id === perkId);
      if (found) return found;
    }
  }
  return null;
}
