/**
 * The client's copy of one order book, kept from a `book:<SYM>` snapshot and its deltas. Each message
 * carries a `seq`; a delta must be exactly the next one. An older one is ignored, a jump means messages
 * were lost, so the copy is dropped and the channel resubscribed for a fresh snapshot (spec "WebSocket").
 */
import { PRICE_DECIMALS, toUnits } from './decimal';
import type { BookDelta, BookSnapshot, Level, StreamMessage } from './types';

export type ApplyResult = 'applied' | 'stale' | 'gap';

export class BookState {
  seq: number;
  ts: number;
  private bids = new Map<string, string>();
  private asks = new Map<string, string>();

  constructor(snap: BookSnapshot) {
    this.seq = snap.seq;
    this.ts = snap.ts;
    for (const [px, q] of snap.bids) this.bids.set(px, q);
    for (const [px, q] of snap.asks) this.asks.set(px, q);
  }

  apply(seq: number, delta: BookDelta, ts = this.ts): ApplyResult {
    if (seq <= this.seq) return 'stale';
    if (seq !== this.seq + 1) return 'gap';
    for (const [px, q] of delta.bids) setLevel(this.bids, px, q);
    for (const [px, q] of delta.asks) setLevel(this.asks, px, q);
    this.seq = seq;
    this.ts = ts;
    return 'applied';
  }

  /** Best first: bids high to low, asks low to high. */
  levels(side: 'bids' | 'asks', depth = Infinity): Level[] {
    const map = side === 'bids' ? this.bids : this.asks;
    const rows = [...map].map(([px, q]) => [px, q, toUnits(px, PRICE_DECIMALS) ?? 0] as const);
    rows.sort((a, b) => (side === 'bids' ? b[2] - a[2] : a[2] - b[2]));
    return rows.slice(0, depth).map(([px, q]) => [px, q]);
  }
}

function setLevel(map: Map<string, string>, px: string, q: string) {
  if (Number(q) === 0) map.delete(px);
  else map.set(px, q);
}

/**
 * Feeds stream messages for one book channel into a BookState. On a gap it drops the copy and calls
 * `resubscribe`; the next snapshot starts it again.
 */
export class BookFeed {
  book: BookState | null = null;

  constructor(private readonly resubscribe: () => void) {}

  onMessage(msg: StreamMessage): ApplyResult | 'snapshot' | 'waiting' {
    if (msg.type === 'snapshot') {
      const snap = msg.data as BookSnapshot;
      this.book = new BookState({ ...snap, seq: msg.seq });
      return 'snapshot';
    }
    if (!this.book) return 'waiting';
    const result = this.book.apply(msg.seq, msg.data as BookDelta);
    if (result === 'gap') {
      this.book = null;
      this.resubscribe();
    }
    return result;
  }
}
