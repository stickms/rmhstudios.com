/**
 * RMexcHange's trading screen (`/rmexchange`; the shell and the store live in `RmExchangeLayout`). Desktop
 * (>= 1280px) is the spec's three columns: watchlist, chart over the account tabs, and book + tape over the
 * ticket. Below that it is the phone layout: symbol header, chart, then Book · Ticket · Positions · News, with
 * the ticket in a bottom sheet.
 *
 * Hotkeys on the trade view: B / S pick a side and focus the quantity, Enter submits the ticket, Esc
 * cancels every open order in the symbol (asking first unless that is switched off in Account).
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { Button } from '@/components/ui/button';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { Sheet, SheetContent, SheetTitle } from '@/components/ui/sheet';
import { Tabs } from '@/components/ui/tabs';
import { useMediaQuery } from '@/hooks/useMediaQuery';
import { Fills, News, OpenOrders, Positions } from './BottomPanel';
import { useExchange, useExchangeLive, useExchangeStore, useTicketActions } from './context';
import { Header } from './Header';
import { OrderBook, TradesTape } from './OrderBook';
import { OrderTicket } from './OrderTicket';
import { PriceChart } from './PriceChart';
import { Watchlist } from './Watchlist';
import { useEscConfirm } from './settings';

type BottomTab = 'positions' | 'orders' | 'fills' | 'news';
type PhoneTab = 'book' | 'ticket' | 'positions' | 'news';

function isTyping(el: EventTarget | null) {
  const node = el as HTMLElement | null;
  return Boolean(node && (node.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(node.tagName)));
}

function useHotkeys(enabled: boolean, openTicket: () => void) {
  const { t } = useTranslation('rmexchange');
  const ex = useExchangeStore();
  const { setSide, focusTicket } = useTicketActions();
  const confirm = useConfirm();
  const [escConfirm] = useEscConfirm();
  const symbol = useExchange((s) => s.symbol);
  const openCount = useExchange((s) => s.orders.filter((o) => o.symbol === s.symbol).length);
  const state = useRef({ symbol, openCount, escConfirm });
  state.current = { symbol, openCount, escConfirm };
  const live = useExchangeLive();

  useEffect(() => {
    if (!enabled || !live) return;
    const onKey = async (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey || e.defaultPrevented) return;
      if (document.querySelector('[role="dialog"]')) return;
      const k = e.key.toLowerCase();
      if ((k === 'b' || k === 's') && !isTyping(e.target)) {
        e.preventDefault();
        setSide(k === 'b' ? 'buy' : 'sell');
        openTicket();
        focusTicket();
        return;
      }
      if (k === 'enter' && !isTyping(e.target)) {
        const form = document.querySelector<HTMLFormElement>('form[data-rmx-ticket]');
        if (form) {
          e.preventDefault();
          form.requestSubmit();
        }
        return;
      }
      if (k === 'escape') {
        const { symbol: sym, openCount: n, escConfirm: ask } = state.current;
        if (!n) return;
        e.preventDefault();
        if (
          ask &&
          !(await confirm({
            title: t('hotkey.cancelAllTitle', {
              defaultValue: 'Cancel all {{n}} open {{symbol}} orders?',
              n,
              symbol: sym,
            }),
            confirmLabel: t('hotkey.cancelAllConfirm', { defaultValue: 'Cancel all' }),
            cancelLabel: t('hotkey.keep', { defaultValue: 'Keep them' }),
            danger: true,
          }))
        )
          return;
        const { cancelled } = await ex.source.cancelAll(sym);
        toast(t('hotkey.cancelled', { defaultValue: 'Cancelled {{n}} orders', n: cancelled }));
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [enabled, live, ex, confirm, focusTicket, openTicket, setSide, t]);
}

/** The hotkeys as a leaf: their store reads (symbol, open orders) re-render nothing else. */
function Hotkeys({ enabled, openTicket }: { enabled: boolean; openTicket: () => void }) {
  useHotkeys(enabled, openTicket);
  return null;
}
const noop = () => undefined;

function BottomTabs() {
  const { t } = useTranslation('rmexchange');
  const [tab, setTab] = useState<BottomTab>('positions');
  const openCount = useExchange((s) => s.orders.length);
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <Tabs
        size="sm"
        idBase="rmx-bottom"
        aria-label={t('bottom.label', { defaultValue: 'Account activity' })}
        value={tab}
        onChange={(v) => setTab(v as BottomTab)}
        tabs={[
          { id: 'positions', label: t('bottom.positions', { defaultValue: 'Positions' }) },
          { id: 'orders', label: t('bottom.orders', { defaultValue: 'Open orders' }), count: openCount || undefined },
          { id: 'fills', label: t('bottom.fills', { defaultValue: 'Fills' }) },
          { id: 'news', label: t('bottom.news', { defaultValue: 'News' }) },
        ]}
      />
      <div
        role="tabpanel"
        id={`rmx-bottom-panel-${tab}`}
        aria-labelledby={`rmx-bottom-tab-${tab}`}
        className="min-h-0 flex-1 overflow-y-auto"
      >
        {tab === 'positions' ? (
          <Positions />
        ) : tab === 'orders' ? (
          <OpenOrders />
        ) : tab === 'fills' ? (
          <Fills />
        ) : (
          <News />
        )}
      </div>
    </div>
  );
}

