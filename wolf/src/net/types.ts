export type GameflowPhase =
  | 'Disconnected'
  | 'None'
  | 'Lobby'
  | 'Matchmaking'
  | 'ReadyCheck'
  | 'ChampSelect'
  | 'InProgress'
  | 'Reconnect'
  | 'WaitingForStats'
  | 'EndOfGame'
  | { Unknown: string };

export function phaseKey(phase: GameflowPhase): string {
  return typeof phase === 'string' ? phase : `Unknown:${phase.Unknown}`;
}

export function phaseLabelEs(phase: GameflowPhase): string {
  if (typeof phase !== 'string') {
    return phase.Unknown;
  }
  switch (phase) {
    case 'Disconnected':
      return 'LoL desconectado';
    case 'None':
      return 'En inicio';
    case 'Lobby':
      return 'En lobby';
    case 'Matchmaking':
      return 'Buscando partida';
    case 'ReadyCheck':
      return 'Partida encontrada';
    case 'ChampSelect':
      return 'Selección de campeones';
    case 'InProgress':
      return 'En partida';
    case 'Reconnect':
      return 'Reconectar';
    case 'WaitingForStats':
      return 'Esperando estadísticas';
    case 'EndOfGame':
      return 'Fin de partida';
  }
}

export interface SwiftplaySlot {
  championId: number;
  positionPreference: string;
  spell1: number;
  spell2: number;
  skinId: number;
  perks: string;
}

export interface QueueOption {
  id: number;
  name: string;
  shortName: string;
  gameMode: string;
  isRanked: boolean;
  maxPartySize: number;
}

export interface ReceivedInvitation {
  invitationId: string;
  fromSummonerId: number;
  fromName: string;
  queueId: number;
  queueName: string;
  gameMode: string;
  state: string;
  canAccept: boolean;
}

export interface OutgoingInvitation {
  toSummonerId: number;
  state: string;
}

export interface FriendSummary {
  summonerId: number;
  gameName: string;
  gameTag: string;
  availability: string;
  product: string;
  isOnlineLol: boolean;
  isOffline: boolean;
}

export interface QueuePenalty {
  kind: string;
  reason: string;
  remainingSecs: number;
  endsAtMs: number;
  affectedCount: number;
  affectsLocalPlayer: boolean;
}

export interface ChromaOption {
  id: number;
  name: string;
  colors: string[];
}

export interface SkinOption {
  id: number;
  championId: number;
  skinNum: number;
  name: string;
  isBase: boolean;
  chromas: ChromaOption[];
}

export interface ChampSelectSkinsResponse {
  selectedSkinId: number;
  skins: SkinOption[];
}

export interface ChatMessageItem {
  id: string;
  author: string;
  body: string;
  isSelf: boolean;
  isSystem: boolean;
  timestamp: string;
}

export interface ReadOnlyChatResponse {
  available: boolean;
  messages: ChatMessageItem[];
}

export interface LobbyMemberSummary {
  name: string;
  isLeader: boolean;
  isLocalPlayer: boolean;
  ready: boolean;
}

export interface LobbyState {
  queueId: number;
  gameMode: string;
  isSwiftplay: boolean;
  isArena?: boolean;
  canStartActivity: boolean;
  isLeader: boolean;
  allowedInviteOthers: boolean;
  isSearching: boolean;
  searchElapsedSecs: number | null;
  estimatedQueueSecs: number | null;
  memberCount: number;
  readyMemberCount: number;
  members?: LobbyMemberSummary[];
  firstPosition: string;
  secondPosition: string;
  swiftplaySlots: SwiftplaySlot[];
  invitations: OutgoingInvitation[];
  penalties: QueuePenalty[];
}

export interface ReadyCheckState {
  state: string;
  playerResponse: string;
  timerSecs: number;
  endsAtMs: number;
  dodgeWarning: string;
}

export interface ChampSelectPlayer {
  cellId: number;
  slotIndex: number;
  teamId?: number;
  assignedPosition: string;
  championId: number;
  championPickIntent: number;
  selectedSkinId: number;
  spell1Id: number;
  spell2Id: number;
  isLocalPlayer: boolean;
}

export interface ChampSelectAction {
  id: number;
  turnIndex?: number;
  actorCellId: number;
  actionType: string;
  championId: number;
  completed: boolean;
  isInProgress: boolean;
  isAllyAction: boolean;
}

export interface ActiveMatchSummary {
  queueId: number;
  gameMode: string;
  mapId: number;
  championId: number;
  assignedPosition: string;
  spell1Id: number;
  spell2Id: number;
  startedAtMs: number;
  endedAtMs: number | null;
}

export interface ChampSelectBans {
  myTeamBans: number[];
  theirTeamBans: number[];
}

export type SwapKind = 'pickOrder' | 'position' | 'champion';
export type SwapAction = 'request' | 'accept' | 'decline' | 'cancel';

export interface ChampSelectSwap {
  id: number;
  cellId: number;
  kind: SwapKind;
  state: string;
}

