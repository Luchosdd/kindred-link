export const FRIENDLY_MESSAGES = {
  noLambConnection:
    'Sin conexión con Lamb — verificá que la PC esté encendida y en el mismo Wi-Fi.',
  pinInvalidOrExpired: 'PIN incorrecto o vencido — generá un código nuevo desde Lamb.',
  deviceRevoked: 'Este dispositivo fue desvinculado desde la PC.',
  actionStale: 'La acción no se aplicó porque cambió el turno o la fase en el cliente.',
  lolDisconnected: 'Cliente de League of Legends no detectado — en espera.',
  catalogRetry: 'No se pudieron descargar los datos del parche (reintentando...).',
  alreadyPaired: 'Este dispositivo ya está vinculado.',
  tooManyAttempts: 'Demasiados intentos fallidos — generá un código nuevo desde Lamb.',
} as const;

export function isNetworkError(err: unknown): boolean {
  if (!(err instanceof Error)) {
    return false;
  }
  if (err.name === 'AbortError' || err.name === 'TypeError') {
    return true;
  }
  return /failed to fetch|networkerror|load failed|network request failed/i.test(err.message);
}

export function friendlyPairError(rawMessage?: string, status?: number): string {
  const msg = (rawMessage ?? '').trim();
  if (msg) {
    if (/demasiados intentos/i.test(msg)) {
      return FRIENDLY_MESSAGES.tooManyAttempts;
    }
    if (/pin|código|expir|inválido|no hay ningún/i.test(msg)) {
      return FRIENDLY_MESSAGES.pinInvalidOrExpired;
    }
    if (/failed to fetch|network|abort/i.test(msg)) {
      return FRIENDLY_MESSAGES.noLambConnection;
    }
  }
  if (status === 401) {
    return FRIENDLY_MESSAGES.pinInvalidOrExpired;
  }
  return msg || FRIENDLY_MESSAGES.noLambConnection;
}

export function friendlyCommandError(rawMessage?: string, status?: number): string {
  const msg = (rawMessage ?? '').trim();
  if (status === 401) {
    return FRIENDLY_MESSAGES.deviceRevoked;
  }
  if (status === 409 || /no está conectado|no detectado/i.test(msg)) {
    return FRIENDLY_MESSAGES.lolDisconnected;
  }
  if (
    status === 502 ||
    /cambió el turno|fase cambió|error ejecutando comando|lcu/i.test(msg)
  ) {
    return FRIENDLY_MESSAGES.actionStale;
  }
  if (/failed to fetch|network|abort/i.test(msg)) {
    return FRIENDLY_MESSAGES.noLambConnection;
  }
  return msg || FRIENDLY_MESSAGES.actionStale;
}
