import { describe, expect, it } from 'vitest';
import type { RuneStyleSummary } from '../net/types';
import {
  buildDefaultSelection,
  isValidRuneSelection,
  toggleSecondaryPerk,
} from './runes';

const PRECISION: RuneStyleSummary = {
  id: 8000,
  key: 'Precision',
  name: 'Precisión',
  icon: 'img/perk-images/Styles/7201_Precision.png',
  slots: [
    [{ id: 8005, key: 'PtA', name: 'Estrategia ofensiva', icon: '' }],
    [
      { id: 9101, key: 'Absorb', name: 'Absorción vital', icon: '' },
      { id: 9111, key: 'Triumph', name: 'Triunfo', icon: '' },
    ],
    [
      { id: 9104, key: 'Alacrity', name: 'Presteza', icon: '' },
      { id: 9103, key: 'Bloodline', name: 'Linaje', icon: '' },
    ],
    [
      { id: 8014, key: 'Coup', name: 'Golpe de gracia', icon: '' },
      { id: 8299, key: 'LastStand', name: 'Último esfuerzo', icon: '' },
    ],
  ],
};

const DOMINATION: RuneStyleSummary = {
  id: 8100,
  key: 'Domination',
  name: 'Dominación',
  icon: 'img/perk-images/Styles/7200_Domination.png',
  slots: [
    [{ id: 8112, key: 'Electrocute', name: 'Electrocutar', icon: '' }],
    [
      { id: 8126, key: 'CheapShot', name: 'Golpe bajo', icon: '' },
      { id: 8143, key: 'SuddenImpact', name: 'Impacto súbito', icon: '' },
    ],
    [{ id: 8137, key: 'SixthSense', name: 'Sexto sentido', icon: '' }],
    [
      { id: 8106, key: 'UltimateHunter', name: 'Cazador definitivo', icon: '' },
      { id: 8105, key: 'Relentless', name: 'Cazador implacable', icon: '' },
    ],
  ],
};

describe('runes utils', () => {
  it('replaces same-row rune and shifts oldest row when picking a 3rd row in secondary tree', () => {
    expect(toggleSecondaryPerk(DOMINATION, [8126, 8137], 8143)).toEqual([8143, 8137]);
    expect(toggleSecondaryPerk(DOMINATION, [8143, 8137], 8106)).toEqual([8137, 8106]);
    expect(toggleSecondaryPerk(DOMINATION, [8137, 8106], 8105)).toEqual([8137, 8105]);
  });

  it('builds and validates a 9-perk default rune selection', () => {
    const perks = buildDefaultSelection(PRECISION, DOMINATION);
    expect(perks).toHaveLength(9);
    expect(isValidRuneSelection(8000, 8100, perks)).toBe(true);
    expect(isValidRuneSelection(8000, 8000, perks)).toBe(false);
    expect(isValidRuneSelection(8000, 8100, perks.slice(0, 8))).toBe(false);
  });
});
