import { signal } from '@preact/signals';
import { LanTransportClient } from '../net/lanClient';
import type { TransportClient } from '../net/transport';
import {
  phaseKey,
  type ChampSelectSkinsResponse,
  type ClientCommand,
  type CommandGuard,
  type ConnectionStatus,
  type DDragonCatalog,
  type FlashSlot,
  type FriendSummary,
  type KindredState,
  type PairedDeviceSummary,
  type PairResponse,
  type ReadOnlyChatResponse,
  type RecommendedRunePage,
} from '../net/types';
import { detectDeviceLabel, getOrCreateClientInstanceId } from '../utils/device';
import { FRIENDLY_MESSAGES } from '../utils/errors';
import {
  detectFeedbackEvents,
  installAudioUnlock,
  triggerFeedback,
} from '../utils/feedback';
import { initInstallPrompt, resetInstallBannerForNewPair } from '../utils/installPrompt';
import { releaseWakeLock, syncWakeLockForPhase } from '../utils/wakeLock';

export const SESSION_STORAGE_KEY = 'kindred.wolf.session.v1';
export const STALE_THRESHOLD_MS = 3000;

export const sessionAuth = signal<PairResponse | null>(loadStoredSession());
export const connectionStatus = signal<ConnectionStatus>(
  sessionAuth.value ? 'connecting' : 'unpaired',
);
export const isStale = signal<boolean>(false);
export const kindredState = signal<KindredState | null>(null);
export const catalog = signal<DDragonCatalog | null>(null);
export const catalogError = signal<string | null>(null);
export const serverTimeOffsetMs = signal<number>(0);
export const pendingCommand = signal<string | null>(null);
export const commandNotice = signal<{ tone: 'info' | 'warn' | 'error'; text: string } | null>(null);
export const lastResyncMs = signal<number | null>(null);
export const lastResyncReason = signal<string | null>(null);
export const pairingBusy = signal<boolean>(false);
export const pairingError = signal<string | null>(null);
export const rescanBusy = signal<boolean>(false);
export const linkedDevices = signal<PairedDeviceSummary[]>([]);
export const devicesLoading = signal<boolean>(false);

let activeTransport: TransportClient | null = null;
let lifecycleCleanup: (() => void) | null = null;
let audioUnlockCleanup: (() => void) | null = null;
let installPromptCleanup: (() => void) | null = null;
let noticeTimer: ReturnType<typeof setTimeout> | null = null;
let catalogRetryTimer: ReturnType<typeof setTimeout> | null = null;
let staleTimer: ReturnType<typeof setTimeout> | null = null;
const notifiedPickActions = new Set<number>();

function clearStaleTimer(): void {
  if (staleTimer !== null) {
    clearTimeout(staleTimer);
    staleTimer = null;
  }
}

export function handleConnectionStatusChange(status: ConnectionStatus): void {
  connectionStatus.value = status;
  if (status === 'live' || status === 'unpaired') {
    clearStaleTimer();
    isStale.value = false;
    return;
  }
  if (staleTimer === null && !isStale.value) {
    staleTimer = setTimeout(() => {
      staleTimer = null;
      isStale.value = true;
    }, STALE_THRESHOLD_MS);
  }
}

function loadStoredSession(): PairResponse | null {
  if (typeof localStorage === 'undefined') {
    return null;
  }
  try {
    const raw = localStorage.getItem(SESSION_STORAGE_KEY);
    if (!raw) {
      return null;
    }
    const parsed = JSON.parse(raw) as Partial<PairResponse>;
    if (!parsed.token || !parsed.deviceId) {
      return null;
    }
    return {
      token: parsed.token,
      deviceId: parsed.deviceId,
      deviceName: parsed.deviceName ?? 'Celular #1',
    };
  } catch {
    return null;
  }
}

function saveSession(auth: PairResponse | null): void {
  if (typeof localStorage === 'undefined') {
    return;
  }
  try {
    if (auth) {
      localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(auth));
    } else {
      localStorage.removeItem(SESSION_STORAGE_KEY);
    }
  } catch {
    // Ignorar errores de almacenamiento.
  }
}

function showNotice(tone: 'info' | 'warn' | 'error', text: string, ttlMs = 3800): void {
  commandNotice.value = { tone, text };
  if (noticeTimer !== null) {
    clearTimeout(noticeTimer);
  }
  noticeTimer = setTimeout(() => {
    commandNotice.value = null;
    noticeTimer = null;
  }, ttlMs);
}

function clearCatalogRetryTimer(): void {
  if (catalogRetryTimer !== null) {
    clearTimeout(catalogRetryTimer);
    catalogRetryTimer = null;
  }
}

