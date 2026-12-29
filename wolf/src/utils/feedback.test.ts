import { describe, expect, it } from 'vitest';
import type { KindredState } from '../net/types';
import { detectFeedbackEvents } from './feedback';

function baseState(overrides?: Partial<KindredState>): KindredState {
  return {
    seq: 1,
    serverTimeMs: 1_000_000,
    lcuConnected: true,
    clientVersion: '16.24.848.5056',
    ddragonVersion: '16.24.1',
    locale: 'es_MX',
    phase: 'Lobby',
    availableQueues: [],
    receivedInvitations: [],
    lobby: null,
    readyCheck: null,
    champSelect: null,
    runes: { currentPageId: null, pages: [] },
    ...overrides,
  };
}

describe('detectFeedbackEvents', () => {
  it('stays silent on initial snapshot and non-target transitions', () => {
    const notified = new Set<number>();
    const rc = baseState({
      phase: 'ReadyCheck',
      readyCheck: { state: 'InProgress', playerResponse: 'None', timerSecs: 12, endsAtMs: 0, dodgeWarning: 'None' },
    });
    expect(detectFeedbackEvents(null, rc, notified)).toEqual([]);
    expect(detectFeedbackEvents(baseState(), baseState({ seq: 2 }), notified)).toEqual([]);
  });

  it('triggers matchFound, matchAccepted, and matchDeclined on exact transitions', () => {
    const notified = new Set<number>();
    const lobby = baseState({ phase: 'Matchmaking' });
    const rcOpen = baseState({
      phase: 'ReadyCheck',
      readyCheck: { state: 'InProgress', playerResponse: 'None', timerSecs: 12, endsAtMs: 0, dodgeWarning: 'None' },
    });
    const rcAccepted = baseState({
      phase: 'ReadyCheck',
      readyCheck: { state: 'InProgress', playerResponse: 'Accepted', timerSecs: 10, endsAtMs: 0, dodgeWarning: 'None' },
    });
    const rcDeclined = baseState({
      phase: 'ReadyCheck',
      readyCheck: { state: 'InProgress', playerResponse: 'Declined', timerSecs: 10, endsAtMs: 0, dodgeWarning: 'None' },
    });

    expect(detectFeedbackEvents(lobby, rcOpen, notified)).toEqual(['matchFound']);
    expect(detectFeedbackEvents(rcOpen, rcOpen, notified)).toEqual([]);
    expect(detectFeedbackEvents(rcOpen, rcAccepted, notified)).toEqual(['matchAccepted']);
    expect(detectFeedbackEvents(rcAccepted, rcAccepted, notified)).toEqual([]);
    expect(detectFeedbackEvents(rcOpen, rcDeclined, notified)).toEqual(['matchDeclined']);
  });

  it('triggers yourPickTurn once per pick action and stays silent on ban turns', () => {
    const notified = new Set<number>();
    const prev = baseState({ phase: 'ChampSelect' });
    const banTurn = baseState({
      phase: 'ChampSelect',
      champSelect: {
        localCellId: 2,
        isCustomGame: false,
        isAram: false,
        benchEnabled: false,
        rerollsRemaining: 0,
        benchChampionIds: [],
        phase: 'BAN_PICK',
        endsAtMs: 0,
        timeLeftMs: 25000,
        myTeam: [],
        theirTeam: [],
        actions: [
          {
            id: 1,
            actorCellId: 2,
            actionType: 'ban',
            championId: 0,
            completed: false,
            isInProgress: true,
            isAllyAction: true,
          },
        ],
        bans: { myTeamBans: [], theirTeamBans: [] },
        swaps: [],
        pickableChampionIds: [],
        bannableChampionIds: [],
      },
    });
    const pickTurn = baseState({
      phase: 'ChampSelect',
      champSelect: {
        ...banTurn.champSelect!,
        actions: [
          {
            id: 7,
            actorCellId: 2,
            actionType: 'pick',
            championId: 0,
            completed: false,
            isInProgress: true,
            isAllyAction: true,
          },
        ],
      },
    });

    expect(detectFeedbackEvents(prev, banTurn, notified)).toEqual([]);
    expect(detectFeedbackEvents(banTurn, pickTurn, notified)).toEqual(['yourPickTurn']);
    expect(detectFeedbackEvents(pickTurn, pickTurn, notified)).toEqual([]);
  });

  it('triggers actionConfirmed only when local pick or ban transitions to completed', () => {
    const notified = new Set<number>();
    const open = baseState({
      phase: 'ChampSelect',
      champSelect: {
        localCellId: 2,
        isCustomGame: false,
        isAram: false,
        benchEnabled: false,
        rerollsRemaining: 0,
        benchChampionIds: [],
        phase: 'BAN_PICK',
        endsAtMs: 0,
        timeLeftMs: 25000,
        myTeam: [],
        theirTeam: [],
        actions: [
          {
            id: 1,
            actorCellId: 2,
            actionType: 'ban',
            championId: 157,
            completed: false,
            isInProgress: true,
            isAllyAction: true,
          },
          {
            id: 2,
            actorCellId: 4,
            actionType: 'pick',
            championId: 103,
            completed: false,
            isInProgress: true,
            isAllyAction: true,
          },
        ],
        bans: { myTeamBans: [], theirTeamBans: [] },
        swaps: [],
        pickableChampionIds: [],
        bannableChampionIds: [],
      },
    });
    const otherDone = baseState({
      phase: 'ChampSelect',
      champSelect: {
        ...open.champSelect!,
        actions: [
          open.champSelect!.actions[0],
          { ...open.champSelect!.actions[1], completed: true, isInProgress: false },
        ],
      },
    });
    const ownDone = baseState({
      phase: 'ChampSelect',
      champSelect: {
        ...open.champSelect!,
        actions: [
          { ...open.champSelect!.actions[0], completed: true, isInProgress: false },
          otherDone.champSelect!.actions[1],
        ],
      },
    });

    expect(detectFeedbackEvents(open, otherDone, notified)).toEqual([]);
    expect(detectFeedbackEvents(otherDone, ownDone, notified)).toEqual(['actionConfirmed']);
    expect(detectFeedbackEvents(ownDone, ownDone, notified)).toEqual([]);
  });

  it('triggers invitationReceived once per new invitationId and stays silent on initial snapshot', () => {
    const notified = new Set<number>();
    const makeInvite = (invitationId: string) => ({
      invitationId,
      fromSummonerId: 10,
      fromName: 'Amigo#LAS',
      queueId: 420,
      queueName: 'Clasificatoria Solo/Dúo',
      gameMode: 'CLASSIC',
      state: 'Pending',
      canAccept: true,
    });
    const empty = baseState({ receivedInvitations: [] });
    const withOne = baseState({ receivedInvitations: [makeInvite('inv-1')] });
    const withTwo = baseState({ receivedInvitations: [makeInvite('inv-1'), makeInvite('inv-2')] });

    expect(detectFeedbackEvents(null, withOne, notified)).toEqual([]);
    expect(detectFeedbackEvents(empty, withOne, notified)).toEqual(['invitationReceived']);
    expect(detectFeedbackEvents(withOne, withOne, notified)).toEqual([]);
    expect(detectFeedbackEvents(withOne, withTwo, notified)).toEqual(['invitationReceived']);
  });
});
