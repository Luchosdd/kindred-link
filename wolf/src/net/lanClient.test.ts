import { describe, expect, it, vi } from 'vitest';
import { LanTransportClient, type WebSocketLike } from './lanClient';
import type { KindredState } from './types';

function makeState(seq: number, serverTimeMs = 1_000_000): KindredState {
  return {
    seq,
    serverTimeMs,
    lcuConnected: true,
    clientVersion: '16.24.848.5056',
    ddragonVersion: '16.24.1',
    locale: 'es_MX',
    phase: 'Lobby',
    availableQueues: [],
    receivedInvitations: [],
    lobby: null,
    readyCheck: null,
    champSelect: null,
    runes: { currentPageId: null, pages: [] },
  };
}

class FakeWebSocket implements WebSocketLike {
  readyState = 1; // OPEN
  onopen: ((ev: unknown) => void) | null = null;
  onmessage: ((ev: { data: string }) => void) | null = null;
  onclose: ((ev: unknown) => void) | null = null;
  onerror: ((ev: unknown) => void) | null = null;
  sent: string[] = [];
  closed = false;

  constructor(public readonly url: string) {}

  send(data: string): void {
    this.sent.push(data);
  }

  close(): void {
    this.closed = true;
    this.readyState = 3;
  }

  emitMessage(payload: unknown): void {
    this.onmessage?.({ data: JSON.stringify(payload) });
  }
}

describe('LanTransportClient background resilience', () => {
  it('fetches HTTP snapshot immediately and replaces zombie WS after 250ms ping timeout', async () => {
    vi.useFakeTimers();
    const sockets: FakeWebSocket[] = [];
    const states: KindredState[] = [];
    const statuses: string[] = [];

    const fetchMock = vi.fn(async () => ({
      ok: true,
      status: 200,
      json: async () => makeState(42, 2_000_000),
    })) as unknown as typeof fetch;

    const client = new LanTransportClient({
      baseUrl: 'http://192.168.1.15:35190',
      fetchImpl: fetchMock,
      webSocketFactory: (url) => {
        const ws = new FakeWebSocket(url);
        sockets.push(ws);
        return ws;
      },
      callbacks: {
        onState: (s) => states.push(s),
        onStatus: (st) => statuses.push(st),
        onPong: () => {},
        onUnauthorized: () => {},
      },
      pingTimeoutMs: 250,
    });

    client.connect('tok-123');
    expect(sockets.length).toBe(1);
    await Promise.resolve();

    // Simular retorno de WhatsApp con socket zombie (readyState OPEN pero no responde pong)
    const resyncPromise = client.resyncNow('visibilitychange');
    expect(sockets[0].sent).toContain(JSON.stringify({ type: 'ping' }));
    await resyncPromise;

    // Estado actualizado de inmediato vía HTTP antes de esperar al reemplazo del WS
    expect(states[states.length - 1]?.seq).toBe(42);
    expect(sockets.length).toBe(1);

    // Al vencer 250ms sin pong, se reemplaza el socket zombie silenciosamente
    vi.advanceTimersByTime(250);
    expect(sockets[0].closed).toBe(true);
    expect(sockets.length).toBe(2);
    expect(statuses).not.toContain('unpaired');

    vi.useRealTimers();
  });

  it('keeps healthy WS open when pong arrives within 250ms and updates server clock', async () => {
    vi.useFakeTimers();
    const sockets: FakeWebSocket[] = [];
    const pongs: number[] = [];

    const fetchMock = vi.fn(async () => ({
      ok: true,
      status: 200,
      json: async () => makeState(10, 5_000_000),
    })) as unknown as typeof fetch;

    const client = new LanTransportClient({
      baseUrl: 'http://192.168.1.15:35190',
      fetchImpl: fetchMock,
      webSocketFactory: (url) => {
        const ws = new FakeWebSocket(url);
        sockets.push(ws);
        return ws;
      },
      callbacks: {
        onState: () => {},
        onStatus: () => {},
        onPong: (t) => pongs.push(t),
        onUnauthorized: () => {},
      },
      pingTimeoutMs: 250,
    });

    client.connect('tok-abc');
    await Promise.resolve();

    const p = client.resyncNow('pageshow');
    vi.advanceTimersByTime(50);
    sockets[0].emitMessage({ type: 'pong', serverTimeMs: 5_000_050 });
    await p;

    vi.advanceTimersByTime(500);
    expect(sockets.length).toBe(1);
    expect(sockets[0].closed).toBe(false);
    expect(pongs).toContain(5_000_050);

    vi.useRealTimers();
  });

  it('triggers onUnauthorized on HTTP 401', async () => {
    const onUnauthorized = vi.fn();
    const fetchMock = vi.fn(async () => ({
      ok: false,
      status: 401,
      json: async () => ({ error: 'no autorizado' }),
    })) as unknown as typeof fetch;

    const client = new LanTransportClient({
      baseUrl: 'http://192.168.1.15:35190',
      fetchImpl: fetchMock,
      webSocketFactory: (url) => new FakeWebSocket(url),
      callbacks: {
        onState: () => {},
        onStatus: () => {},
        onPong: () => {},
        onUnauthorized,
      },
    });

    client.connect('revoked-token');
    await client.resyncNow('manual', { force: true });
    expect(onUnauthorized).toHaveBeenCalledTimes(1);
  });

  it('checks HTTP auth after 2 consecutive WS failures and stops reconnecting on 401', async () => {
    vi.useFakeTimers();
    const sockets: FakeWebSocket[] = [];
    let callCount = 0;

    const fetchMock = vi.fn(async () => {
      callCount += 1;
      if (callCount === 1) {
        return {
          ok: true,
          status: 200,
          json: async () => makeState(1, 1_000_000),
        };
      }
      return {
        ok: false,
        status: 401,
        json: async () => ({ error: 'no autorizado' }),
      };
    }) as unknown as typeof fetch;

    const client = new LanTransportClient({
      baseUrl: 'http://192.168.1.15:35190',
      fetchImpl: fetchMock,
      webSocketFactory: (url) => {
        const ws = new FakeWebSocket(url);
        sockets.push(ws);
        return ws;
      },
      callbacks: {
        onState: () => {},
        onStatus: () => {},
        onPong: () => {},
        onUnauthorized: () => {
          onUnauthorized();
          client.disconnect();
        },
      },
    });
    const onUnauthorized = vi.fn();

    client.connect('revoked-after-connect');
    await Promise.resolve();
    await Promise.resolve();

    // Primer fallo WS sin onopen
    sockets[0].onclose?.({});
    vi.advanceTimersByTime(1000);
    expect(sockets.length).toBe(2);

    // Segundo fallo WS consecutivo: debe disparar GET /api/v1/state y detectar 401
    sockets[1].onclose?.({});
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();

    expect(onUnauthorized).toHaveBeenCalledTimes(1);

    // No debe seguir creando nuevos WebSockets tras desconectar por 401
    vi.advanceTimersByTime(10_000);
    expect(sockets.length).toBe(2);

    vi.useRealTimers();
  });
});