function getOrCreateTransport(): TransportClient {
  if (!activeTransport) {
    activeTransport = new LanTransportClient({
      callbacks: {
        onState: applyIncomingState,
        onStatus: handleConnectionStatusChange,
        onPong: (serverTimeMs) => {
          serverTimeOffsetMs.value = serverTimeMs - Date.now();
          clearStaleTimer();
          isStale.value = false;
        },
        onUnauthorized: () => {
          unpairDevice(FRIENDLY_MESSAGES.deviceRevoked);
        },
        onResyncMetrics: (latencyMs, reason) => {
          lastResyncMs.value = Math.round(latencyMs);
          lastResyncReason.value = reason;
        },
      },
    });
  }
  return activeTransport;
}

export function shouldIgnoreStaleSnapshot(
  prev: KindredState | null,
  next: KindredState,
): boolean {
  return prev !== null && next.seq < prev.seq && next.serverTimeMs <= prev.serverTimeMs + 1500;
}

function applyIncomingState(next: KindredState): void {
  const prev = kindredState.value;
  if (shouldIgnoreStaleSnapshot(prev, next)) {
    return;
  }
  kindredState.value = next;
  serverTimeOffsetMs.value = next.serverTimeMs - Date.now();
  clearStaleTimer();
  isStale.value = false;
  void syncWakeLockForPhase(next.phase);

  if (prev !== null) {
    const events = detectFeedbackEvents(prev, next, notifiedPickActions);
    for (const ev of events) {
      triggerFeedback(ev);
    }
  }

  // Si la fase o el turno cambiaron mientras un comando estaba en vuelo, limpiar estado pendiente
  // sin mostrar confirmación falsa (el snapshot real de la LCU manda).
  if (pendingCommand.value && prev && phaseKey(prev.phase) !== phaseKey(next.phase)) {
    pendingCommand.value = null;
  }

  // Cargar catálogo Data Dragon una vez por versión de parche o idioma regional.
  if (
    sessionAuth.value &&
    shouldReloadCatalog(catalog.value, next)
  ) {
    void ensureCatalogLoaded();
  }
}

export function shouldReloadCatalog(
  current: DDragonCatalog | null,
  next: KindredState,
): boolean {
  if (!current) {
    return true;
  }
  if (next.ddragonVersion && current.version !== next.ddragonVersion) {
    return true;
  }
  if (next.locale && current.locale !== next.locale) {
    return true;
  }
  return false;
}

let catalogLoading = false;
async function ensureCatalogLoaded(): Promise<void> {
  if (catalogLoading || !sessionAuth.value) {
    return;
  }
  clearCatalogRetryTimer();
  catalogLoading = true;
  try {
    const data = await getOrCreateTransport().fetchCatalog();
    catalog.value = data;
    catalogError.value = null;
  } catch {
    catalogError.value = FRIENDLY_MESSAGES.catalogRetry;
    if (sessionAuth.value) {
      catalogRetryTimer = setTimeout(() => {
        catalogRetryTimer = null;
        if (
          sessionAuth.value &&
          (typeof document === 'undefined' || document.visibilityState === 'visible')
        ) {
          void ensureCatalogLoaded();
        }
      }, 8000);
    }
  } finally {
    catalogLoading = false;
  }
}

export async function retryCatalogLoad(): Promise<void> {
  await ensureCatalogLoaded();
}

export function getSyncedNowMs(): number {
  return Date.now() + serverTimeOffsetMs.value;
}

export function getRemainingSeconds(endsAtMs: number, nowMs = getSyncedNowMs()): number {
  return Math.max(0, Math.ceil((endsAtMs - nowMs) / 1000));
}

export function assetUrl(relativePath: string): string {
  return getOrCreateTransport().assetUrl(relativePath);
}

/**
 * Valida que el estado actual de la LCU siga coincidiendo con el turno/fase esperado
 * antes de enviar una acción (evita clics obsoletos tras volver de segundo plano).
 */
export function isGuardStillValid(
  state: KindredState | null,
  guard?: CommandGuard,
): { ok: true } | { ok: false; reason: string } {
  if (!state || !state.lcuConnected) {
    return { ok: false, reason: FRIENDLY_MESSAGES.lolDisconnected };
  }
  if (!guard) {
    return { ok: true };
  }
  if (guard.expectedPhase && phaseKey(state.phase) !== guard.expectedPhase) {
    return { ok: false, reason: FRIENDLY_MESSAGES.actionStale };
  }
  if (guard.expectedActionId !== undefined) {
    const cs = state.champSelect;
    if (!cs) {
      return { ok: false, reason: FRIENDLY_MESSAGES.actionStale };
    }
    const action = cs.actions.find((a) => a.id === guard.expectedActionId);
    if (
      !action ||
      action.actorCellId !== cs.localCellId ||
      !action.isInProgress ||
      action.completed
    ) {
      return { ok: false, reason: FRIENDLY_MESSAGES.actionStale };
    }
  }
  return { ok: true };
}

