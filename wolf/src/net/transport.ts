import type {
  ChampSelectSkinsResponse,
  ClientCommand,
  ConnectionStatus,
  DDragonCatalog,
  DevicesListResponse,
  FlashSlot,
  FriendSummary,
  KindredState,
  LcuRescanResponse,
  PairResponse,
  ReadOnlyChatResponse,
  RecommendedRunePage,
} from './types';

export interface TransportCallbacks {
  onState: (state: KindredState) => void;
  onStatus: (status: ConnectionStatus) => void;
  onPong: (serverTimeMs: number) => void;
  onUnauthorized: () => void;
  onResyncMetrics?: (latencyMs: number, reason: string) => void;
}

/**
 * Interfaz de transporte desacoplada de la UI y del store.
 * Costura para habilitar en Fase 2 un cliente relay/túnel (datos móviles)
 * sin reescribir las vistas ni la lógica de sesión de Wolf.
 */
export interface TransportClient {
  pair(code: string, deviceName?: string, clientInstanceId?: string): Promise<PairResponse>;
  verifyTokenValid(token: string): Promise<'valid' | 'unauthorized' | 'offline'>;
  connect(token: string): void;
  disconnect(): void;
  resyncNow(reason: string, options?: { force?: boolean }): Promise<void>;
  sendCommand(cmd: ClientCommand): Promise<KindredState>;
  updatePreferences(prefs: { flashSlot: FlashSlot }): Promise<KindredState>;
  fetchCatalog(): Promise<DDragonCatalog>;
  fetchDevices(): Promise<DevicesListResponse>;
  revokeDevice(deviceId: string): Promise<void>;
  rescanLcu(): Promise<LcuRescanResponse>;
  fetchFriends(): Promise<FriendSummary[]>;
  fetchRecommendedRunes(
    championId: number,
    position: string,
    mapId: number,
  ): Promise<RecommendedRunePage[]>;
  fetchChampSelectSkins(): Promise<ChampSelectSkinsResponse>;
  fetchReadOnlyChat(scope: 'lobby' | 'champSelect'): Promise<ReadOnlyChatResponse>;
  assetUrl(relativePath: string): string;
}
