import { dispatchCommand, kindredState, pendingCommand } from '../store/session';

export function InvitationsBanner() {
  const state = kindredState.value;
  const invitations = state?.receivedInvitations ?? [];
  if (invitations.length === 0) {
    return null;
  }

  const busy = pendingCommand.value !== null;

  return (
    <section class="invites-stack" aria-label="Invitaciones recibidas">
      {invitations.map((inv) => (
        <div class="card invite-card" key={inv.invitationId}>
          <div>
            <p class="section-title">Invitación recibida</p>
            <div class="kv-value">{inv.fromName}</div>
            <div class="muted">{inv.queueName}</div>
            {!inv.canAccept && (
              <div class="muted">No se puede aceptar en este estado</div>
            )}
          </div>
          <div class="invite-actions">
            <button
              type="button"
              class="btn btn-primary btn-sm"
              disabled={busy || !inv.canAccept}
              onClick={() =>
                void dispatchCommand({
                  type: 'acceptInvitation',
                  invitationId: inv.invitationId,
                })
              }
            >
              Aceptar
            </button>
            <button
              type="button"
              class="btn btn-secondary btn-sm"
              disabled={busy}
              onClick={() =>
                void dispatchCommand({
                  type: 'declineInvitation',
                  invitationId: inv.invitationId,
                })
              }
            >
              Rechazar
            </button>
          </div>
        </div>
      ))}
    </section>
  );
}
