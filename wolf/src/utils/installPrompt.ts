import { signal } from '@preact/signals';

export const INSTALL_DISMISSED_STORAGE_KEY = 'kindred.wolf.installDismissed.v1';

export type InstallMode = 'standalone' | 'native' | 'ios' | 'android-lan' | 'desktop-other';

export interface InstallCopy {
  title: string;
  subtitle: string;
  ctaLabel: string;
  steps: string[];
}

export interface BeforeInstallPromptEvent extends Event {
  prompt(): Promise<void>;
  userChoice: Promise<{ outcome: 'accepted' | 'dismissed' }>;
}

function detectIsStandalone(): boolean {
  if (typeof window === 'undefined') {
    return false;
  }
  const mqStandalone =
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(display-mode: standalone)').matches;
  const navStandalone = Boolean(
    (navigator as unknown as { standalone?: boolean }).standalone,
  );
  return mqStandalone || navStandalone;
}

function loadDismissed(): boolean {
  if (typeof localStorage === 'undefined') {
    return false;
  }
  try {
    return localStorage.getItem(INSTALL_DISMISSED_STORAGE_KEY) === '1';
  } catch {
    return false;
  }
}

function saveDismissed(dismissed: boolean): void {
  if (typeof localStorage === 'undefined') {
    return;
  }
  try {
    if (dismissed) {
      localStorage.setItem(INSTALL_DISMISSED_STORAGE_KEY, '1');
    } else {
      localStorage.removeItem(INSTALL_DISMISSED_STORAGE_KEY);
    }
  } catch {
    // Ignorar errores de almacenamiento.
  }
}

export const isStandalone = signal<boolean>(detectIsStandalone());
export const nativeInstallAvailable = signal<boolean>(false);
export const installBannerDismissed = signal<boolean>(loadDismissed());

let deferredPrompt: BeforeInstallPromptEvent | null = null;

export function detectInstallMode(env: {
  isStandalone: boolean;
  hasNativePrompt: boolean;
  userAgent: string;
  maxTouchPoints?: number;
}): InstallMode {
  if (env.isStandalone) {
    return 'standalone';
  }
  if (env.hasNativePrompt) {
    return 'native';
  }
  const ua = env.userAgent;
  if (/iPhone|iPad|iPod/i.test(ua) || (/Macintosh/i.test(ua) && (env.maxTouchPoints ?? 0) > 1)) {
    return 'ios';
  }
  if (/Android/i.test(ua)) {
    return 'android-lan';
  }
  return 'desktop-other';
}

export function getInstallCopy(mode: InstallMode): InstallCopy {
  switch (mode) {
    case 'native':
      return {
        title: 'Instalá Wolf en tu celular',
        subtitle: 'Abrilo como app desde tu pantalla de inicio en un toque.',
        ctaLabel: 'Instalar Wolf',
        steps: [],
      };
    case 'ios':
      return {
        title: 'Agregá Wolf a tu pantalla de inicio',
        subtitle: 'Abrilo en pantalla completa sin la barra del navegador.',
        ctaLabel: 'Ver pasos',
        steps: [
          'Tocá Compartir (↑) en la barra inferior de Safari.',
          'Elegí «Agregar a pantalla de inicio» y confirmá con «Agregar».',
        ],
      };
    case 'android-lan':
      return {
        title: 'Guardá Wolf en tu pantalla de inicio',
        subtitle: 'Abrilo directo con su ícono sin volver a escanear el QR.',
        ctaLabel: 'Cómo hacerlo',
        steps: [
          'Tocá el menú del navegador (⋮) en la esquina.',
          'Elegí «Agregar a pantalla de inicio» o «Instalar app» → «Crear acceso directo».',
          'En red local (HTTP) Android crea un acceso directo; mantiene tu sesión vinculada.',
        ],
      };
    case 'desktop-other':
      return {
        title: 'Agregá Wolf a tu pantalla de inicio',
        subtitle: 'Guardá un acceso directo desde el menú de tu navegador.',
        ctaLabel: 'Cómo hacerlo',
        steps: [
          'Abrí el menú del navegador y elegí «Agregar a pantalla de inicio» o «Instalar».',
        ],
      };
    case 'standalone':
      return {
        title: 'Wolf instalado',
        subtitle: 'Ya estás usando Wolf desde tu pantalla de inicio.',
        ctaLabel: '',
        steps: [],
      };
  }
}

export function getCurrentInstallMode(): InstallMode {
  const ua = typeof navigator !== 'undefined' ? navigator.userAgent : '';
  const maxTouchPoints = typeof navigator !== 'undefined' ? navigator.maxTouchPoints : 0;
  return detectInstallMode({
    isStandalone: isStandalone.value,
    hasNativePrompt: nativeInstallAvailable.value,
    userAgent: ua,
    maxTouchPoints,
  });
}

export function dismissInstallBanner(): void {
  installBannerDismissed.value = true;
  saveDismissed(true);
}

export function resetInstallBannerForNewPair(): void {
  if (!isStandalone.value) {
    installBannerDismissed.value = false;
    saveDismissed(false);
  }
}

export async function triggerNativeInstall(): Promise<'accepted' | 'dismissed' | 'unavailable'> {
  const ev = deferredPrompt;
  if (!ev) {
    return 'unavailable';
  }
  deferredPrompt = null;
  nativeInstallAvailable.value = false;
  try {
    await ev.prompt();
    const { outcome } = await ev.userChoice;
    if (outcome === 'accepted') {
      dismissInstallBanner();
    }
    return outcome;
  } catch {
    return 'dismissed';
  }
}

export function initInstallPrompt(): () => void {
  if (typeof window === 'undefined') {
    return () => {};
  }

  if (window.isSecureContext && typeof navigator !== 'undefined' && 'serviceWorker' in navigator) {
    void navigator.serviceWorker.register('/sw.js').catch(() => {});
  }

  isStandalone.value = detectIsStandalone();

  const onBeforeInstallPrompt = (e: Event) => {
    e.preventDefault();
    deferredPrompt = e as BeforeInstallPromptEvent;
    nativeInstallAvailable.value = true;
  };

  const onAppInstalled = () => {
    deferredPrompt = null;
    nativeInstallAvailable.value = false;
    isStandalone.value = true;
    dismissInstallBanner();
  };

  const mq =
    typeof window.matchMedia === 'function'
      ? window.matchMedia('(display-mode: standalone)')
      : null;
  const onDisplayModeChange = (ev: MediaQueryListEvent) => {
    isStandalone.value = ev.matches || detectIsStandalone();
  };

  window.addEventListener('beforeinstallprompt', onBeforeInstallPrompt);
  window.addEventListener('appinstalled', onAppInstalled);
  if (mq && typeof mq.addEventListener === 'function') {
    mq.addEventListener('change', onDisplayModeChange);
  }

  return () => {
    window.removeEventListener('beforeinstallprompt', onBeforeInstallPrompt);
    window.removeEventListener('appinstalled', onAppInstalled);
    if (mq && typeof mq.removeEventListener === 'function') {
      mq.removeEventListener('change', onDisplayModeChange);
    }
  };
}
