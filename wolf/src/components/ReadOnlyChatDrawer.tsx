import { useEffect, useState } from 'preact/hooks';
import type { ChatMessageItem } from '../net/types';
import { fetchReadOnlyChat } from '../store/session';

interface ReadOnlyChatDrawerProps {
  scope: 'lobby' | 'champSelect';
}

/**
 * Cajón secundario y discreto de chat del equipo (solo lectura).
 * Permanece oculto por defecto y solo consulta a la LCU mientras está desplegado.
 */
export function ReadOnlyChatDrawer({ scope }: ReadOnlyChatDrawerProps) {
  const [open, setOpen] = useState(false);
  const [messages, setMessages] = useState<ChatMessageItem[]>([]);
  const [available, setAvailable] = useState(true);
  const [loading, setLoading] = useState(false);

  const load = async (silent = false) => {
    if (!silent) setLoading(true);
    try {
      const data = await fetchReadOnlyChat(scope);
      setAvailable(data.available);
      setMessages(data.messages);
    } catch {
      // Fallo silencioso: utilidad secundaria no bloqueante.
    } finally {
      if (!silent) setLoading(false);
    }
  };

  useEffect(() => {
    if (!open) {
      return;
    }
    void load(false);
    const id = setInterval(() => {
      if (typeof document !== 'undefined' && document.visibilityState !== 'visible') {
        return;
      }
      void load(true);
    }, 3000);
    return () => clearInterval(id);
  }, [open, scope]);

  return (
    <section class="chat-drawer">
      <button
        type="button"
        class="chat-drawer-toggle"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
      >
        <span class="chat-drawer-label">
          <svg
            width="16"
            height="16"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" />
          </svg>
          Chat del equipo
          <span class="chat-readonly-tag">Solo lectura</span>
        </span>
        <span class="chat-chevron">{open ? 'Ocultar' : 'Mostrar'}</span>
      </button>

      {open && (
        <div class="chat-drawer-body">
          {loading && messages.length === 0 ? (
            <p class="muted">Cargando mensajes…</p>
          ) : !available ? (
            <p class="muted">Todavía no hay sala de chat activa.</p>
          ) : messages.length === 0 ? (
            <p class="muted">Sin mensajes todavía.</p>
          ) : (
            <div class="chat-messages">
              {messages.map((m) => (
                <div
                  key={m.id}
                  class={`chat-msg ${m.isSystem ? 'system' : m.isSelf ? 'self' : ''}`}
                >
                  {!m.isSystem && <span class="chat-author">{m.author}:</span>}{' '}
                  <span class="chat-text">{m.body}</span>
                </div>
              ))}
            </div>
          )}
          <div class="chat-drawer-footer">
            <button
              type="button"
              class="mini-pill-btn"
              onClick={() => void load(false)}
            >
              Actualizar
            </button>
          </div>
        </div>
      )}
    </section>
  );
}
