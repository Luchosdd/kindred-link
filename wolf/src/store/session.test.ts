import { describe, expect, it, vi } from 'vitest';
import type { KindredState } from '../net/types';
import {
  commandNotice,
  handleConnectionStatusChange,
  isGuardStillValid,
  isStale,
  shouldIgnoreStaleSnapshot,
  shouldReloadCatalog,
  STALE_THRESHOLD_MS,
  unpairDevice,
} from './session';

function makeChampSelectState(overrides?: Partial<KindredState['champSelect']>): KindredState {
  return {
    seq: 5,
    serverTimeMs: 1_000_000,
    lcuConnected: true,
    clientVersion: '16.24.848.5056',
    ddragonVersion: '16.24.1',
    locale: 'es_MX',
    phase: 'ChampSelect',
    availableQueues: [],
    receivedInvitations: [],
    lobby: null,
    readyCheck: null,
    champSelect: {
      localCellId: 2,
      isCustomGame: false,
      isAram: false,
      benchEnabled: false,
      rerollsRemaining: 0,
      benchChampionIds: [],
      phase: 'BAN_PICK',
      endsAtMs: 1_030_000,
      timeLeftMs: 30_000,
      myTeam: [],
      theirTeam: [],
      actions: [
        {
          id: 11,
          actorCellId: 2,
          actionType: 'pick',
          championId: 0,
          completed: false,
          isInProgress: true,
          isAllyAction: true,
        },
        {
          id: 12,
          actorCellId: 3,
          actionType: 'pick',
          championId: 0,
          completed: false,
          isInProgress: true,
          isAllyAction: true,
        },
        {
          id: 13,
          actorCellId: 2,
          actionType: 'ban',
          championId: 157,
          completed: true,
          isInProgress: false,
          isAllyAction: true,
        },
      ],
      bans: { myTeamBans: [], theirTeamBans: [] },
      swaps: [],
      pickableChampionIds: [203],
      bannableChampionIds: [157],
      ...overrides,
    },
    runes: { currentPageId: null, pages: [] },
  };
}

describe('isGuardStillValid (real-confirmation turn guard)', () => {
  it('accepts matching phase and active local turn', () => {
    const state = makeChampSelectState();
    expect(
      isGuardStillValid(state, { expectedPhase: 'ChampSelect', expectedActionId: 11 }),
    ).toEqual({ ok: true });
  });

  it('discards taps when phase changed', () => {
    const state = makeChampSelectState();
    state.phase = 'InProgress';
    const check = isGuardStillValid(state, { expectedPhase: 'ChampSelect' });
    expect(check.ok).toBe(false);
  });

  it('discards taps when action is already completed or belongs to another player', () => {
    const state = makeChampSelectState();
    expect(isGuardStillValid(state, { expectedActionId: 12 }).ok).toBe(false);
    expect(isGuardStillValid(state, { expectedActionId: 13 }).ok).toBe(false);
    expect(isGuardStillValid(state, { expectedActionId: 999 }).ok).toBe(false);
  });

  it('discards taps when LoL is disconnected', () => {
    const state = makeChampSelectState();
    state.lcuConnected = false;
    expect(isGuardStillValid(state).ok).toBe(false);
  });
});

describe('unpairDevice cleanup', () => {
  it('clears transient commandNotice on unpair', () => {
    commandNotice.value = { tone: 'warn', text: 'Aviso temporal' };
    unpairDevice('Sesión revocada');
    expect(commandNotice.value).toBeNull();
  });

  it('reloads Data Dragon catalog when patch version or locale changes', () => {
    const state = makeChampSelectState();
    state.ddragonVersion = '16.24.1';
    state.locale = 'es_MX';
    const baseCat = {
      version: '16.24.1',
      locale: 'es_MX',
      champions: [],
      spells: [],
      runeStyles: [],
    };
    expect(shouldReloadCatalog(null, state)).toBe(true);
    expect(shouldReloadCatalog(baseCat, state)).toBe(false);
    expect(shouldReloadCatalog(baseCat, { ...state, ddragonVersion: '16.25.1' })).toBe(true);
    expect(shouldReloadCatalog(baseCat, { ...state, locale: 'es_AR' })).toBe(true);
  });
});

describe('stale connection guard', () => {
  it('marks state stale after 3s without live connection and clears on recovery', () => {
    vi.useFakeTimers();
    handleConnectionStatusChange('live');
    expect(isStale.value).toBe(false);

    handleConnectionStatusChange('syncing');
    vi.advanceTimersByTime(STALE_THRESHOLD_MS - 1);
    expect(isStale.value).toBe(false);

    vi.advanceTimersByTime(1);
    expect(isStale.value).toBe(true);

    handleConnectionStatusChange('live');
    expect(isStale.value).toBe(false);
    vi.useRealTimers();
  });
});

describe('shouldIgnoreStaleSnapshot', () => {
  it('ignores out-of-order lower seq within the same server run', () => {
    const prev = { ...makeChampSelectState(), seq: 12, serverTimeMs: 1_000_000, phase: 'Lobby' as const };
    const older = { ...prev, seq: 11, serverTimeMs: 1_000_200, phase: 'None' as const };
    expect(shouldIgnoreStaleSnapshot(prev, older)).toBe(true);
  });

  it('accepts equal or newer seq snapshots', () => {
    const prev = { ...makeChampSelectState(), seq: 12, serverTimeMs: 1_000_000 };
    expect(shouldIgnoreStaleSnapshot(prev, { ...prev, seq: 12, serverTimeMs: 1_000_010 })).toBe(false);
    expect(shouldIgnoreStaleSnapshot(prev, { ...prev, seq: 13, serverTimeMs: 1_000_010 })).toBe(false);
  });

  it('accepts restarted seq after serverTimeMs advances beyond 1500ms', () => {
    const prev = { ...makeChampSelectState(), seq: 42, serverTimeMs: 1_000_000 };
    const restarted = { ...prev, seq: 1, serverTimeMs: 1_002_000 };
    expect(shouldIgnoreStaleSnapshot(prev, restarted)).toBe(false);
  });
});
