import { connectionStatus, triggerManualResync } from '../store/session';

interface HeaderBarProps {
  onOpenInfo: () => void;
}

export function HeaderBar({ onOpenInfo }: HeaderBarProps) {
  const status = connectionStatus.value;
  const label =
    status === 'live'
      ? 'En vivo'
      : status === 'syncing' || status === 'connecting' || status === 'offline'
        ? 'Reconectando…'
        : 'Sin vincular';

  return (
    <header class="header-bar">
      <div class="header-brand">
        <img class="header-logo" src="/icons/icon-192.png" alt="Wolf" />
        <span class="header-title">Wolf</span>
      </div>

      <div class="header-actions">
        <span class={`status-inline ${status}`} aria-live="polite">
          <span class="status-dot" />
          {label}
        </span>
        {status !== 'unpaired' && (
          <button
            class="ghost-icon-btn"
            type="button"
            title="Resincronizar ahora"
            aria-label="Resincronizar ahora"
            onClick={() => void triggerManualResync()}
          >
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M21 12a9 9 0 1 1-2.64-6.36L21 8" />
              <path d="M21 3v5h-5" />
            </svg>
          </button>
        )}
        <button
          class="ghost-icon-btn"
          type="button"
          title="Información y aviso legal"
          aria-label="Información y aviso legal"
          onClick={onOpenInfo}
        >
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="12" cy="12" r="9" />
            <path d="M12 16v-4" />
            <path d="M12 8h.01" />
          </svg>
        </button>
      </div>
    </header>
  );
}
