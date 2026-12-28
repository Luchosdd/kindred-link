import { describe, expect, it } from 'vitest';
import type { FriendSummary } from '../net/types';
import { filterFriendsForInvite } from './friends';

const FRIENDS: FriendSummary[] = [
  {
    summonerId: 1,
    gameName: 'KindredMain',
    gameTag: 'LAS',
    availability: 'chat',
    product: 'league_of_legends',
    isOnlineLol: true,
    isOffline: false,
  },
  {
    summonerId: 2,
    gameName: 'DuoPartner',
    gameTag: 'ARG',
    availability: 'dnd',
    product: 'league_of_legends',
    isOnlineLol: true,
    isOffline: false,
  },
  {
    summonerId: 3,
    gameName: 'OfflineFriend',
    gameTag: 'LAN',
    availability: 'offline',
    product: '',
    isOnlineLol: false,
    isOffline: true,
  },
];

describe('friends utils', () => {
  it('hides offline friends when search query is empty', () => {
    const list = filterFriendsForInvite(FRIENDS, '');
    expect(list.map((f) => f.summonerId)).toEqual([1, 2]);
  });

  it('finds friends including offline when searching by name, tag, or Riot ID', () => {
    expect(filterFriendsForInvite(FRIENDS, 'offline').map((f) => f.summonerId)).toEqual([3]);
    expect(filterFriendsForInvite(FRIENDS, 'OfflineFriend#LAN').map((f) => f.summonerId)).toEqual([
      3,
    ]);
    expect(filterFriendsForInvite(FRIENDS, 'ARG').map((f) => f.summonerId)).toEqual([2]);
  });
});