export interface ChampSelectState {
  localCellId: number;
  isCustomGame: boolean;
  isAram: boolean;
  isArena?: boolean;
  allowDuplicatePicks?: boolean;
  benchEnabled: boolean;
  rerollsRemaining: number;
  benchChampionIds: number[];
  crowdFavoriteChampionIds?: number[];
  braveryChampionId?: number | null;
  phase: string;
  endsAtMs: number;
  timeLeftMs: number;
  myTeam: ChampSelectPlayer[];
  theirTeam: ChampSelectPlayer[];
  actions: ChampSelectAction[];
  bans: ChampSelectBans;
  swaps: ChampSelectSwap[];
  pickableChampionIds: number[];
  bannableChampionIds: number[];
}

export interface RunePageSummary {
  id: number;
  name: string;
  primaryStyleId: number;
  subStyleId: number;
  selectedPerkIds: number[];
  isEditable: boolean;
  isValid: boolean;
}

export interface RecommendedRunePage {
  title: string;
  position: string;
  primaryStyleId: number;
  subStyleId: number;
  selectedPerkIds: number[];
  summonerSpellIds: number[];
}

export interface RunesState {
  currentPageId: number | null;
  pages: RunePageSummary[];
}

export type FlashSlot = 'auto' | 'd' | 'f';

export interface KindredState {
  seq: number;
  serverTimeMs: number;
  lcuConnected: boolean;
  clientVersion: string | null;
  ddragonVersion: string | null;
  locale: string;
  flashSlot?: FlashSlot;
  phase: GameflowPhase;
  availableQueues: QueueOption[];
  receivedInvitations: ReceivedInvitation[];
  lobby: LobbyState | null;
  readyCheck: ReadyCheckState | null;
  champSelect: ChampSelectState | null;
  activeMatch?: ActiveMatchSummary | null;
  runes: RunesState;
}

export type ClientCommand =
  | { type: 'createLobby'; queueId: number }
  | { type: 'leaveLobby' }
  | { type: 'playAgain' }
  | { type: 'acceptInvitation'; invitationId: string }
  | { type: 'declineInvitation'; invitationId: string }
  | { type: 'inviteFriend'; toSummonerId: number }
  | { type: 'startQueue' }
  | { type: 'cancelQueue' }
  | { type: 'setDraftRoles'; firstPreference: string; secondPreference: string }
  | { type: 'setSwiftplaySlots'; slots: SwiftplaySlot[] }
  | { type: 'acceptReadyCheck' }
  | { type: 'declineReadyCheck' }
  | { type: 'hoverChampion'; actionId: number; championId: number }
  | { type: 'lockAction'; actionId: number; championId: number }
  | { type: 'setSummonerSpells'; spell1Id: number; spell2Id: number }
  | { type: 'setSkin'; skinId: number }
  | { type: 'setRunePage'; pageId: number }
  | {
      type: 'saveRunePage';
      pageId: number | null;
      name: string;
      primaryStyleId: number;
      subStyleId: number;
      selectedPerkIds: number[];
    }
  | {
      type: 'applyRecommendedPage';
      name: string;
      primaryStyleId: number;
      subStyleId: number;
      selectedPerkIds: number[];
      summonerSpellIds: number[] | null;
    }
  | { type: 'deleteRunePage'; pageId: number }
  | { type: 'aramReroll' }
  | { type: 'aramBenchSwap'; championId: number }
  | { type: 'champSelectSwap'; kind: SwapKind; swapId: number; action: SwapAction };

export interface CommandGuard {
  expectedPhase?: string;
  expectedActionId?: number;
}

export interface ChampionSummary {
  id: string;
  key: number;
  name: string;
  title: string;
  tags: string[];
  image: string;
}

export interface SpellSummary {
  id: string;
  key: number;
  name: string;
  description: string;
  image: string;
  modes: string[];
}

export interface RunePerkSummary {
  id: number;
  key: string;
  name: string;
  icon: string;
}

export interface RuneStyleSummary {
  id: number;
  key: string;
  name: string;
  icon: string;
  slots: RunePerkSummary[][];
}

export interface DDragonCatalog {
  version: string;
  locale: string;
  champions: ChampionSummary[];
  spells: SpellSummary[];
  runeStyles: RuneStyleSummary[];
}

export interface PairResponse {
  token: string;
  deviceId: string;
  deviceName: string;
  alreadyPaired?: boolean;
}

export interface PairedDeviceSummary {
  id: string;
  name: string;
  createdAtMs: number;
  lastSeenMs: number;
}

export interface DevicesListResponse {
  devices: PairedDeviceSummary[];
  currentDeviceId: string;
}

export interface LcuRescanResponse {
  lcuConnected: boolean;
  lockfileFound: boolean;
  message: string;
  state: KindredState;
}

export type ConnectionStatus = 'unpaired' | 'connecting' | 'live' | 'syncing' | 'offline';
