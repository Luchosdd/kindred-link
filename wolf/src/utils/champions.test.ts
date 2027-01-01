import { describe, expect, it } from 'vitest';
import type { ChampionSummary, ChampSelectState, SpellSummary } from '../net/types';
import {
  computeDraftRolePair,
  computePickedChampionIds,
  computeTurnStatus,
  filterAndSortChampions,
  filterStandardSpells,
  formatMmSs,
  getQueueDisplay,
  groupArenaRivalTeams,
  normalizeSearch,
  orderRecommendedSpells,
  pickRandomSkinId,
  sanitizeAllowedChampionIds,
} from './champions';

const CHAMPS: ChampionSummary[] = [
  {
    id: 'KaiSa',
    key: 145,
    name: "Kai'Sa",
    title: '',
    tags: ['Marksman', 'Assassin'],
    image: 'img/champion/Kaisa.png',
  },
  {
    id: 'Kindred',
    key: 203,
    name: 'Kindred',
    title: '',
    tags: ['Marksman'],
    image: 'img/champion/Kindred.png',
  },
  {
    id: 'Ahri',
    key: 103,
    name: 'Ahri',
    title: '',
    tags: ['Mage', 'Assassin'],
    image: 'img/champion/Ahri.png',
  },
  {
    id: 'AurelionSol',
    key: 136,
    name: 'Aurelion Sol',
    title: '',
    tags: ['Mage'],
    image: 'img/champion/AurelionSol.png',
  },
];

