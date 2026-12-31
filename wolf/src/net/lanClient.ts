import {
  FRIENDLY_MESSAGES,
  friendlyCommandError,
  friendlyPairError,
  isNetworkError,
} from '../utils/errors';
import type { TransportCallbacks, TransportClient } from './transport';
import type {
  ChampSelectSkinsResponse,
  ClientCommand,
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

export interface WebSocketLike {
  readonly readyState: number;
  onopen: ((ev: unknown) => void) | null;
  onmessage: ((ev: { data: string }) => void) | null;
  onclose: ((ev: unknown) => void) | null;
  onerror: ((ev: unknown) => void) | null;
  send(data: string): void;
  close(): void;
}

export interface LanClientOptions {
  baseUrl?: string;
  wsBaseUrl?: string;
  callbacks: TransportCallbacks;
  fetchImpl?: typeof fetch;
  webSocketFactory?: (url: string) => WebSocketLike;
  now?: () => number;
  setTimeoutFn?: (fn: () => void, ms: number) => ReturnType<typeof setTimeout>;
  clearTimeoutFn?: (id: ReturnType<typeof setTimeout>) => void;
  pingTimeoutMs?: number;
  httpTimeoutMs?: number;
  wakeupCoalesceMs?: number;
}

const WS_OPEN = 1;
const BACKOFF_STEPS_MS = [500, 1000, 2000, 4000, 5000];

/**
 * Cliente de transporte LAN resiliente para Wolf:
 * - Al volver de segundo plano (`visibilitychange`, `pageshow`, `focus`, `online`),
 *   ejecuta EN PARALELO un snapshot HTTP inmediato (`GET /api/v1/state`) y un ping
 *   WebSocket con timeout corto (250 ms) para detectar sockets zombie y reemplazarlos
 *   silenciosamente en menos de un segundo.
 */
export class LanTransportClient implements TransportClient {
  private readonly baseUrl: string;
  private readonly wsBaseUrl: string;
  private readonly cb: TransportCallbacks;
  private readonly fetchImpl: typeof fetch;
  private readonly wsFactory: (url: string) => WebSocketLike;
  private readonly now: () => number;
  private readonly setTimeoutFn: (fn: () => void, ms: number) => ReturnType<typeof setTimeout>;
  private readonly clearTimeoutFn: (id: ReturnType<typeof setTimeout>) => void;
  private readonly pingTimeoutMs: number;
  private readonly httpTimeoutMs: number;
  private readonly wakeupCoalesceMs: number;

  private token: string | null = null;
  private active = false;
  private ws: WebSocketLike | null = null;
  private reconnectAttempt = 0;
  private consecutiveWsFailures = 0;
  private reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  private pingTimer: ReturnType<typeof setTimeout> | null = null;
  private lastWakeupMs = -1;
  private httpResyncInFlight = false;

  constructor(opts: LanClientOptions) {
    const origin =
      typeof window !== 'undefined' ? window.location.origin : 'http://127.0.0.1:35190';
    this.baseUrl = (opts.baseUrl ?? origin).replace(/\/+$/, '');
    this.wsBaseUrl =
      opts.wsBaseUrl?.replace(/\/+$/, '') ??
      this.baseUrl.replace(/^http/i, (m) => (m.toLowerCase() === 'https' ? 'wss' : 'ws'));
    this.cb = opts.callbacks;
    this.fetchImpl = opts.fetchImpl ?? ((input, init) => fetch(input, init));
    this.wsFactory =
      opts.webSocketFactory ?? ((url) => new WebSocket(url) as unknown as WebSocketLike);
    this.now = opts.now ?? (() => Date.now());
    this.setTimeoutFn = opts.setTimeoutFn ?? ((fn, ms) => setTimeout(fn, ms));
    this.clearTimeoutFn = opts.clearTimeoutFn ?? ((id) => clearTimeout(id));
    this.pingTimeoutMs = opts.pingTimeoutMs ?? 250;
    this.httpTimeoutMs = opts.httpTimeoutMs ?? 1500;
    this.wakeupCoalesceMs = opts.wakeupCoalesceMs ?? 120;
  }

  async pair(code: string, deviceName?: string, clientInstanceId?: string): Promise<PairResponse> {
    let res: Response;
    try {
      res = await this.fetchImpl(`${this.baseUrl}/api/v1/auth/pair`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ code, deviceName, clientInstanceId }),
      });
    } catch (err) {
      throw new Error(
        isNetworkError(err) ? FRIENDLY_MESSAGES.noLambConnection : friendlyPairError(),
      );
    }

    const body = (await res.json().catch(() => ({}))) as Partial<PairResponse> & { error?: string };
    if (!res.ok || !body.token || !body.deviceId) {
      throw new Error(friendlyPairError(body.error, res.status));
    }
    return {
      token: body.token,
      deviceId: body.deviceId,
      deviceName: body.deviceName ?? 'Celular #1',
      alreadyPaired: Boolean(body.alreadyPaired),
    };
  }

  async verifyTokenValid(token: string): Promise<'valid' | 'unauthorized' | 'offline'> {
    const controller = typeof AbortController !== 'undefined' ? new AbortController() : null;
    const timeoutId = controller ? this.setTimeoutFn(() => controller.abort(), 1500) : null;
    try {
      const res = await this.fetchImpl(`${this.baseUrl}/api/v1/state`, {
        method: 'GET',
        cache: 'no-store',
        headers: { Authorization: `Bearer ${token}` },
        signal: controller?.signal,
      });
      if (res.status === 401) {
        return 'unauthorized';
      }
      return res.ok ? 'valid' : 'offline';
    } catch {
      return 'offline';
    } finally {
      if (timeoutId !== null) {
        this.clearTimeoutFn(timeoutId);
      }
    }
  }

  connect(token: string): void {
    this.token = token;
    this.active = true;
    this.reconnectAttempt = 0;
    this.consecutiveWsFailures = 0;
    this.clearReconnectTimer();
    this.cb.onStatus('connecting');
    this.openSocket();
    void this.fetchSnapshotHttp('connect');
  }

  disconnect(): void {
    this.active = false;
    this.token = null;
    this.consecutiveWsFailures = 0;
    this.clearReconnectTimer();
    this.clearPingTimer();
    this.detachAndCloseSocket();
    this.cb.onStatus('unpaired');
  }

  async resyncNow(reason: string, options?: { force?: boolean }): Promise<void> {
    if (!this.active || !this.token) {
      return;
    }

    const t = this.now();
    if (!options?.force && this.lastWakeupMs >= 0 && t - this.lastWakeupMs < this.wakeupCoalesceMs) {
      return;
    }
    this.lastWakeupMs = t;

    this.cb.onStatus('syncing');

    const httpPromise = this.fetchSnapshotHttp(reason);
    this.probeOrReplaceSocket();

    await httpPromise;
  }

  async sendCommand(cmd: ClientCommand): Promise<KindredState> {
    if (!this.token) {
      throw new Error(FRIENDLY_MESSAGES.deviceRevoked);
    }

    let res: Response;
    try {
      res = await this.fetchImpl(`${this.baseUrl}/api/v1/command`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Authorization: `Bearer ${this.token}`,
        },
        body: JSON.stringify(cmd),
      });
    } catch (err) {
      throw new Error(
        isNetworkError(err) ? FRIENDLY_MESSAGES.noLambConnection : friendlyCommandError(),
      );
    }

    if (res.status === 401) {
      this.cb.onUnauthorized();
      throw new Error(FRIENDLY_MESSAGES.deviceRevoked);
    }

    const body = await res.json().catch(() => null);
    if (!res.ok) {
      const msg = (body as { error?: string } | null)?.error;
      throw new Error(friendlyCommandError(msg, res.status));
    }

    const updated = body as KindredState;
    this.cb.onState(updated);
    return updated;
  }

  async updatePreferences(prefs: { flashSlot: FlashSlot }): Promise<KindredState> {
    if (!this.token) {
      throw new Error(FRIENDLY_MESSAGES.deviceRevoked);
    }

    let res: Response;
    try {
      res = await this.fetchImpl(`${this.baseUrl}/api/v1/preferences`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Authorization: `Bearer ${this.token}`,
        },
        body: JSON.stringify(prefs),
      });
    } catch (err) {
      throw new Error(
        isNetworkError(err) ? FRIENDLY_MESSAGES.noLambConnection : 'No se pudo guardar la preferencia.',
      );
    }

    if (res.status === 401) {
      this.cb.onUnauthorized();
      throw new Error(FRIENDLY_MESSAGES.deviceRevoked);
    }

    const body = await res.json().catch(() => null);
    if (!res.ok) {
      const msg = (body as { error?: string } | null)?.error;
      throw new Error(msg || 'No se pudo guardar la preferencia en Lamb.');
    }

    const updated = body as KindredState;
    this.cb.onState(updated);
    return updated;
  }

  async fetchCatalog(): Promise<DDragonCatalog> {
    if (!this.token) {
      throw new Error(FRIENDLY_MESSAGES.deviceRevoked);
    }

    let res: Response;
    try {
      res = await this.fetchImpl(`${this.baseUrl}/api/v1/ddragon/catalog`, {
        method: 'GET',
        headers: { Authorization: `Bearer ${this.token}` },
      });
    } catch {
      throw new Error(FRIENDLY_MESSAGES.catalogRetry);
    }

    if (res.status === 401) {
      this.cb.onUnauthorized();
      throw new Error(FRIENDLY_MESSAGES.deviceRevoked);
    }

    if (!res.ok) {
      throw new Error(FRIENDLY_MESSAGES.catalogRetry);
    }

    return (await res.json()) as DDragonCatalog;
  }

  async fetchDevices(): Promise<DevicesListResponse> {
    if (!this.token) {
      throw new Error(FRIENDLY_MESSAGES.deviceRevoked);
    }
    const res = await this.fetchImpl(`${this.baseUrl}/api/v1/devices`, {
      method: 'GET',
      cache: 'no-store',
      headers: { Authorization: `Bearer ${this.token}` },
    });
    if (res.status === 401) {
      this.cb.onUnauthorized();
      throw new Error(FRIENDLY_MESSAGES.deviceRevoked);
    }
    if (!res.ok) {
      throw new Error('No se pudo cargar la lista de dispositivos.');
    }
    return (await res.json()) as DevicesListResponse;
  }

  async revokeDevice(deviceId: string): Promise<void> {
    if (!this.token) {
      throw new Error(FRIENDLY_MESSAGES.deviceRevoked);
    }
    const res = await this.fetchImpl(
      `${this.baseUrl}/api/v1/devices/${encodeURIComponent(deviceId)}`,
      {
        method: 'DELETE',
        headers: { Authorization: `Bearer ${this.token}` },
      },
    );
    if (res.status === 401) {
      this.cb.onUnauthorized();
      throw new Error(FRIENDLY_MESSAGES.deviceRevoked);
    }
    if (!res.ok && res.status !== 404) {
      throw new Error('No se pudo desvincular el dispositivo.');
    }
  }

  async rescanLcu(): Promise<LcuRescanResponse> {
    if (!this.token) {
      throw new Error(FRIENDLY_MESSAGES.deviceRevoked);
    }
    let res: Response;
    try {
      res = await this.fetchImpl(`${this.baseUrl}/api/v1/lcu/rescan`, {
        method: 'POST',
        headers: { Authorization: `Bearer ${this.token}` },
      });
    } catch {
      throw new Error(FRIENDLY_MESSAGES.noLambConnection);
    }
    if (res.status === 401) {
      this.cb.onUnauthorized();
      throw new Error(FRIENDLY_MESSAGES.deviceRevoked);
    }
    if (!res.ok) {
      throw new Error(FRIENDLY_MESSAGES.noLambConnection);
    }
    const data = (await res.json()) as LcuRescanResponse;
    if (data.state) {
      this.cb.onState(data.state);
    }
    return data;
  }

  async fetchFriends(): Promise<FriendSummary[]> {
    if (!this.token) {
      throw new Error('Dispositivo no vinculado');
    }

    const res = await this.fetchImpl(`${this.baseUrl}/api/v1/friends`, {
      method: 'GET',
      cache: 'no-store',
      headers: { Authorization: `Bearer ${this.token}` },
    });

    if (res.status === 401) {
      this.cb.onUnauthorized();
      throw new Error('Sesión revocada en Lamb');
    }

    if (!res.ok) {
      throw new Error(`No se pudo cargar la lista de amigos (HTTP ${res.status})`);
    }

    return (await res.json()) as FriendSummary[];
  }

  async fetchRecommendedRunes(
    championId: number,
    position: string,
    mapId: number,
  ): Promise<RecommendedRunePage[]> {
    if (!this.token) {
      throw new Error('Dispositivo no vinculado');
    }

    const params = new URLSearchParams({
      championId: String(championId),
      position: position || 'NONE',
      mapId: String(mapId),
    });

    const res = await this.fetchImpl(`${this.baseUrl}/api/v1/runes/recommended?${params}`, {
      method: 'GET',
      cache: 'no-store',
      headers: { Authorization: `Bearer ${this.token}` },
    });

    if (res.status === 401) {
      this.cb.onUnauthorized();
      throw new Error('Sesión revocada en Lamb');
    }

    if (!res.ok) {
      throw new Error(`No se pudieron cargar las runas recomendadas (HTTP ${res.status})`);
    }

    return (await res.json()) as RecommendedRunePage[];
  }

  async fetchChampSelectSkins(): Promise<ChampSelectSkinsResponse> {
    if (!this.token) {
      throw new Error('Dispositivo no vinculado');
    }
    const res = await this.fetchImpl(`${this.baseUrl}/api/v1/champ-select/skins`, {
      method: 'GET',
      cache: 'no-store',
      headers: { Authorization: `Bearer ${this.token}` },
    });
    if (res.status === 401) {
      this.cb.onUnauthorized();
      throw new Error('Sesión revocada en Lamb');
    }
    if (!res.ok) {
      throw new Error(`No se pudieron cargar las skins (HTTP ${res.status})`);
    }
    return (await res.json()) as ChampSelectSkinsResponse;
  }

  async fetchReadOnlyChat(scope: 'lobby' | 'champSelect'): Promise<ReadOnlyChatResponse> {
    if (!this.token) {
      throw new Error('Dispositivo no vinculado');
    }
    const res = await this.fetchImpl(
      `${this.baseUrl}/api/v1/chat/messages?scope=${encodeURIComponent(scope)}`,
      {
        method: 'GET',
        cache: 'no-store',
        headers: { Authorization: `Bearer ${this.token}` },
      },
    );
    if (res.status === 401) {
      this.cb.onUnauthorized();
      throw new Error('Sesión revocada en Lamb');
    }
    if (!res.ok) {
      throw new Error(`No se pudo cargar el chat (HTTP ${res.status})`);
    }
    return (await res.json()) as ReadOnlyChatResponse;
  }

  assetUrl(relativePath: string): string {
    const clean = relativePath.replace(/^\/+/, '');
    return `${this.baseUrl}/api/v1/assets/ddragon/${clean}`;
  }

  private openSocket(): void {
    if (!this.active || !this.token) {
      return;
    }

    this.clearReconnectTimer();
    this.clearPingTimer();
    this.detachAndCloseSocket();

    const wsUrl = `${this.wsBaseUrl}/api/v1/ws?token=${encodeURIComponent(this.token)}`;
    let socket: WebSocketLike;
    try {
      socket = this.wsFactory(wsUrl);
    } catch {
      this.scheduleReconnect();
      return;
    }

    this.ws = socket;

    socket.onopen = () => {
      if (this.ws !== socket) {
        return;
      }
      this.reconnectAttempt = 0;
      this.consecutiveWsFailures = 0;
      this.cb.onStatus('live');
    };

    socket.onmessage = (ev) => {
      if (this.ws !== socket) {
        return;
      }
      try {
        const msg = JSON.parse(ev.data) as {
          type?: string;
          state?: KindredState;
          serverTimeMs?: number;
        };
        if (msg.type === 'snapshot' && msg.state) {
          this.cb.onState(msg.state);
          this.cb.onStatus('live');
        } else if (msg.type === 'pong' && typeof msg.serverTimeMs === 'number') {
          this.clearPingTimer();
          this.cb.onPong(msg.serverTimeMs);
          this.cb.onStatus('live');
        }
      } catch {
        // Ignorar tramas malformadas sin interrumpir la sesión.
      }
    };

    socket.onerror = () => {
      // El evento `onclose` gestiona la reconexión silenciosa.
    };

    socket.onclose = () => {
      if (this.ws !== socket) {
        return;
      }
      this.ws = null;
      this.clearPingTimer();
      this.consecutiveWsFailures += 1;
      if (this.active) {
        if (this.consecutiveWsFailures === 2) {
          void this.fetchSnapshotHttp('ws-auth-check');
        }
        this.cb.onStatus(this.reconnectAttempt >= 2 ? 'offline' : 'syncing');
        this.scheduleReconnect();
      }
    };
  }

  private probeOrReplaceSocket(): void {
    const socket = this.ws;
    if (!socket || socket.readyState !== WS_OPEN) {
      this.reconnectAttempt = 0;
      this.openSocket();
      return;
    }

    this.clearPingTimer();
    try {
      socket.send(JSON.stringify({ type: 'ping' }));
    } catch {
      this.reconnectAttempt = 0;
      this.openSocket();
      return;
    }

    this.pingTimer = this.setTimeoutFn(() => {
      if (this.ws === socket && this.active) {
        // Socket zombie tras suspensión del SO móvil: reemplazar de inmediato sin backoff.
        this.reconnectAttempt = 0;
        this.openSocket();
      }
    }, this.pingTimeoutMs);
  }

  private async fetchSnapshotHttp(reason: string): Promise<void> {
    if (!this.token || this.httpResyncInFlight) {
      return;
    }

    this.httpResyncInFlight = true;
    const started = this.now();
    const controller = typeof AbortController !== 'undefined' ? new AbortController() : null;
    const timeoutId = controller
      ? this.setTimeoutFn(() => controller.abort(), this.httpTimeoutMs)
      : null;

    try {
      const res = await this.fetchImpl(`${this.baseUrl}/api/v1/state`, {
        method: 'GET',
        cache: 'no-store',
        headers: { Authorization: `Bearer ${this.token}` },
        signal: controller?.signal,
      });

      if (res.status === 401) {
        this.cb.onUnauthorized();
        return;
      }

      if (res.ok) {
        const snapshot = (await res.json()) as KindredState;
        this.cb.onState(snapshot);
        this.cb.onPong(snapshot.serverTimeMs);
        this.cb.onResyncMetrics?.(Math.max(0, this.now() - started), reason);
        if (this.ws?.readyState === WS_OPEN) {
          this.cb.onStatus('live');
        }
      }
    } catch {
      if (this.active && (!this.ws || this.ws.readyState !== WS_OPEN)) {
        this.cb.onStatus('offline');
      }
    } finally {
      if (timeoutId !== null) {
        this.clearTimeoutFn(timeoutId);
      }
      this.httpResyncInFlight = false;
    }
  }

  private scheduleReconnect(): void {
    if (!this.active || this.reconnectTimer !== null) {
      return;
    }
    const base =
      BACKOFF_STEPS_MS[Math.min(this.reconnectAttempt, BACKOFF_STEPS_MS.length - 1)];
    const jitter = Math.floor(Math.random() * 180);
    this.reconnectAttempt += 1;

    this.reconnectTimer = this.setTimeoutFn(() => {
      this.reconnectTimer = null;
      this.openSocket();
    }, base + jitter);
  }

  private detachAndCloseSocket(): void {
    const old = this.ws;
    this.ws = null;
    if (!old) {
      return;
    }
    old.onopen = null;
    old.onmessage = null;
    old.onclose = null;
    old.onerror = null;
    try {
      old.close();
    } catch {
      // Ignorar errores al cerrar un socket ya caído.
    }
  }

  private clearReconnectTimer(): void {
    if (this.reconnectTimer !== null) {
      this.clearTimeoutFn(this.reconnectTimer);
      this.reconnectTimer = null;
    }
  }

  private clearPingTimer(): void {
    if (this.pingTimer !== null) {
      this.clearTimeoutFn(this.pingTimer);
      this.pingTimer = null;
    }
  }
}
