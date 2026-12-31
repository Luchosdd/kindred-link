import { useEffect, useState } from 'preact/hooks';
import { favoriteChampionIds } from '../store/favorites';
import {
  devicesLoading,
  kindredState,
  lastResyncMs,
  lastResyncReason,
  linkedDevices,
  refreshLinkedDevices,
  revokeLinkedDevice,
  sessionAuth,
  unpairDevice,
  updateFlashSlot,
} from '../store/session';
import {
  hapticEnabled,
  setHapticEnabled,
  setSoundEnabled,
  soundEnabled,
  triggerFeedback,
} from '../utils/feedback';
import {
  getCurrentInstallMode,
  getInstallCopy,
  isStandalone,
  triggerNativeInstall,
} from '../utils/installPrompt';

interface LegalModalProps {
  onClose: () => void;
}

export function LegalModal({ onClose }: LegalModalProps) {
  const auth = sessionAuth.value;
  const state = kindredState.value;
  const installMode = getCurrentInstallMode();
  const installCopy = getInstallCopy(installMode);
  const [stepsOpen, setStepsOpen] = useState(false);

  useEffect(() => {
    if (auth) {
      void refreshLinkedDevices();
    }
  }, [auth?.deviceId]);

  return (
    <div class="modal-backdrop" role="dialog" aria-modal="true" onClick={onClose}>
      <div class="modal-sheet sheet-scroll" onClick={(e) => e.stopPropagation()}>
        <div class="modal-header-row">
          <p class="section-title">kindred-link · Wolf</p>
          <button
            type="button"
            class="install-close-btn"
            aria-label="Cerrar"
            onClick={onClose}
          >
            ✕
          </button>
        </div>
        <p class="muted">
          Control remoto móvil en red local (LAN). Cero telemetría, cero conexiones externas desde
          el celular y 100% compatible con Riot Vanguard.
        </p>

        <div class="feedback-settings">
          <div class="kv-label">Alertas (partida, invitaciones y tu turno de pick)</div>
          <div class="feedback-row">
            <button
              type="button"
              class={`pill-action-btn ${soundEnabled.value ? 'toggle-on' : 'invite'}`}
              onClick={() => setSoundEnabled(!soundEnabled.value)}
            >
              Sonido: {soundEnabled.value ? 'Sí' : 'No'}
            </button>
            <button
              type="button"
              class={`pill-action-btn ${hapticEnabled.value ? 'toggle-on' : 'invite'}`}
              onClick={() => setHapticEnabled(!hapticEnabled.value)}
            >
              Vibración: {hapticEnabled.value ? 'Sí' : 'No'}
            </button>
            <button
              type="button"
              class="pill-action-btn invite"
              onClick={() => triggerFeedback('yourPickTurn')}
            >
              Probar
            </button>
          </div>
        </div>

        {auth && (
          <div class="feedback-settings">
            <div class="flash-pref-row">
              <div>
                <div class="kv-label">Tecla de Destello (Flash)</div>
                <p class="muted">Para páginas recomendadas (sincronizado con Lamb)</p>
              </div>
              <div class="segmented-control" role="group" aria-label="Tecla de Destello">
                {(['auto', 'd', 'f'] as const).map((opt) => {
                  const active = (state?.flashSlot ?? 'auto') === opt;
                  return (
                    <button
                      key={opt}
                      type="button"
                      class={`segmented-btn ${active ? 'active' : ''}`}
                      aria-pressed={active}
                      onClick={() => void updateFlashSlot(opt)}
                    >
                      {opt === 'auto' ? 'Auto' : opt.toUpperCase()}
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        )}

        <div class="install-modal-block">
          <div class="install-modal-header">
            <div class="kv-label">App en pantalla de inicio</div>
            {!isStandalone.value && installMode === 'native' && (
              <button
                type="button"
                class="btn btn-ivory btn-sm"
                onClick={() => void triggerNativeInstall()}
              >
                {installCopy.ctaLabel}
              </button>
            )}
            {!isStandalone.value && installMode !== 'native' && (
              <button
                type="button"
                class="mini-pill-btn"
                onClick={() => setStepsOpen((prev) => !prev)}
              >
                {stepsOpen ? 'Ocultar' : 'Ver pasos'}
              </button>
            )}
          </div>
          {isStandalone.value ? (
            <p class="muted">✓ Wolf ya está abierto desde tu pantalla de inicio.</p>
          ) : (
            <>
              <p class="muted">{installCopy.subtitle}</p>
              {installMode !== 'native' && stepsOpen && (
                <ol class="install-steps">
                  {installCopy.steps.map((step) => (
                    <li key={step}>{step}</li>
                  ))}
                </ol>
              )}
            </>
          )}
        </div>

        {auth && (
          <div class="kv-grid">
            <div class="kv-item">
              <div class="kv-label">Este dispositivo</div>
              <div class="kv-value">{auth.deviceName}</div>
            </div>
            <div class="kv-item">
              <div class="kv-label">Mains favoritos</div>
              <div class="kv-value">{favoriteChampionIds.value.length}</div>
            </div>
            <div class="kv-item">
              <div class="kv-label">Snapshot / Resync</div>
              <div class="kv-value">
                #{state?.seq ?? 0}
                {lastResyncMs.value !== null
                  ? ` · ${lastResyncMs.value}ms (${lastResyncReason.value ?? ''})`
                  : ''}
              </div>
            </div>
            <div class="kv-item">
              <div class="kv-label">Data Dragon</div>
              <div class="kv-value">
                {state?.ddragonVersion ?? '—'} · {state?.locale ?? 'es_MX'}
              </div>
            </div>
          </div>
        )}

        {auth && (
          <div class="device-list-block">
            <div class="kv-label">Dispositivos vinculados</div>
            {devicesLoading.value && linkedDevices.value.length === 0 ? (
              <p class="muted">Cargando dispositivos…</p>
            ) : linkedDevices.value.length === 0 ? (
              <p class="muted">Solo este dispositivo está vinculado.</p>
            ) : (
              <div class="device-list">
                {linkedDevices.value.map((dev) => {
                  const isSelf = dev.id === auth.deviceId;
                  return (
                    <div class="device-row" key={dev.id}>
                      <div class="device-meta">
                        <span class="device-name">{dev.name}</span>
                        {isSelf && <span class="device-self-tag">Este</span>}
                      </div>
                      <button
                        type="button"
                        class="mini-pill-btn danger"
                        onClick={() => {
                          void revokeLinkedDevice(dev.id);
                          if (isSelf) {
                            onClose();
                          }
                        }}
                      >
                        Desvincular
                      </button>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        )}

        <div class="legal-box">
          kindred-link isn&apos;t endorsed by Riot Games and doesn&apos;t reflect the views or
          opinions of Riot Games or anyone officially involved in producing or managing Riot Games
          properties. Riot Games, and all associated properties are trademarks or registered
          trademarks of Riot Games, Inc.
        </div>

        {auth && (
          <button
            class="btn btn-danger"
            type="button"
            onClick={() => {
              unpairDevice();
              onClose();
            }}
          >
            Desvincular este dispositivo
          </button>
        )}
        <button class="btn btn-secondary" type="button" onClick={onClose}>
          Cerrar
        </button>
      </div>
    </div>
  );
}