describe('champions utils', () => {
  it('normalizes diacritics and punctuation for instant search', () => {
    expect(normalizeSearch("Kai'Sa")).toBe('kaisa');
    expect(normalizeSearch('Áuréliön Sól')).toBe('aurelionsol');
  });

  it('filters by query, tag, allowedIds and pins favorites first', () => {
    const kaisa = filterAndSortChampions(CHAMPS, {
      query: 'kaisa',
      tag: null,
      favorites: [],
      onlyFavorites: false,
    });
    expect(kaisa.map((c) => c.id)).toEqual(['KaiSa']);

    const marksmen = filterAndSortChampions(CHAMPS, {
      query: '',
      tag: 'Marksman',
      favorites: [203],
      onlyFavorites: false,
    });
    expect(marksmen.map((c) => c.id)).toEqual(['Kindred', 'KaiSa']);

    const onlyFavs = filterAndSortChampions(CHAMPS, {
      query: '',
      tag: null,
      favorites: [103],
      onlyFavorites: true,
    });
    expect(onlyFavs.map((c) => c.id)).toEqual(['Ahri']);

    const restricted = filterAndSortChampions(CHAMPS, {
      query: '',
      tag: null,
      favorites: [203],
      onlyFavorites: false,
      allowedIds: new Set([103, 136]),
    });
    expect(restricted.map((c) => c.id)).toEqual(['Ahri', 'AurelionSol']);
  });

  it('computes valid Draft role pairs including swaps and FILL', () => {
    expect(computeDraftRolePair('MIDDLE', 'TOP', 'first', 'FILL')).toEqual({
      firstPreference: 'FILL',
      secondPreference: 'UNSELECTED',
    });
    expect(computeDraftRolePair('MIDDLE', 'TOP', 'first', 'TOP')).toEqual({
      firstPreference: 'TOP',
      secondPreference: 'MIDDLE',
    });
    expect(computeDraftRolePair('JUNGLE', 'BOTTOM', 'second', 'JUNGLE')).toEqual({
      firstPreference: 'BOTTOM',
      secondPreference: 'JUNGLE',
    });
  });

  it('filters classic vs ARAM summoner spells and formats timers', () => {
    const spells: SpellSummary[] = [
      { id: 'Flash', key: 4, name: 'Destello', description: '', image: '', modes: [] },
      { id: 'Smite', key: 11, name: 'Castigo', description: '', image: '', modes: [] },
      { id: 'Snowball', key: 32, name: 'Marca', description: '', image: '', modes: [] },
    ];
    expect(filterStandardSpells(spells, false).map((s) => s.key)).toEqual([4, 11]);
    expect(filterStandardSpells(spells, true).map((s) => s.key)).toEqual([4, 32]);
    expect(formatMmSs(125)).toBe('2:05');
    expect(formatMmSs(-3)).toBe('0:00');
  });

  it('maps queue IDs to readable Spanish names and map subtitles', () => {
    expect(getQueueDisplay(420, 'CLASSIC')).toEqual({
      title: 'Clasificatoria Solo/Dúo',
      subtitle: 'Grieta del Invocador',
    });
    expect(getQueueDisplay(400, 'CLASSIC')).toEqual({
      title: 'Normal Reclutamiento',
      subtitle: 'Grieta del Invocador',
    });
    expect(getQueueDisplay(440, 'CLASSIC')).toEqual({
      title: 'Clasificatoria Flexible',
      subtitle: 'Grieta del Invocador',
    });
    expect(getQueueDisplay(450, 'ARAM')).toEqual({
      title: 'ARAM',
      subtitle: 'Abismo de los Lamentos',
    });
    expect(getQueueDisplay(480, 'SWIFTPLAY')).toEqual({
      title: 'Partida Casual',
      subtitle: 'Grieta del Invocador',
    });
  });

  it('ignores sentinel [-1] or empty ban/pick lists from LCU', () => {
    expect(sanitizeAllowedChampionIds([], 20)).toBeNull();
    expect(sanitizeAllowedChampionIds([-1], 20)).toBeNull();
    expect(sanitizeAllowedChampionIds([-1, 0, 203], 20)).toBeNull();
    const valid = sanitizeAllowedChampionIds([203, 103, -1], 1);
    expect(valid).toEqual(new Set([203, 103]));
  });

  it('allows rival picks in Arena while blocking own teammates', () => {
    const baseCs: ChampSelectState = {
      localCellId: 0,
      isCustomGame: false,
      isAram: false,
      isArena: false,
      allowDuplicatePicks: false,
      benchEnabled: false,
      rerollsRemaining: 0,
      benchChampionIds: [],
      phase: 'BAN_PICK',
      endsAtMs: 0,
      timeLeftMs: 0,
      myTeam: [
        { cellId: 0, slotIndex: 1, teamId: 1, assignedPosition: '', championId: 0, championPickIntent: 0, selectedSkinId: 0, spell1Id: 0, spell2Id: 0, isLocalPlayer: true },
        { cellId: 1, slotIndex: 2, teamId: 1, assignedPosition: '', championId: 103, championPickIntent: 0, selectedSkinId: 0, spell1Id: 0, spell2Id: 0, isLocalPlayer: false },
      ],
      theirTeam: [
        { cellId: 2, slotIndex: 1, teamId: 2, assignedPosition: '', championId: 203, championPickIntent: 0, selectedSkinId: 0, spell1Id: 0, spell2Id: 0, isLocalPlayer: false },
        { cellId: 3, slotIndex: 2, teamId: 2, assignedPosition: '', championId: 145, championPickIntent: 0, selectedSkinId: 0, spell1Id: 0, spell2Id: 0, isLocalPlayer: false },
      ],
      actions: [],
      bans: { myTeamBans: [], theirTeamBans: [] },
      swaps: [],
      pickableChampionIds: [],
      bannableChampionIds: [],
    };

    expect(computePickedChampionIds(baseCs, false)).toEqual(new Set([103, 203, 145]));
    expect(computePickedChampionIds({ ...baseCs, isArena: true }, false)).toEqual(new Set([103]));
    expect(computePickedChampionIds({ ...baseCs, isArena: true }, true)).toEqual(new Set());
  });

  it('groups Arena rival teams by teamId or falls back to ally-sized chunks', () => {
    const withIds = [
      { cellId: 2, slotIndex: 1, teamId: 2, assignedPosition: '', championId: 1, championPickIntent: 0, selectedSkinId: 0, spell1Id: 0, spell2Id: 0, isLocalPlayer: false },
      { cellId: 3, slotIndex: 2, teamId: 2, assignedPosition: '', championId: 2, championPickIntent: 0, selectedSkinId: 0, spell1Id: 0, spell2Id: 0, isLocalPlayer: false },
      { cellId: 4, slotIndex: 3, teamId: 3, assignedPosition: '', championId: 3, championPickIntent: 0, selectedSkinId: 0, spell1Id: 0, spell2Id: 0, isLocalPlayer: false },
      { cellId: 5, slotIndex: 4, teamId: 3, assignedPosition: '', championId: 4, championPickIntent: 0, selectedSkinId: 0, spell1Id: 0, spell2Id: 0, isLocalPlayer: false },
    ];
    const g1 = groupArenaRivalTeams(withIds, 2);
    expect(g1.map((g) => g.teamLabel)).toEqual(['Equipo 2', 'Equipo 3']);
    expect(g1[0].members.map((m) => m.championId)).toEqual([1, 2]);
    expect(g1[1].members.map((m) => m.championId)).toEqual([3, 4]);

    const withoutIds = withIds.map((p) => ({ ...p, teamId: 0 }));
    const g2 = groupArenaRivalTeams(withoutIds, 2);
    expect(g2.map((g) => g.teamLabel)).toEqual(['Equipo 2', 'Equipo 3']);
    expect(g2[0].members.length).toBe(2);
    expect(g2[1].members.length).toBe(2);
  });

  it('orders recommended summoner spells according to Flash slot preference', () => {
    // Flash = 4, Ignite = 14, Ghost = 6, Smite = 11, Teleport = 12
    expect(orderRecommendedSpells([4, 14], 'auto', { spell1Id: 4, spell2Id: 12 })).toEqual([4, 14]);
    expect(orderRecommendedSpells([4, 14], 'auto', { spell1Id: 12, spell2Id: 4 })).toEqual([14, 4]);
    expect(orderRecommendedSpells([14, 4], 'auto', { spell1Id: 4, spell2Id: 12 })).toEqual([4, 14]);
    expect(orderRecommendedSpells([4, 14], 'auto', { spell1Id: 6, spell2Id: 11 })).toEqual([4, 14]);
    expect(orderRecommendedSpells([4, 14], 'auto', null)).toEqual([4, 14]);
    expect(orderRecommendedSpells([14, 4], 'd', { spell1Id: 12, spell2Id: 4 })).toEqual([4, 14]);
    expect(orderRecommendedSpells([4, 14], 'f', { spell1Id: 4, spell2Id: 12 })).toEqual([14, 4]);
    expect(orderRecommendedSpells([6, 11], 'f', { spell1Id: 12, spell2Id: 4 })).toEqual([6, 11]);
    expect(orderRecommendedSpells([4], 'f', { spell1Id: 12, spell2Id: 4 })).toEqual([4]);
  });

  it('computes anonymized turn status and remaining rounds in Champ Select', () => {
    const baseCs: ChampSelectState = {
      localCellId: 0,
      isCustomGame: false,
      isAram: false,
      benchEnabled: false,
      rerollsRemaining: 0,
      benchChampionIds: [],
      phase: 'BAN_PICK',
      endsAtMs: 0,
      timeLeftMs: 0,
      myTeam: [
        { cellId: 0, slotIndex: 1, assignedPosition: 'MIDDLE', championId: 0, championPickIntent: 0, selectedSkinId: 0, spell1Id: 4, spell2Id: 14, isLocalPlayer: true },
        { cellId: 1, slotIndex: 2, assignedPosition: 'TOP', championId: 0, championPickIntent: 0, selectedSkinId: 0, spell1Id: 4, spell2Id: 12, isLocalPlayer: false },
      ],
      theirTeam: [
        { cellId: 5, slotIndex: 1, assignedPosition: '', championId: 0, championPickIntent: 0, selectedSkinId: 0, spell1Id: 0, spell2Id: 0, isLocalPlayer: false },
        { cellId: 6, slotIndex: 2, assignedPosition: '', championId: 0, championPickIntent: 0, selectedSkinId: 0, spell1Id: 0, spell2Id: 0, isLocalPlayer: false },
      ],
      actions: [],
      bans: { myTeamBans: [], theirTeamBans: [] },
      swaps: [],
      pickableChampionIds: [],
      bannableChampionIds: [],
    };

    expect(computeTurnStatus({ ...baseCs, phase: 'PLANNING' }).kind).toBe('planning');
    expect(computeTurnStatus({ ...baseCs, phase: 'FINALIZATION' }).kind).toBe('finalization');

    const myTurn = computeTurnStatus({
      ...baseCs,
      actions: [{ id: 1, turnIndex: 0, actorCellId: 0, actionType: 'ban', championId: 0, completed: false, isInProgress: true, isAllyAction: true }],
    });
    expect(myTurn.kind).toBe('myTurn');
    expect(myTurn.isBan).toBe(true);

    const nextUp = computeTurnStatus({
      ...baseCs,
      actions: [
        { id: 1, turnIndex: 1, actorCellId: 5, actionType: 'pick', championId: 0, completed: false, isInProgress: true, isAllyAction: false },
        { id: 2, turnIndex: 1, actorCellId: 6, actionType: 'pick', championId: 0, completed: false, isInProgress: true, isAllyAction: false },
        { id: 3, turnIndex: 2, actorCellId: 0, actionType: 'pick', championId: 0, completed: false, isInProgress: false, isAllyAction: true },
      ],
    });
    expect(nextUp.kind).toBe('nextUp');
    expect(nextUp.badge).toBe('¡Siguiente turno sos vos!');
    expect(nextUp.detail).toBe('Ahora: Equipo enemigo eligiendo');

    const waiting = computeTurnStatus({
      ...baseCs,
      actions: [
        { id: 1, turnIndex: 1, actorCellId: 1, actionType: 'pick', championId: 0, completed: false, isInProgress: true, isAllyAction: true },
        { id: 2, turnIndex: 2, actorCellId: 5, actionType: 'pick', championId: 0, completed: false, isInProgress: false, isAllyAction: false },
        { id: 3, turnIndex: 3, actorCellId: 0, actionType: 'pick', championId: 0, completed: false, isInProgress: false, isAllyAction: true },
      ],
    });
    expect(waiting.kind).toBe('waiting');
    expect(waiting.badge).toBe('Te toca en 2 turnos');
    expect(waiting.detail).toBe('Ahora: Aliado 2 eligiendo');

    const done = computeTurnStatus({
      ...baseCs,
      actions: [
        { id: 1, turnIndex: 1, actorCellId: 0, actionType: 'pick', championId: 103, completed: true, isInProgress: false, isAllyAction: true },
        { id: 2, turnIndex: 2, actorCellId: 5, actionType: 'pick', championId: 0, completed: false, isInProgress: true, isAllyAction: false },
      ],
    });
    expect(done.kind).toBe('done');
    expect(done.detail).toBe('Ahora: Equipo enemigo eligiendo');
  });

  it('picks a random owned skin or chroma avoiding the currently selected one', () => {
    const skins = [
      { id: 203000, championId: 203, skinNum: 0, name: 'Kindred', isBase: true, chromas: [] },
      {
        id: 203001,
        championId: 203,
        skinNum: 1,
        name: 'Fuego Sombrío',
        isBase: false,
        chromas: [
          { id: 203002, name: 'Rubí', colors: ['#ff0000'] },
          { id: 203003, name: 'Obsidiana', colors: ['#111111'] },
        ],
      },
    ];
    expect(pickRandomSkinId([], 0)).toBeNull();
    expect(pickRandomSkinId([skins[0]], 203000)).toBe(203000);
    expect(pickRandomSkinId(skins, 203000, () => 0)).toBe(203001);
    expect(pickRandomSkinId(skins, 203000, () => 0.99)).toBe(203003);
    expect(pickRandomSkinId(skins, 203001, () => 0)).toBe(203000);
  });
});