function DesktopTrade() {
  return (
    <div className="grid min-h-0 flex-1 grid-cols-[220px_minmax(0,1fr)_360px]">
      <Hotkeys enabled openTicket={noop} />
      <aside className="flex min-h-0 flex-col border-e border-site-border">
        <Watchlist />
      </aside>
      <div className="grid min-h-0 grid-rows-[minmax(0,1fr)_240px]">
        <PriceChart />
        <div className="flex min-h-0 flex-col overflow-hidden border-t border-site-border">
          <BottomTabs />
        </div>
      </div>
      <aside className="flex min-h-0 flex-col border-s border-site-border">
        <div className="grid min-h-0 flex-1 grid-cols-2 overflow-hidden">
          <div className="min-h-0 overflow-hidden border-e border-site-border">
            <OrderBook />
          </div>
          <div className="min-h-0 overflow-hidden">
            <TradesTape rows={17} />
          </div>
        </div>
        <div className="border-t border-site-border">
          <OrderTicket />
        </div>
      </aside>
    </div>
  );
}

function PhoneTrade() {
  const { t } = useTranslation('rmexchange');
  const [tab, setTab] = useState<Exclude<PhoneTab, 'ticket'>>('book');
  const [ticketOpen, setTicketOpen] = useState(false);
  const { setSide } = useTicketActions();
  const openSheet = useCallback(() => setTicketOpen(true), []);
  const open = (side: 'buy' | 'sell') => {
    setSide(side);
    setTicketOpen(true);
  };
  return (
    <div className="flex flex-col">
      <Hotkeys enabled={!ticketOpen} openTicket={openSheet} />
      {/* Grows past 320px when the touch toolbar wraps, so the chart never covers the Buy and Sell buttons. */}
      <div className="flex min-h-80 flex-col">
        <PriceChart />
      </div>
      <div className="grid grid-cols-2 gap-2 border-y border-site-border px-3 py-2">
        <Button onClick={() => open('buy')} className="border-site-success text-site-success">
          {t('ticket.buy', { defaultValue: 'Buy' })}
        </Button>
        <Button onClick={() => open('sell')} className="border-site-danger text-site-danger">
          {t('ticket.sell', { defaultValue: 'Sell' })}
        </Button>
      </div>
      <Tabs
        sheet={false}
        className="px-3"
        idBase="rmx-phone"
        aria-label={t('phone.tabs', { defaultValue: 'Trade panels' })}
        value={ticketOpen ? 'ticket' : tab}
        onChange={(v) => (v === 'ticket' ? setTicketOpen(true) : setTab(v as Exclude<PhoneTab, 'ticket'>))}
        tabs={[
          { id: 'book', label: t('phone.book', { defaultValue: 'Book' }) },
          { id: 'ticket', label: t('phone.ticket', { defaultValue: 'Ticket' }) },
          { id: 'positions', label: t('bottom.positions', { defaultValue: 'Positions' }) },
          { id: 'news', label: t('bottom.news', { defaultValue: 'News' }) },
        ]}
      />
      <div
        role="tabpanel"
        id={`rmx-phone-panel-${tab}`}
        aria-labelledby={`rmx-phone-tab-${tab}`}
        className="pb-[env(safe-area-inset-bottom)]"
      >
        {tab === 'book' ? (
          <div className="grid grid-cols-2">
            <div className="border-e border-site-border">
              <OrderBook />
            </div>
            <TradesTape rows={17} />
          </div>
        ) : tab === 'positions' ? (
          <div className="overflow-x-auto">
            <Positions />
            <h2 className="t-label px-3 pb-1 pt-4 text-site-text-muted">
              {t('bottom.orders', { defaultValue: 'Open orders' })}
            </h2>
            <OpenOrders />
          </div>
        ) : (
          <News />
        )}
      </div>
      <Sheet open={ticketOpen} onOpenChange={setTicketOpen}>
        <SheetContent>
          <SheetTitle className="t-heading px-3">{t('ticket.title', { defaultValue: 'Order ticket' })}</SheetTitle>
          <div className="min-h-0 flex-1 overflow-y-auto">
            <OrderTicket onSubmitted={() => setTicketOpen(false)} />
          </div>
        </SheetContent>
      </Sheet>
    </div>
  );
}

/**
 * `/rmexchange`: the symbol header over the desktop columns or the phone stack. In the server-drawn frame (the store is
 * not live) the width is unknown, so both layouts are emitted and CSS shows one at the same 1280px breakpoint
 * `useMediaQuery` uses once the app runs.
 */
export default function TradeScreen() {
  const desktop = useMediaQuery('(min-width: 1280px)');
  const frame = !useExchangeLive();
  return (
    <>
      <div className="border-b border-site-border px-3">
        <Header compact={frame ? 'responsive' : !desktop} />
      </div>
      {frame ? (
        <>
          <div className="hidden min-h-0 flex-1 flex-col xl:flex">
            <DesktopTrade />
          </div>
          <div className="xl:hidden">
            <PhoneTrade />
          </div>
        </>
      ) : desktop ? (
        <DesktopTrade />
      ) : (
        <PhoneTrade />
      )}
    </>
  );
}
