import { useEffect, useState } from 'preact/hooks';
import { InstallBanner } from './components/InstallBanner';
import { InvitationsBanner } from './components/InvitationsBanner';
import { phaseKey } from './net/types';
import {
  catalogError,
  commandNotice,
  connectionStatus,
  initSession,
  isStale,
  kindredState,
  retryCatalogLoad,
  sessionAuth,
  triggerManualResync,
} from './store/session';
import { FRIENDLY_MESSAGES } from './utils/errors';
import { ChampSelectView } from './views/ChampSelectView';
import { HeaderBar } from './views/HeaderBar';
import { IdleView } from './views/IdleView';
import { LegalModal } from './views/LegalModal';
import { LobbyView } from './views/LobbyView';
import { PairingView } from './views/PairingView';
import { ReadyCheckOverlay } from './views/ReadyCheckOverlay';

export function App() {
  const [infoOpen, setInfoOpen] = useState(false);

  useEffect(() => {
    return initSession();
  }, []);

  const state = kindredState.value;
  const isOffline = Boolean(sessionAuth.value) && connectionStatus.value === 'offline';
  const controlsStale = Boolean(sessionAuth.value) && isStale.value;

  const renderMain = () => {
    if (!sessionAuth.value) {
      return <PairingView />;
    }
    if (!state) {
      return <IdleView />;
    }
    if (state.phase === 'ChampSelect') {
      return <ChampSelectView />;
    }
    if (
      state.lobby &&
      state.lobby.queueId > 0 &&
      (state.phase === 'Lobby' ||
        state.phase === 'Matchmaking' ||
        state.phase === 'ReadyCheck' ||
        state.phase === 'None')
    ) {
      return <LobbyView />;
    }
    return <IdleView />;
  };

  const showInvitations =
    Boolean(sessionAuth.value) &&
    state !== null &&
    state.lcuConnected &&
    !['Disconnected', 'ChampSelect', 'InProgress', 'Reconnect', 'ReadyCheck'].includes(
      phaseKey(state.phase),
    );

  const showInstallBanner =
    Boolean(sessionAuth.value) &&
    !['ChampSelect', 'ReadyCheck'].includes(phaseKey(state?.phase ?? 'None'));

  return (
    <main class="app-shell">
      <HeaderBar onOpenInfo={() => setInfoOpen(true)} />
      {showInstallBanner && <InstallBanner />}
      {isOffline && (
        <div class="status-banner warn" role="status" aria-live="polite">
          <span>
            {FRIENDLY_MESSAGES.noLambConnection} Reintentando automáticamente…
          </span>
          <button
            type="button"
            class="mini-pill-btn"
            onClick={() => void triggerManualResync()}
          >
            Reintentar
          </button>
        </div>
      )}
      {sessionAuth.value && controlsStale && !isOffline && (
        <div class="status-banner warn" role="status" aria-live="polite">
          <span>
            Reconectando… controles pausados para evitar acciones sobre un estado viejo.
          </span>
          <button
            type="button"
            class="mini-pill-btn"
            onClick={() => void triggerManualResync()}
          >
            Reintentar
          </button>
        </div>
      )}
      {sessionAuth.value && catalogError.value && !isOffline && (
        <div class="status-banner warn" role="status" aria-live="polite">
          <span>{catalogError.value}</span>
          <button
            type="button"
            class="mini-pill-btn"
            onClick={() => void retryCatalogLoad()}
          >
            Reintentar
          </button>
        </div>
      )}
      {sessionAuth.value && commandNotice.value && (
        <div class={`notice-bar ${commandNotice.value.tone}`} role="status">
          {commandNotice.value.text}
        </div>
      )}
      <div class={controlsStale ? 'app-content stale-guard' : 'app-content'} aria-disabled={controlsStale || undefined}>
        {showInvitations && <InvitationsBanner />}
        {renderMain()}
        {sessionAuth.value && <ReadyCheckOverlay />}
      </div>
      {infoOpen && <LegalModal onClose={() => setInfoOpen(false)} />}
    </main>
  );
}