/**
 * Envía un comando manual a la LCU **sin** actualización optimista de hover/ban/pick:
 * la UI solo refleja la acción como confirmada cuando llega el snapshot real de Lamb.
 */
export async function dispatchCommand(cmd: ClientCommand, guard?: CommandGuard): Promise<boolean> {
  if (isStale.value) {
    showNotice('warn', 'Reconectando con Lamb — esperá un instante antes de tocar.');
    void triggerManualResync();
    return false;
  }
  const check = isGuardStillValid(kindredState.value, guard);
  if (!check.ok) {
    showNotice('warn', check.reason);
    return false;
  }
  if (pendingCommand.value) {
    return false;
  }

  pendingCommand.value = cmd.type;
  try {
    await getOrCreateTransport().sendCommand(cmd);
    return true;
  } catch (err) {
    const msg = err instanceof Error ? err.message : FRIENDLY_MESSAGES.actionStale;
    showNotice('error', msg);
    return false;
  } finally {
    pendingCommand.value = null;
  }
}

export async function updateFlashSlot(slot: FlashSlot): Promise<boolean> {
  if (!sessionAuth.value) {
    return false;
  }
  if (isStale.value) {
    showNotice('warn', 'Reconectando con Lamb — esperá un instante antes de cambiar.');
    void triggerManualResync();
    return false;
  }
  try {
    await getOrCreateTransport().updatePreferences({ flashSlot: slot });
    return true;
  } catch (err) {
    const msg = err instanceof Error ? err.message : FRIENDLY_MESSAGES.noLambConnection;
    showNotice('error', msg);
    return false;
  }
}

export async function pairWithCode(code: string, deviceName?: string): Promise<boolean> {
  const trimmed = code.trim();
  if (!trimmed) {
    pairingError.value = FRIENDLY_MESSAGES.pinInvalidOrExpired;
    return false;
  }

  pairingBusy.value = true;
  pairingError.value = null;
  try {
    const label = deviceName?.trim() || detectDeviceLabel();
    const clientInstanceId = getOrCreateClientInstanceId();
    const auth = await getOrCreateTransport().pair(trimmed, label, clientInstanceId);
    sessionAuth.value = auth;
    saveSession(auth);
    connectionStatus.value = 'connecting';
    getOrCreateTransport().connect(auth.token);
    if (auth.alreadyPaired) {
      showNotice('info', FRIENDLY_MESSAGES.alreadyPaired, 4500);
    } else {
      resetInstallBannerForNewPair();
    }
    void ensureCatalogLoaded();
    return true;
  } catch (err) {
    pairingError.value =
      err instanceof Error ? err.message : FRIENDLY_MESSAGES.noLambConnection;
    return false;
  } finally {
    pairingBusy.value = false;
  }
}

export function unpairDevice(errorMessage?: string): void {
  activeTransport?.disconnect();
  if (noticeTimer !== null) {
    clearTimeout(noticeTimer);
    noticeTimer = null;
  }
  clearCatalogRetryTimer();
  clearStaleTimer();
  isStale.value = false;
  void releaseWakeLock();
  commandNotice.value = null;
  catalogError.value = null;
  linkedDevices.value = [];
  rescanBusy.value = false;
  notifiedPickActions.clear();
  sessionAuth.value = null;
  saveSession(null);
  kindredState.value = null;
  catalog.value = null;
  pendingCommand.value = null;
  lastResyncMs.value = null;
  connectionStatus.value = 'unpaired';
  if (errorMessage) {
    pairingError.value = errorMessage;
  }
}

export async function triggerManualResync(): Promise<void> {
  await getOrCreateTransport().resyncNow('manual', { force: true });
}

export async function triggerLcuRescan(): Promise<void> {
  if (rescanBusy.value || !sessionAuth.value) {
    return;
  }
  rescanBusy.value = true;
  try {
    const res = await getOrCreateTransport().rescanLcu();
    showNotice(res.lcuConnected || res.lockfileFound ? 'info' : 'warn', res.message, 4000);
  } catch (err) {
    showNotice(
      'error',
      err instanceof Error ? err.message : FRIENDLY_MESSAGES.noLambConnection,
      4000,
    );
  } finally {
    rescanBusy.value = false;
  }
}

