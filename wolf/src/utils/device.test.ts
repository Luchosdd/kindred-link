import { describe, expect, it } from 'vitest';
import { detectDeviceNameFromSignals } from './device';

describe('detectDeviceNameFromSignals', () => {
  it('formats Samsung with Brave from Client Hints', () => {
    const label = detectDeviceNameFromSignals(
      'Mozilla/5.0 (Linux; Android 14; K) AppleWebKit/537.36 Chrome/126.0.0.0 Mobile Safari/537.36',
      { model: 'SM-S918B', brands: ['Chromium', 'Brave'], isBrave: true },
    );
    expect(label).toBe('Samsung · Brave');
  });

  it('formats iPhone with Safari', () => {
    const label = detectDeviceNameFromSignals(
      'Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 Version/17.5 Mobile/15E148 Safari/604.1',
    );
    expect(label).toBe('iPhone · Safari');
  });

  it('formats generic Android with Chrome', () => {
    const label = detectDeviceNameFromSignals(
      'Mozilla/5.0 (Linux; Android 14; K) AppleWebKit/537.36 Chrome/126.0.0.0 Mobile Safari/537.36',
    );
    expect(label).toBe('Android · Chrome');
  });

  it('returns undefined when user agent is unknown so Lamb uses Celular #N', () => {
    expect(detectDeviceNameFromSignals('CustomAgent/1.0')).toBeUndefined();
  });
});
