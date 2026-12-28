import { describe, expect, it } from 'vitest';
import { FRIENDLY_MESSAGES, friendlyCommandError, friendlyPairError } from './errors';

describe('friendly error mappers', () => {
  it('maps pairing failures to actionable Spanish copy', () => {
    expect(friendlyPairError('código inválido', 401)).toBe(FRIENDLY_MESSAGES.pinInvalidOrExpired);
    expect(friendlyPairError('Failed to fetch')).toBe(FRIENDLY_MESSAGES.noLambConnection);
    expect(friendlyPairError('Demasiados intentos fallidos', 401)).toBe(
      FRIENDLY_MESSAGES.tooManyAttempts,
    );
  });

  it('maps command failures without leaking raw errors', () => {
    expect(friendlyCommandError('no autorizado', 401)).toBe(FRIENDLY_MESSAGES.deviceRevoked);
    expect(friendlyCommandError('LCU HTTP 500', 502)).toBe(FRIENDLY_MESSAGES.actionStale);
    expect(friendlyCommandError('League of Legends no está conectado', 409)).toBe(
      FRIENDLY_MESSAGES.lolDisconnected,
    );
    expect(friendlyCommandError('Failed to fetch')).toBe(FRIENDLY_MESSAGES.noLambConnection);
  });
});
