import { useState } from 'preact/hooks';
import {
  dismissInstallBanner,
  getCurrentInstallMode,
  getInstallCopy,
  installBannerDismissed,
  isStandalone,
  triggerNativeInstall,
} from '../utils/installPrompt';

export function InstallBanner() {
  const [expanded, setExpanded] = useState(false);
  const [installing, setInstalling] = useState(false);

  if (isStandalone.value || installBannerDismissed.value) {
    return null;
  }

  const mode = getCurrentInstallMode();
  const copy = getInstallCopy(mode);

  const handleAction = async () => {
    if (mode === 'native') {
      setInstalling(true);
      try {
        await triggerNativeInstall();
      } finally {
        setInstalling(false);
      }
      return;
    }
    setExpanded((prev) => !prev);
  };

  return (
    <aside class="install-banner" aria-label="Guardar Wolf en tu pantalla de inicio">
      <div class="install-banner-top">
        <img class="install-banner-icon" src="/icons/icon-192.png" alt="" width="28" height="28" />
        <div class="install-banner-text">
          <div class="install-banner-title">{copy.title}</div>
          <div class="muted">{copy.subtitle}</div>
        </div>
        <button
          type="button"
          class="install-close-btn"
          aria-label="Cerrar aviso"
          onClick={dismissInstallBanner}
        >
          ✕
        </button>
      </div>
      <div class="install-banner-actions">
        <button
          type="button"
          class={mode === 'native' ? 'btn btn-ivory btn-sm' : 'pill-action-btn invite'}
          disabled={installing}
          onClick={() => void handleAction()}
        >
          {installing
            ? 'Abriendo…'
            : mode === 'native'
              ? copy.ctaLabel
              : expanded
                ? 'Ocultar pasos'
                : copy.ctaLabel}
        </button>
        <button
          type="button"
          class="mini-pill-btn"
          onClick={dismissInstallBanner}
        >
          Ahora no
        </button>
      </div>
      {expanded && copy.steps.length > 0 && (
        <div class="install-steps-wrap">
          <ol class="install-steps">
            {copy.steps.map((step) => (
              <li key={step}>{step}</li>
            ))}
          </ol>
          <button
            type="button"
            class="mini-pill-btn"
            onClick={dismissInstallBanner}
          >
            Entendido
          </button>
        </div>
      )}
    </aside>
  );
}
