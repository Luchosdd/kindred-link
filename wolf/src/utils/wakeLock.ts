import type { GameflowPhase } from '../net/types';

interface WakeLockSentinelLike {
  released: boolean;
  release(): Promise<void>;
}

interface NavigatorWithWakeLock {
  wakeLock?: {
    request(type: 'screen'): Promise<WakeLockSentinelLike>;
  };
}

let activeSentinel: WakeLockSentinelLike | null = null;
let requestInFlight = false;

/**
 * Mantiene la pantalla encendida únicamente durante Champ Select
 * y libera el bloqueo automáticamente en cualquier otra fase para ahorrar batería.
 */
export async function syncWakeLockForPhase(phase: GameflowPhase | null): Promise<boolean> {
  if (phase === 'ChampSelect') {
    return acquireWakeLock();
  }
  await releaseWakeLock();
  return false;
}

export async function acquireWakeLock(): Promise<boolean> {
  if (typeof document !== 'undefined' && document.visibilityState !== 'visible') {
    return false;
  }
  if (activeSentinel && !activeSentinel.released) {
    return true;
  }
  if (requestInFlight || typeof navigator === 'undefined') {
    return false;
  }
  const wakeLock = (navigator as NavigatorWithWakeLock).wakeLock;
  if (!wakeLock || typeof wakeLock.request !== 'function') {
    return false;
  }

  requestInFlight = true;
  try {
    const sentinel = await wakeLock.request('screen');
    activeSentinel = sentinel;
    return true;
  } catch {
    return false;
  } finally {
    requestInFlight = false;
  }
}

export async function releaseWakeLock(): Promise<void> {
  const sentinel = activeSentinel;
  activeSentinel = null;
  if (!sentinel || sentinel.released) {
    return;
  }
  try {
    await sentinel.release();
  } catch {
    // Ignorar errores si el sistema ya liberó el lock.
  }
}
