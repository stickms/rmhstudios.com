/**
 * React glue for the exchange store, plus the ticket state the book and the hotkeys write into.
 */
import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from 'react';
import { useStore } from 'zustand';
import { createExchangeSource } from '@features/rmexchange/engine/source';
import { createExchangeStore, type ExchangeState, type ExchangeStore } from '@features/rmexchange/engine/store';
import type { Market, Side } from '@features/rmexchange/engine/types';
import { INSTRUMENTS } from '@features/rmexchange/engine/instruments';

interface TicketState {
  side: Side;
  setSide: (s: Side) => void;
  price: string;
  setPrice: (p: string) => void;
  qty: string;
  setQty: (q: string) => void;
  /** Bumped by the B / S hotkeys so the ticket can focus its quantity. */
  focusRev: number;
  focusTicket: () => void;
}

type TicketActions = Pick<TicketState, 'setSide' | 'setPrice' | 'setQty' | 'focusTicket'>;

const ExchangeCtx = createContext<ExchangeStore | null>(null);
const TicketCtx = createContext<TicketState | null>(null);
/** The setters alone, which never change: a book row or a hotkey reads these and skips the ticket's re-renders. */
const TicketActionsCtx = createContext<TicketActions | null>(null);
const LiveCtx = createContext(true);

/** `/rmexchange?symbol=PEAR` opens on that symbol (a shared trade card links here). */
function symbolFromUrl(): string | undefined {
  // The server-drawn frame has no URL to read; its store never starts, so the default symbol is only its label.
  if (typeof window === 'undefined') return undefined;
  const s = new URLSearchParams(window.location.search).get('symbol');
  return s && INSTRUMENTS.some((i) => i.symbol === s) ? s : undefined;
}

/**
 * `live={false}` is the server-drawn frame (`RmExchangeFrame`): the same screen over a store that never starts, so it
 * renders the chrome with every list still loading, opens no connection and draws no chart.
 */
export function ExchangeProvider({ children, live = true }: { children: ReactNode; live?: boolean }) {
  const [ex] = useState(() => createExchangeStore(createExchangeSource(), symbolFromUrl()));
  const [side, setSide] = useState<Side>('buy');
  const [price, setPrice] = useState('');
  const [qty, setQty] = useState('');
  const [focusRev, setFocusRev] = useState(0);
  useEffect(() => {
    if (!live) return;
    void ex.start();
    return () => ex.stop();
  }, [ex, live]);
  const actions = useMemo<TicketActions>(
    () => ({ setSide, setPrice, setQty, focusTicket: () => setFocusRev((n) => n + 1) }),
    [],
  );
  const ticket = useMemo<TicketState>(
    () => ({ side, price, qty, focusRev, ...actions }),
    [side, price, qty, focusRev, actions],
  );
  return (
    <LiveCtx value={live}>
      <ExchangeCtx value={ex}>
        <TicketActionsCtx value={actions}>
          <TicketCtx value={ticket}>{children}</TicketCtx>
        </TicketActionsCtx>
      </ExchangeCtx>
    </LiveCtx>
  );
}

/** False inside the static frame: no chart, no hotkeys, no stream. */
export function useExchangeLive(): boolean {
  return useContext(LiveCtx);
}

export function useExchangeStore(): ExchangeStore {
  const ex = useContext(ExchangeCtx);
  if (!ex) throw new Error('useExchangeStore needs <ExchangeProvider>');
  return ex;
}

export function useExchange<T>(selector: (s: ExchangeState) => T): T {
  return useStore(useExchangeStore().store, selector);
}

export function useTicket(): TicketState {
  const t = useContext(TicketCtx);
  if (!t) throw new Error('useTicket needs <ExchangeProvider>');
  return t;
}

export function useTicketActions(): TicketActions {
  const t = useContext(TicketActionsCtx);
  if (!t) throw new Error('useTicketActions needs <ExchangeProvider>');
  return t;
}

export function useMarket(symbol: string): Market | undefined {
  return useExchange((s) => s.markets.find((m) => m.symbol === symbol));
}

/** Tone class for a signed decimal: success up, danger down. Always paired with a sign glyph (A2). */
export function toneOf(s: string | null | undefined): string {
  if (!s) return 'text-site-text-muted';
  const n = Number(s);
  return n > 0 ? 'text-site-success' : n < 0 ? 'text-site-danger' : 'text-site-text-muted';
}

/** A number or signed figure, isolated left-to-right so "+1.27%" keeps its sign in Arabic. */
export function Num({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <bdi dir="ltr" className={className}>
      {children}
    </bdi>
  );
}
