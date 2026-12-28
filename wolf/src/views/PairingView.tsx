import { useState } from 'preact/hooks';
import { pairWithCode, pairingBusy, pairingError } from '../store/session';

export function PairingView() {
  const [pin, setPin] = useState('');
  const [deviceName, setDeviceName] = useState('');

  const onSubmit = (ev: Event) => {
    ev.preventDefault();
    void pairWithCode(pin, deviceName.trim() || undefined);
  };

  return (
    <section class="card pairing-card">
      <img class="pairing-logo" src="/icons/icon-192.png" alt="Wolf — Kindred Link" />
      <h1 class="pairing-title">Vincular Wolf</h1>
      <p class="muted">
        Escaneá el código QR desde <strong>Lamb</strong> en tu PC o ingresá el PIN de 6 dígitos
        (válido por 120 s, un solo uso).
      </p>

      {pairingError.value && <div class="notice-bar error">{pairingError.value}</div>}

      <form class="pairing-form" onSubmit={onSubmit}>
        <input
          class="text-input pin-input"
          type="text"
          inputMode="numeric"
          autoComplete="one-time-code"
          maxLength={6}
          placeholder="000000"
          value={pin}
          onInput={(e) => setPin((e.currentTarget as HTMLInputElement).value.replace(/\D/g, ''))}
        />
        <input
          class="text-input"
          type="text"
          maxLength={32}
          placeholder="Nombre opcional (ej. Mi celular)"
          value={deviceName}
          onInput={(e) => setDeviceName((e.currentTarget as HTMLInputElement).value)}
        />
        <button class="btn btn-primary" type="submit" disabled={pairingBusy.value}>
          {pairingBusy.value ? 'Vinculando…' : 'Conectar con Lamb'}
        </button>
      </form>
    </section>
  );
}