export async function refreshLinkedDevices(): Promise<void> {
  if (!sessionAuth.value) {
    return;
  }
  devicesLoading.value = true;
  try {
    const data = await getOrCreateTransport().fetchDevices();
    linkedDevices.value = data.devices;
  } catch {
    // No bloquear la modal si falla momentáneamente.
  } finally {
    devicesLoading.value = false;
  }
}

export async function revokeLinkedDevice(deviceId: string): Promise<void> {
  if (!sessionAuth.value) {
    return;
  }
  try {
    await getOrCreateTransport().revokeDevice(deviceId);
    if (deviceId === sessionAuth.value.deviceId) {
      unpairDevice();
      return;
    }
    linkedDevices.value = linkedDevices.value.filter((d) => d.id !== deviceId);
    showNotice('info', 'Dispositivo desvinculado.', 3000);
  } catch (err) {
    showNotice(
      'error',
      err instanceof Error ? err.message : FRIENDLY_MESSAGES.noLambConnection,
    );
  }
}

export async function fetchFriendsList(): Promise<FriendSummary[]> {
  return getOrCreateTransport().fetchFriends();
}

export async function fetchRecommendedRunes(
  championId: number,
  position: string,
  mapId: number,
): Promise<RecommendedRunePage[]> {
  return getOrCreateTransport().fetchRecommendedRunes(championId, position, mapId);
}

export async function fetchChampSelectSkins(): Promise<ChampSelectSkinsResponse> {
  return getOrCreateTransport().fetchChampSelectSkins();
}

export async function fetchReadOnlyChat(
  scope: 'lobby' | 'champSelect',
): Promise<ReadOnlyChatResponse> {
  return getOrCreateTransport().fetchReadOnlyChat(scope);
}

async function handleQrPairParam(pairCode: string, transport: TransportClient): Promise<void> {
  const existing = sessionAuth.value;
  if (existing) {
    const validity = await transport.verifyTokenValid(existing.token);
    if (validity === 'valid') {
      transport.connect(existing.token);
      showNotice('info', FRIENDLY_MESSAGES.alreadyPaired, 4500);
      void ensureCatalogLoaded();
      return;
    }
    if (validity === 'offline') {
      transport.connect(existing.token);
      showNotice('warn', FRIENDLY_MESSAGES.noLambConnection, 4500);
      return;
    }
    // Token previo revocado: limpiar sesión anterior y canjear el nuevo QR.
    unpairDevice();
  }
  void pairWithCode(pairCode);
}

export function initSession(): () => void {
  const transport = getOrCreateTransport();

  if (typeof window !== 'undefined') {
    const url = new URL(window.location.href);
    const pairCode = url.searchParams.get('pair');
    if (pairCode) {
      url.searchParams.delete('pair');
      window.history.replaceState({}, '', url.pathname + url.search + url.hash);
      void handleQrPairParam(pairCode, transport);
    } else if (sessionAuth.value) {
      transport.connect(sessionAuth.value.token);
      void ensureCatalogLoaded();
    }

    audioUnlockCleanup?.();
    audioUnlockCleanup = installAudioUnlock();

    installPromptCleanup?.();
    installPromptCleanup = initInstallPrompt();

    lifecycleCleanup?.();
    const onVisibility = () => {
      if (document.visibilityState === 'visible') {
        void transport.resyncNow('visibilitychange');
        void syncWakeLockForPhase(kindredState.value?.phase ?? null);
        if (catalogError.value && sessionAuth.value) {
          void ensureCatalogLoaded();
        }
      }
    };
    const onPageShow = () => {
      void transport.resyncNow('pageshow');
    };
    const onOnline = () => {
      void transport.resyncNow('online', { force: true });
      if (catalogError.value && sessionAuth.value) {
        void ensureCatalogLoaded();
      }
    };
    const onFocus = () => {
      void transport.resyncNow('focus');
    };

    document.addEventListener('visibilitychange', onVisibility);
    window.addEventListener('pageshow', onPageShow);
    window.addEventListener('online', onOnline);
    window.addEventListener('focus', onFocus);

    lifecycleCleanup = () => {
      document.removeEventListener('visibilitychange', onVisibility);
      window.removeEventListener('pageshow', onPageShow);
      window.removeEventListener('online', onOnline);
      window.removeEventListener('focus', onFocus);
    };
  }

  return () => {
    lifecycleCleanup?.();
    lifecycleCleanup = null;
    audioUnlockCleanup?.();
    audioUnlockCleanup = null;
    installPromptCleanup?.();
    installPromptCleanup = null;
    clearCatalogRetryTimer();
    clearStaleTimer();
    isStale.value = false;
    void releaseWakeLock();
  };
}
