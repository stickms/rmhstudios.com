/**
 * The real data source: REST over `/api/v1/exchange/*` (the member's site session) and the rmx-server stream at
 * `/exchange-ws/v1/stream` (Apache routes it to rmx-server; `VITE_RMX_WS_URL` overrides it in dev).
 *
 * The store (`store.ts`) was written against the mock's stream contract: list channels (`trades`, `news`,
 * `orders`, `fills`, `candles`) open with a snapshot of the recent list and then deliver arrays, and `account`
 * always carries the whole account. rmx-server's stream is leaner (single-item updates, no list snapshots,
 * partial `account` updates), so this source adapts it: a list channel's snapshot comes from the matching REST
 * call, updates that arrive while it loads are merged in, and any `account` message triggers one debounced
 * `GET /account`. `book` and `ticker` pass through unchanged.
 */
import type { ExchangeSource, StreamHandler } from './source';
import { INDEX_SYMBOL } from './instruments';
import {
  ExchangeError,
  type Account,
  type BookSnapshot,
  type Candle,
  type CandleInterval,
  type ExchangeErrorCode,
  type Fill,
  type Firm,
  type LeaderboardRow,
  type Market,
  type NewOrderRequest,
  type NewsItem,
  type Order,
  type Season,
  type StreamMessage,
  type Ticker,
  type Trade,
} from './types';

const API = '/api/v1/exchange';
const PRIVATE = new Set(['orders', 'fills', 'account']);
const ACCOUNT_DEBOUNCE_MS = 400;
const MAX_BACKOFF_MS = 15_000;
/** A dropped stream that is back within this long never shows as offline. */
const OFFLINE_GRACE_MS = 3_000;

type Query = Record<string, string | number | undefined>;

function qs(q: Query = {}): string {
  const p = new URLSearchParams();
  for (const [k, v] of Object.entries(q)) if (v !== undefined) p.set(k, String(v));
  const s = p.toString();
  return s ? `?${s}` : '';
}

