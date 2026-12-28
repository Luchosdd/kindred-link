import { afterEach, describe, expect, it, vi } from 'vitest';
import { releaseWakeLock, syncWakeLockForPhase } from './wakeLock';

describe('wakeLock', () => {
  afterEach(async () => {
    await releaseWakeLock();
    vi.unstubAllGlobals();
  });

  it('acquires screen wake lock only in ChampSelect and releases on InProgress', async () => {
    const release = vi.fn(async () => {
      sentinel.released = true;
    });
    const sentinel = { released: false, release };
    const request = vi.fn(async () => sentinel);

    vi.stubGlobal('navigator', { wakeLock: { request } });
    vi.stubGlobal('document', { visibilityState: 'visible' });

    expect(await syncWakeLockForPhase('Lobby')).toBe(false);
    expect(request).not.toHaveBeenCalled();

    expect(await syncWakeLockForPhase('ChampSelect')).toBe(true);
    expect(request).toHaveBeenCalledTimes(1);
    expect(request).toHaveBeenCalledWith('screen');

    // Llamar de nuevo en ChampSelect reutiliza el lock activo
    expect(await syncWakeLockForPhase('ChampSelect')).toBe(true);
    expect(request).toHaveBeenCalledTimes(1);

    // Al pasar a InProgress se libera automáticamente
    expect(await syncWakeLockForPhase('InProgress')).toBe(false);
    expect(release).toHaveBeenCalledTimes(1);
  });

  it('fails silently when Wake Lock API is unsupported', async () => {
    vi.stubGlobal('navigator', {});
    expect(await syncWakeLockForPhase('ChampSelect')).toBe(false);
  });
});
