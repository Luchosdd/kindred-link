export const CLIENT_INSTANCE_ID_KEY = 'kindred.wolf.clientInstanceId.v1';

export interface DeviceHintSignals {
  model?: string;
  brands?: string[];
  isBrave?: boolean;
}

/**
 * Obtiene o crea un identificador persistente del navegador/instalación PWA
 * para evitar dispositivos duplicados al volver a escanear el QR o ingresar el PIN.
 */
export function getOrCreateClientInstanceId(): string {
  if (typeof localStorage === 'undefined') {
    return generateInstanceId();
  }
  try {
    const existing = localStorage.getItem(CLIENT_INSTANCE_ID_KEY)?.trim();
    if (existing && existing.length >= 8) {
      return existing;
    }
    const created = generateInstanceId();
    localStorage.setItem(CLIENT_INSTANCE_ID_KEY, created);
    return created;
  } catch {
    return generateInstanceId();
  }
}

function generateInstanceId(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID();
  }
  const bytes = new Uint8Array(16);
  if (typeof crypto !== 'undefined' && typeof crypto.getRandomValues === 'function') {
    crypto.getRandomValues(bytes);
  } else {
    for (let i = 0; i < bytes.length; i += 1) {
      bytes[i] = Math.floor(Math.random() * 256);
    }
  }
  return Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
}

/**
 * Deriva un nombre legible sin permisos invasivos a partir de User-Agent / Client Hints.
 * Ejemplo: "Samsung · Brave", "iPhone · Safari", "Pixel · Chrome".
 */
export function detectDeviceNameFromSignals(
  ua: string,
  hint?: DeviceHintSignals,
): string | undefined {
  const model = hint?.model?.trim() ?? '';
  const combined = `${model} ${ua}`;

  let device: string | null = null;
  if (/iPhone/i.test(combined)) {
    device = 'iPhone';
  } else if (/iPad/i.test(combined)) {
    device = 'iPad';
  } else if (/\bSM-[A-Z0-9]+/i.test(combined) || /SamsungBrowser|Samsung/i.test(combined)) {
    device = 'Samsung';
  } else if (/Pixel\s*\d*/i.test(combined)) {
    device = 'Pixel';
  } else if (/Redmi|POCO|Xiaomi|\bMi\s|\bM2\d{3}/i.test(combined)) {
    device = 'Xiaomi';
  } else if (/Motorola|\bmoto\s/i.test(combined)) {
    device = 'Motorola';
  } else if (/Android/i.test(ua)) {
    device = 'Android';
  } else if (/Windows/i.test(ua)) {
    device = 'PC Windows';
  } else if (/Macintosh/i.test(ua)) {
    device = 'Mac';
  }

  if (!device) {
    return undefined;
  }

  const brandList = (hint?.brands ?? []).join(' ');
  let browser: string | null = null;
  if (hint?.isBrave || /Brave/i.test(ua) || /Brave/i.test(brandList)) {
    browser = 'Brave';
  } else if (/EdgA|EdgiOS|Edg\//i.test(ua) || /Edge/i.test(brandList)) {
    browser = 'Edge';
  } else if (/OPR\/|Opera/i.test(ua) || /Opera/i.test(brandList)) {
    browser = 'Opera';
  } else if (/Firefox|FxiOS/i.test(ua)) {
    browser = 'Firefox';
  } else if (/SamsungBrowser/i.test(ua)) {
    browser = 'Samsung Internet';
  } else if (/CriOS|Chrome\//i.test(ua) || /Chrome/i.test(brandList)) {
    browser = 'Chrome';
  } else if (/Safari\//i.test(ua) && (device === 'iPhone' || device === 'iPad' || device === 'Mac')) {
    browser = 'Safari';
  }

  return browser ? `${device} · ${browser}` : device;
}

export function detectDeviceLabel(): string | undefined {
  if (typeof navigator === 'undefined') {
    return undefined;
  }
  const nav = navigator as Navigator & {
    userAgentData?: { model?: string; brands?: Array<{ brand: string }> };
    brave?: unknown;
  };
  const brands = nav.userAgentData?.brands?.map((b) => b.brand) ?? [];
  const isBrave = Boolean(nav.brave);
  return detectDeviceNameFromSignals(navigator.userAgent, {
    model: nav.userAgentData?.model,
    brands,
    isBrave,
  });
}