async function call<T>(method: string, path: string, body?: unknown): Promise<T> {
  let res: Response;
  try {
    res = await fetch(`${API}${path}`, {
      method,
      credentials: 'same-origin',
      headers: body === undefined ? undefined : { 'Content-Type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    throw new ExchangeError('exchange_unavailable');
  }
  if (res.status === 204) return undefined as T;
  const data = (await res.json().catch(() => null)) as { error?: { code?: string; message?: string } } | null;
  if (!res.ok) {
    const code = (data?.error?.code ?? (res.status >= 500 ? 'exchange_unavailable' : 'not_found')) as ExchangeErrorCode;
    throw new ExchangeError(code, data?.error?.message);
  }
  return data as T;
}

function defaultWsUrl(): string {
  const configured = import.meta.env.VITE_RMX_WS_URL as string | undefined;
  if (configured) return configured;
  const { protocol, host } = window.location;
  return `${protocol === 'https:' ? 'wss' : 'ws'}://${host}/exchange-ws/v1/stream`;
}

/** One channel's listeners and, for list channels, the snapshot being loaded. */
interface Channel {
  handlers: Set<StreamHandler>;
  /** Updates that arrived before the REST snapshot did. */
  pending: unknown[] | null;
}

export class HttpExchangeSource implements ExchangeSource {
  private ws: WebSocket | null = null;
  private channels = new Map<string, Channel>();
  private authed = false;
  private signedOut = false;
  private backoff = 500;
  private reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  private accountTimer: ReturnType<typeof setTimeout> | null = null;
  private downTimer: ReturnType<typeof setTimeout> | null = null;
  private statusListeners = new Set<(up: boolean) => void>();

  constructor(private readonly wsUrl: () => string = defaultWsUrl) {}

  // ─── REST ──────────────────────────────────────────────────────────────

  markets() {
    return call<Market[]>('GET', '/markets');
  }
  ticker(symbol: string) {
    return call<Ticker>('GET', `/markets/${symbol}/ticker`);
  }
  book(symbol: string, depth?: number) {
    return call<BookSnapshot>('GET', `/markets/${symbol}/book${qs({ depth })}`);
  }
  trades(symbol: string, limit?: number, before?: string) {
    return call<Trade[]>('GET', `/markets/${symbol}/trades${qs({ limit, before })}`);
  }
  candles(symbol: string, interval: CandleInterval, limit?: number) {
    const base = symbol === INDEX_SYMBOL ? `/index/${symbol}` : `/markets/${symbol}`;
    return call<Candle[]>('GET', `${base}/candles${qs({ interval, limit })}`);
  }
  news(opts: { symbol?: string; limit?: number } = {}) {
    return call<NewsItem[]>('GET', `/news${qs(opts)}`);
  }
  account() {
    return call<Account>('GET', '/account');
  }
  orders(opts: { status?: 'open' | 'all'; symbol?: string } = {}) {
    return call<Order[]>('GET', `/orders${qs(opts)}`);
  }
  placeOrder(order: NewOrderRequest) {
    return call<Order>('POST', '/orders', order);
  }
  async cancelOrder(id: string) {
    await call<void>('DELETE', `/orders/${id}`);
  }
  cancelAll(symbol?: string) {
    return call<{ cancelled: number }>('DELETE', `/orders${qs({ symbol })}`);
  }
  fills(opts: { symbol?: string; limit?: number } = {}) {
    return call<Fill[]>('GET', `/fills${qs(opts)}`);
  }
  async leaderboard() {
    const rows = await call<LeaderboardRow[]>('GET', '/leaderboard');
    return rows.map((r) => ({ ...r, returnPct: String(r.returnPct) }));
  }
  season() {
    return call<Season>('GET', '/seasons/current');
  }
  firms() {
    return call<Firm[]>('GET', '/firms');
  }

  // ─── Stream ────────────────────────────────────────────────────────────

  onConnection(cb: (up: boolean) => void): () => void {
    this.statusListeners.add(cb);
    return () => this.statusListeners.delete(cb);
  }

  private setUp(up: boolean) {
    for (const cb of this.statusListeners) cb(up);
  }

  subscribe(channels: string[], onMessage: StreamHandler): () => void {
    const fresh: string[] = [];
    for (const ch of channels) {
      let c = this.channels.get(ch);
      if (!c) {
        c = { handlers: new Set(), pending: null };
        this.channels.set(ch, c);
        fresh.push(ch);
      }
      c.handlers.add(onMessage);
      // A late joiner of an existing list channel still needs its own snapshot.
      if (!fresh.includes(ch)) void this.snapshot(ch, onMessage);
    }
    for (const ch of fresh) void this.snapshot(ch);
    this.connect();
    if (this.ws?.readyState === WebSocket.OPEN) this.send(fresh);

    return () => {
      const gone: string[] = [];
      for (const ch of channels) {
        const c = this.channels.get(ch);
        if (!c) continue;
        c.handlers.delete(onMessage);
        if (c.handlers.size === 0) {
          this.channels.delete(ch);
          gone.push(ch);
        }
      }
      if (gone.length && this.ws?.readyState === WebSocket.OPEN) {
        this.ws.send(JSON.stringify({ op: 'unsubscribe', channels: gone }));
      }
      if (this.channels.size === 0) this.close();
    };
  }

  /** Loads a list channel's snapshot over REST and delivers it (to one handler, or to all). */
  private async snapshot(ch: string, only?: StreamHandler) {
    const load = this.loader(ch);
    if (!load) return;
    const c = this.channels.get(ch);
    if (!c) return;
    if (!only) c.pending = [];
    let data: unknown[];
    try {
      data = await load();
    } catch (e) {
      // Signed out: the private channels stay empty, the public screen still works.
      if (!(e instanceof ExchangeError)) throw e;
      data = [];
    }
    const live = this.channels.get(ch);
    if (!live) return;
    const queued = only ? [] : (live.pending ?? []);
    if (!only) live.pending = null;
    const msg = this.listSnapshot(ch, data, queued);
    if (!msg) return;
    for (const h of only ? [only] : live.handlers) h(msg);
  }

  private loader(ch: string): (() => Promise<unknown[]>) | null {
    const [kind, sym, iv] = ch.split(':');
    switch (kind) {
      case 'trades':
        // Enough for the tick chart to open with a line, not just the trade list's 80.
        return () => this.trades(sym, 500);
      case 'candles':
        return () => this.candles(sym, iv as CandleInterval, 500);
      case 'news':
        return () => this.news({ limit: 50 });
      case 'orders':
        return () => this.orders({ status: 'open' });
      case 'fills':
        return () => this.fills({ limit: 100 });
      case 'account':
        return () => this.account().then((a) => [a]);
      default:
        return null;
    }
  }

  /** Builds the snapshot message the store expects, folding in updates that arrived during the load. */
  private listSnapshot(ch: string, rest: unknown[], queued: unknown[]): StreamMessage | null {
    const kind = ch.split(':')[0];
    // No account (signed out, or the call failed): `data: null` tells the store the account answered with nothing, so
    // the positions panel can stop loading; the store keeps any account it already had.
    if (kind === 'account') return { ch, type: 'update', seq: 0, data: rest[0] ?? null };
    if (kind === 'candles') {
      const bars = [...(rest as Candle[])].sort((a, b) => a.t - b.t);
      for (const bar of queued as Candle[]) {
        const last = bars[bars.length - 1];
        if (last && last.t === bar.t) bars[bars.length - 1] = bar;
        else if (!last || bar.t > last.t) bars.push(bar);
      }
      return { ch, type: 'snapshot', seq: 0, data: bars };
    }
    // Newest first, as REST returns them; drop queued items REST already had.
    const byId = new Map<string, unknown>();
    for (const item of [...[...queued].reverse(), ...rest]) {
      const id = (item as { id: string }).id;
      if (!byId.has(id)) byId.set(id, item);
    }
    let items = [...byId.values()];
    if (kind === 'orders') items = items.filter((o) => (o as Order).status === 'open');
    return { ch, type: 'snapshot', seq: 0, data: items };
  }

  private connect() {
    if (this.ws || this.reconnectTimer || typeof WebSocket === 'undefined') return;
    const ws = new WebSocket(this.wsUrl());
    this.ws = ws;
    this.authed = false;
    let opened = false;
    ws.onopen = () => {
      opened = true;
      this.backoff = 500;
      if (this.downTimer) clearTimeout(this.downTimer);
      this.downTimer = null;
      this.setUp(true);
      this.send([...this.channels.keys()]);
    };
    ws.onmessage = (ev) => this.onMessage(String(ev.data));
    ws.onclose = () => {
      if (this.ws !== ws) return;
      this.ws = null;
      if (this.channels.size === 0) return;
      // Never connected: the engine is down now. A drop gets a grace period to reconnect first.
      if (!opened) this.setUp(false);
      else if (!this.downTimer) {
        this.downTimer = setTimeout(() => {
          this.downTimer = null;
          if (this.ws?.readyState !== WebSocket.OPEN) this.setUp(false);
        }, OFFLINE_GRACE_MS);
      }
      this.reconnectTimer = setTimeout(() => {
        this.reconnectTimer = null;
        this.connect();
        // A reconnect missed updates: reload every list snapshot.
        for (const ch of this.channels.keys()) void this.snapshot(ch);
      }, this.backoff);
      this.backoff = Math.min(this.backoff * 2, MAX_BACKOFF_MS);
    };
  }

  private close() {
    if (this.reconnectTimer) clearTimeout(this.reconnectTimer);
    if (this.accountTimer) clearTimeout(this.accountTimer);
    if (this.downTimer) clearTimeout(this.downTimer);
    this.reconnectTimer = this.accountTimer = this.downTimer = null;
    const ws = this.ws;
    this.ws = null;
    ws?.close();
  }

  /** Subscribes public channels now and private ones once the stream token is accepted. */
  private send(channels: string[]) {
    const ws = this.ws;
    if (!ws || ws.readyState !== WebSocket.OPEN || channels.length === 0) return;
    const pub = channels.filter((c) => !PRIVATE.has(c));
    const priv = channels.filter((c) => PRIVATE.has(c));
    if (pub.length) ws.send(JSON.stringify({ op: 'subscribe', channels: pub }));
    if (!priv.length || this.signedOut) return;
    if (this.authed) {
      ws.send(JSON.stringify({ op: 'subscribe', channels: priv }));
      return;
    }
    call<{ token: string }>('POST', '/stream-token')
      .then(({ token }) => {
        if (this.ws === ws && ws.readyState === WebSocket.OPEN) ws.send(JSON.stringify({ op: 'auth', token }));
      })
      .catch(() => {
        this.signedOut = true;
      });
  }

  private onMessage(text: string) {
    let msg: Record<string, unknown>;
    try {
      msg = JSON.parse(text) as Record<string, unknown>;
    } catch {
      return;
    }
    if (msg.type === 'auth' && msg.ok) {
      this.authed = true;
      const priv = [...this.channels.keys()].filter((c) => PRIVATE.has(c));
      if (priv.length) this.ws?.send(JSON.stringify({ op: 'subscribe', channels: priv }));
      return;
    }
    if (typeof msg.ch !== 'string') return;
    const m = msg as unknown as StreamMessage;
    const c = this.channels.get(m.ch);
    if (!c) return;
    const kind = m.ch.split(':')[0];
    if (kind === 'account') {
      this.refreshAccount();
      return;
    }
    if (kind === 'book' || kind === 'ticker') {
      for (const h of c.handlers) h(m);
      return;
    }
    // List channels: rmx-server sends one item per message (a candle snapshot is just the live bar).
    if (c.pending) {
      c.pending.push(m.data);
      return;
    }
    const data = kind === 'candles' ? m.data : [m.data];
    for (const h of c.handlers) h({ ch: m.ch, type: 'update', seq: m.seq, data });
  }

  private refreshAccount() {
    if (this.accountTimer) return;
    this.accountTimer = setTimeout(() => {
      this.accountTimer = null;
      void this.snapshot('account');
    }, ACCOUNT_DEBOUNCE_MS);
  }
}
