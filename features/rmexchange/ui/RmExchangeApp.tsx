/**
 * RMexcHange: the full-screen trading app. Desktop (>= 1280px) is the spec's three columns: watchlist,
 * chart over the account tabs, and book + tape over the ticket. Below that it is the phone layout: symbol
 * header, chart, then Book · Ticket · Positions · News, with the ticket in a bottom sheet.
 *
 * Hotkeys on the trade view: B / S pick a side and focus the quantity, Enter submits the ticket, Esc
 * cancels every open order in the symbol (asking first unless that is switched off in Account).
 */
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { Sheet, SheetContent, SheetTitle } from '@/components/ui/sheet';
import { Tabs } from '@/components/ui/tabs';
import { useMediaQuery } from '@/hooks/useMediaQuery';
import { Fills, News, OpenOrders, Positions } from './BottomPanel';
import { ExchangeProvider, useExchange, useExchangeStore, useTicket } from './context';
import { Header } from './Header';
import { OrderBook, TradesTape } from './OrderBook';
import { OrderTicket } from './OrderTicket';
import { PriceChart } from './PriceChart';
import { AccountView, ApiView, LeaderboardView, StreetView } from './Views';
import { Watchlist } from './Watchlist';
import { useEscConfirm } from './settings';

type View = 'trade' | 'leaderboard' | 'street' | 'account' | 'api';
type BottomTab = 'positions' | 'orders' | 'fills' | 'news';
type PhoneTab = 'book' | 'ticket' | 'positions' | 'news';

function isTyping(el: EventTarget | null) {
  const node = el as HTMLElement | null;
  return Boolean(node && (node.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(node.tagName)));
}

function useHotkeys(enabled: boolean, openTicket: () => void) {
  const { t } = useTranslation('rmexchange');
  const ex = useExchangeStore();
  const { setSide, focusTicket } = useTicket();
  const confirm = useConfirm();
  const [escConfirm] = useEscConfirm();
  const symbol = useExchange((s) => s.symbol);
  const openCount = useExchange((s) => s.orders.filter((o) => o.symbol === s.symbol).length);
  const state = useRef({ symbol, openCount, escConfirm });
  state.current = { symbol, openCount, escConfirm };

  useEffect(() => {
    if (!enabled) return;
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
            title: t('hotkey.cancelAllTitle', { defaultValue: 'Cancel all {{n}} open {{symbol}} orders?', n, symbol: sym }),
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
  }, [enabled, ex, confirm, focusTicket, openTicket, setSide, t]);
}

function BottomTabs() {
  const { t } = useTranslation('rmexchange');
  const [tab, setTab] = useState<BottomTab>('positions');
  const openCount = useExchange((s) => s.orders.length);
  return (
    <div className="flex min-h-0 flex-col">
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
      <div role="tabpanel" id={`rmx-bottom-panel-${tab}`} aria-labelledby={`rmx-bottom-tab-${tab}`} className="min-h-0 flex-1 overflow-y-auto">
        {tab === 'positions' ? <Positions /> : tab === 'orders' ? <OpenOrders /> : tab === 'fills' ? <Fills /> : <News />}
      </div>
    </div>
  );
}

function DesktopTrade() {
  useHotkeys(true, () => undefined);
  return (
    <div className="grid min-h-0 flex-1 grid-cols-[220px_minmax(0,1fr)_360px]">
      <aside className="flex min-h-0 flex-col border-e border-site-border">
        <Watchlist />
      </aside>
      <div className="grid min-h-0 grid-rows-[minmax(0,1fr)_240px]">
        <PriceChart />
        <div className="min-h-0 border-t border-site-border">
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
  const { setSide } = useTicket();
  useHotkeys(!ticketOpen, () => setTicketOpen(true));
  const open = (side: 'buy' | 'sell') => {
    setSide(side);
    setTicketOpen(true);
  };
  return (
    <div className="flex flex-col">
      <div className="h-80">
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
      <div role="tabpanel" id={`rmx-phone-panel-${tab}`} aria-labelledby={`rmx-phone-tab-${tab}`} className="pb-[env(safe-area-inset-bottom)]">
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
            <h2 className="t-label px-3 pb-1 pt-4 text-site-text-muted">{t('bottom.orders', { defaultValue: 'Open orders' })}</h2>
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

/** The page ships before the engine runs: a 503 or a dead stream shows this instead of empty panels. */
export function ExchangeOffline() {
  const { t } = useTranslation('rmexchange');
  return (
    <div role="status" className="flex flex-1 items-center justify-center px-3 py-16">
      <EmptyState
        title={t('offline.title', { defaultValue: 'Exchange offline — opening soon' })}
        description={t('offline.body', {
          defaultValue: 'The markets are not trading yet. This page reconnects by itself when the exchange opens.',
        })}
      />
    </div>
  );
}

function Shell() {
  const { t } = useTranslation('rmexchange');
  const [view, setView] = useState<View>('trade');
  const desktop = useMediaQuery('(min-width: 1280px)');
  // The API view is documentation and stays readable while the exchange is down.
  const offline = useExchange((s) => s.status === 'offline') && view !== 'api';
  return (
    <div className={`flex flex-col overflow-x-clip bg-site-bg text-site-text ${desktop && view === 'trade' && !offline ? 'h-dvh' : 'min-h-dvh'}`}>
      <div className="surface-chrome flex flex-wrap items-center gap-x-6 gap-y-1 border-b border-site-border px-3 pt-[env(safe-area-inset-top)]">
        <span className="t-heading py-2">RMexcHange</span>
        <Tabs
          sheet={false}
          size="sm"
          idBase="rmx-view"
          aria-label={t('nav.label', { defaultValue: 'RMexcHange views' })}
          value={view}
          onChange={(v) => setView(v as View)}
          tabs={[
            { id: 'trade', label: t('nav.trade', { defaultValue: 'Trade' }) },
            { id: 'leaderboard', label: t('nav.leaderboard', { defaultValue: 'Leaderboard' }) },
            { id: 'street', label: t('nav.street', { defaultValue: 'Street' }) },
            { id: 'account', label: t('nav.account', { defaultValue: 'Account' }) },
            { id: 'api', label: t('nav.api', { defaultValue: 'API' }) },
          ]}
        />
      </div>
      <main id="main" role="tabpanel" aria-labelledby={`rmx-view-tab-${view}`} className="flex min-h-0 flex-1 flex-col">
        {offline ? (
          <ExchangeOffline />
        ) : view === 'trade' ? (
          <>
            <div className="border-b border-site-border px-3">
              <Header compact={!desktop} />
            </div>
            {desktop ? <DesktopTrade /> : <PhoneTrade />}
          </>
        ) : view === 'leaderboard' ? (
          <LeaderboardView />
        ) : view === 'street' ? (
          <StreetView />
        ) : view === 'account' ? (
          <AccountView />
        ) : (
          <ApiView />
        )}
      </main>
    </div>
  );
}

export default function RmExchangeApp() {
  return (
    <ExchangeProvider>
      <Shell />
    </ExchangeProvider>
  );
}
