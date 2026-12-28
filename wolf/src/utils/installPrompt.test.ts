import { describe, expect, it } from 'vitest';
import { detectInstallMode, getInstallCopy } from './installPrompt';

describe('installPrompt', () => {
  it('detects standalone mode above all other signals', () => {
    expect(
      detectInstallMode({
        isStandalone: true,
        hasNativePrompt: true,
        userAgent: 'Mozilla/5.0 (Linux; Android 14)',
      }),
    ).toBe('standalone');
  });

  it('prefers native beforeinstallprompt when available', () => {
    expect(
      detectInstallMode({
        isStandalone: false,
        hasNativePrompt: true,
        userAgent: 'Mozilla/5.0 (Linux; Android 14)',
      }),
    ).toBe('native');
  });

  it('detects iPhone and iPadOS desktop-class Safari UA', () => {
    expect(
      detectInstallMode({
        isStandalone: false,
        hasNativePrompt: false,
        userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)',
      }),
    ).toBe('ios');

    expect(
      detectInstallMode({
        isStandalone: false,
        hasNativePrompt: false,
        userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)',
        maxTouchPoints: 5,
      }),
    ).toBe('ios');
  });

  it('detects Android LAN and desktop fallback', () => {
    expect(
      detectInstallMode({
        isStandalone: false,
        hasNativePrompt: false,
        userAgent: 'Mozilla/5.0 (Linux; Android 14; SM-S918B)',
      }),
    ).toBe('android-lan');

    expect(
      detectInstallMode({
        isStandalone: false,
        hasNativePrompt: false,
        userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)',
        maxTouchPoints: 0,
      }),
    ).toBe('desktop-other');
  });

  it('provides actionable Spanish copy and steps per mode', () => {
    const nativeCopy = getInstallCopy('native');
    expect(nativeCopy.ctaLabel).toBe('Instalar Wolf');
    expect(nativeCopy.steps).toEqual([]);

    const iosCopy = getInstallCopy('ios');
    expect(iosCopy.steps.length).toBeGreaterThanOrEqual(2);

    const androidCopy = getInstallCopy('android-lan');
    expect(androidCopy.steps.length).toBeGreaterThanOrEqual(2);
    expect(androidCopy.steps.join(' ')).toContain('acceso directo');
  });
});
