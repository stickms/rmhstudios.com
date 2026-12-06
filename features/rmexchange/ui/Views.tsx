/** The non-trading views: Leaderboard, Street (firms), Account, API. Each is a titled page of rows on rules. */
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { useWindowVirtualizer } from '@tanstack/react-virtual';
import { useTranslation } from 'react-i18next';
import { useArrival } from '@/components/ui/arrive';
import { Handle } from '@/components/ui/handle';
import { SkeletonText } from '@/components/ui/skeleton';
import { Definition, Definitions, Section } from '@/components/ui/rules';
import { Switch } from '@/components/ui/switch';
import { formatCompact, formatDec } from '@features/rmexchange/engine/decimal';
import { FEE_TIERS, formatRate } from '@features/rmexchange/engine/fees';
import type { Firm, LeaderboardRow, Season } from '@features/rmexchange/engine/types';
import { selectEquity } from '@features/rmexchange/engine/live-account';
import { toneOf, useExchange, useExchangeLive, useExchangeStore, Num } from './context';
import { MarginBanner, MarginSection } from './Margin';
import { useEscConfirm } from './settings';
import { TableRowsSkeleton } from './skeletons';

const TH = 't-meta px-3 py-1 text-start font-normal text-site-text-muted';
const TD = 't-body px-3 py-2 tabular-nums';
/** A leaderboard row's height before it is measured (one line of body text, its padding and its rule). */
const LEADER_ROW_PX = 41;

function Page({
  title,
  lede,
  ledePending = false,
  children,
}: {
  title: string;
  lede?: string;
  /** The lede is data that has not loaded yet: hold its line. */
  ledePending?: boolean;
  children: ReactNode;
}) {
  return (
    <div className="mx-auto flex w-full max-w-4xl flex-col gap-4 px-4 py-6">
      <header className="flex flex-col gap-1">
        <h1 className="t-title">{title}</h1>
        {lede ? (
          <p className="t-body text-site-text-muted">{lede}</p>
        ) : ledePending ? (
          <SkeletonText variant="t-body" widths={['72%']} />
        ) : null}
      </header>
      {children}
    </div>
  );
}

/**
 * Load once from the source (these views have no stream channel). Not in the server-drawn frame, whose store never
 * starts: the live layout that replaces it loads.
 */
function useLoad<T>(load: () => Promise<T>): T | null {
  const [v, setV] = useState<T | null>(null);
  const on = useExchangeLive();
  useEffect(() => {
    if (!on) return;
    let live = true;
    void load().then((x) => live && setV(x));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [on]);
  return v;
}

const date = (ms: number) => new Date(ms).toLocaleDateString([], { year: 'numeric', month: 'short', day: 'numeric' });

export function LeaderboardView() {
  const { t } = useTranslation('rmexchange');
  const ex = useExchangeStore();
  const rows = useLoad<LeaderboardRow[]>(() => ex.source.leaderboard());
  const season = useLoad<Season>(() => ex.source.season());
  // Every member with a trade this season, unbounded: only the rows near the viewport are mounted (the page scrolls
  // with the window), with a spacer row above and below for the rest.
  const list = rows ?? [];
  const body = useRef<HTMLTableSectionElement>(null);
  // Where the rows start on the page, which the window virtualizer counts from.
  const [margin, setMargin] = useState(0);
  useLayoutEffect(() => {
    const el = body.current;
    if (el) setMargin(el.getBoundingClientRect().top + window.scrollY);
  }, [list.length]);
  const virtualizer = useWindowVirtualizer({ count: list.length, estimateSize: () => LEADER_ROW_PX, overscan: 10, scrollMargin: margin });
  const items = virtualizer.getVirtualItems();
  const padTop = items.length ? items[0].start - margin : 0;
  const padBottom = items.length ? virtualizer.getTotalSize() - (items[items.length - 1].end - margin) : 0;
  const arrive = useArrival(rows !== null);
  return (
    <Page
      title={t('leaderboard.title', { defaultValue: 'Leaderboard' })}
      ledePending={!season}
      lede={
        season
          ? t('leaderboard.lede', {
              defaultValue: 'Season {{id}}, {{from}} to {{to}}. Ranked by return; members with at least one trade.',
              id: season.id,
              from: date(season.startsAt),
              to: date(season.endsAt),
            })
          : undefined
      }
    >
      <div className="overflow-x-auto">
        <table className="w-full" aria-busy={rows === null || undefined}>
          <thead>
            <tr className="border-b border-site-border">
              <th className={TH}>{t('leaderboard.rank', { defaultValue: 'Rank' })}</th>
              <th className={TH}>{t('leaderboard.member', { defaultValue: 'Member' })}</th>
              <th className={`${TH} text-end`}>{t('leaderboard.return', { defaultValue: 'Return' })}</th>
              <th className={`${TH} text-end`}>{t('leaderboard.equity', { defaultValue: 'Equity' })}</th>
            </tr>
          </thead>
          {rows === null ? (
            <TableRowsSkeleton cols={['', '', 'text-end', 'text-end']} rows={10} pad="px-3 py-2" />
          ) : (
            <tbody ref={body} className={arrive}>
              {padTop > 0 && <tr aria-hidden="true" style={{ height: padTop }} />}
              {items.map(({ index }) => {
                const r = list[index];
                return (
                  <tr
                    key={r.rank}
                    data-index={index}
                    ref={virtualizer.measureElement}
                    className="border-b border-site-border"
                  >
                  <td className={TD}>{r.rank}</td>
                  <td className={`${TD} max-w-[40vw] truncate`}>
                    {r.name ?? t('leaderboard.unnamed', { defaultValue: 'Member' })}
                    {r.handle && (
                      <span className="t-meta ms-2 text-site-text-muted">
                        <Handle handle={r.handle} />
                      </span>
                    )}
                  </td>
                  <td className={`${TD} text-end ${toneOf(r.returnPct)}`}>
                    <Num>{formatDec(r.returnPct, 2, { signed: true })}%</Num>
                  </td>
                  <td className={`${TD} text-end`}>{formatDec(r.equity, 2)}</td>
                </tr>
                );
              })}
              {padBottom > 0 && <tr aria-hidden="true" style={{ height: padBottom }} />}
            </tbody>
          )}
        </table>
      </div>
    </Page>
  );
}

export function StreetView() {
  const { t } = useTranslation('rmexchange');
  const ex = useExchangeStore();
  const firms = useLoad<Firm[]>(() => ex.source.firms());
  const asOf = firms?.[0]?.asOf;
  const arrive = useArrival(firms !== null);
  return (
    <Page
      title={t('street.title', { defaultValue: 'The Street' })}
      lede={t('street.lede', {
        defaultValue:
          'The five market-making firms that keep the books full. They trade with real balances and pay fees like everyone else. Stats are 15 minutes delayed during the session; positions are never published.',
      })}
    >
      {asOf && (
        <p className="t-meta text-site-text-muted">
          {t('street.asOf', {
            defaultValue: 'As of {{time}}',
            time: new Date(asOf).toLocaleTimeString([], { hour12: false }),
          })}
        </p>
      )}
      <div className="overflow-x-auto">
        <table className="w-full min-w-[640px]" aria-busy={firms === null || undefined}>
          <thead>
            <tr className="border-b border-site-border">
              <th className={TH}>{t('street.firm', { defaultValue: 'Firm' })}</th>
              <th className={`${TH} text-end`}>{t('street.quotes', { defaultValue: 'Quotes' })}</th>
              <th className={`${TH} text-end`}>{t('street.equity', { defaultValue: 'Equity' })}</th>
              <th className={`${TH} text-end`}>{t('street.pnlDay', { defaultValue: 'P&L today' })}</th>
              <th className={`${TH} text-end`}>{t('street.pnlSeason', { defaultValue: 'P&L season' })}</th>
              <th className={`${TH} text-end`}>{t('street.volume', { defaultValue: 'Volume (season)' })}</th>
              <th className={`${TH} text-end`}>{t('street.share', { defaultValue: 'Share (season)' })}</th>
              <th className={`${TH} text-end`}>{t('street.spread', { defaultValue: 'Avg spread (season)' })}</th>
            </tr>
          </thead>
          {firms === null ? (
            <TableRowsSkeleton cols={['', '', '', '', '', '', '', '']} rows={5} pad="px-3 py-2" />
          ) : (
            <tbody className={arrive}>
              {firms.map((f) => (
                <tr key={f.id} className="border-b border-site-border">
                  <td className={TD}>{f.name}</td>
                  <td className={`${TD} text-end`} title={f.instruments.join(', ')}>
                    {f.instruments.length}
                  </td>
                  <td className={`${TD} text-end`}>{formatCompact(f.equity)}</td>
                  <td className={`${TD} text-end ${toneOf(f.pnlDay)}`}>
                    <Num>{formatDec(f.pnlDay, 0, { signed: true })}</Num>
                  </td>
                  <td className={`${TD} text-end ${toneOf(f.pnlSeason)}`}>
                    <Num>{formatDec(f.pnlSeason, 0, { signed: true })}</Num>
                  </td>
                  <td className={`${TD} text-end`}>{formatCompact(f.volume)}</td>
                  <td className={`${TD} text-end`}>{f.marketSharePct}%</td>
                  <td className={`${TD} text-end`}>
                    {t('street.bps', { defaultValue: '{{n}} bp', n: f.avgSpreadBp })}
                  </td>
                </tr>
              ))}
            </tbody>
          )}
        </table>
      </div>
    </Page>
  );
}

export function AccountView() {
  const { t } = useTranslation('rmexchange');
  const account = useExchange((s) => s.account);
  // At live prices; the snapshot's equity is as of the member's last trade.
  const equity = useExchange(selectEquity);
  const [escConfirm, setEscConfirm] = useEscConfirm();
  const vol = Number(account?.volume30d ?? 0);
  const next = account?.nextTierAt ? Number(account.nextTierAt) : null;
  const floor = FEE_TIERS[account?.feeTier ?? 0].minVolume;
  const progress = next ? Math.min(1, (vol - floor) / (next - floor)) : 1;
  return (
    <Page title={t('account.title', { defaultValue: 'Account' })}>
      <MarginBanner />
      <Section title={t('account.balance', { defaultValue: 'Balance' })}>
        <Definitions>
          <Definition label={t('account.equity', { defaultValue: 'Equity' })}>
            {formatDec(equity, 2)} RMHUSD
          </Definition>
          <Definition label={t('account.cash', { defaultValue: 'Cash' })}>{formatDec(account?.cash, 2)}</Definition>
          <Definition label={t('account.reserved', { defaultValue: 'Reserved for open orders' })}>
            {formatDec(account?.reserved, 2)}
          </Definition>
          {account?.realizedPnl !== undefined && (
            <Definition label={t('account.realized', { defaultValue: 'Realized P&L this season' })}>
              <Num className={toneOf(account.realizedPnl)}>{formatDec(account.realizedPnl, 2, { signed: true })}</Num>
            </Definition>
          )}
        </Definitions>
      </Section>
      <MarginSection />
      <Section title={t('account.fees', { defaultValue: 'Fee tier' })}>
        <p className="t-body">
          {t('account.tierNow', {
            defaultValue: 'Tier {{tier}}. 30-day volume {{vol}} RMHUSD.',
            tier: account?.feeTier ?? 0,
            vol: formatDec(account?.volume30d, 2),
          })}{' '}
          {next !== null
            ? t('account.tierNext', {
                defaultValue: 'Tier {{tier}} at {{at}}.',
                tier: (account?.feeTier ?? 0) + 1,
                at: formatDec(account?.nextTierAt, 0),
              })
            : t('account.tierTop', { defaultValue: 'You are on the top tier.' })}
        </p>
        <div
          role="progressbar"
          aria-label={t('account.tierProgress', { defaultValue: 'Progress to the next tier' })}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(progress * 100)}
          className="h-1.5 w-full rounded-full bg-site-bg-subtle"
        >
          <div className="h-full rounded-full bg-site-text" style={{ width: `${progress * 100}%` }} />
        </div>
        <div className="mt-2 overflow-x-auto">
          <table className="w-full min-w-[520px]">
            <thead>
              <tr className="border-b border-site-border">
                <th className={TH}>{t('account.tier', { defaultValue: 'Tier' })}</th>
                <th className={TH}>{t('account.volume', { defaultValue: '30-day volume' })}</th>
                <th className={`${TH} text-end`}>
                  {t('account.stockRates', { defaultValue: 'Stocks maker / taker, per share' })}
                </th>
                <th className={`${TH} text-end`}>
                  {t('account.cryptoRates', { defaultValue: 'Crypto maker / taker' })}
                </th>
              </tr>
            </thead>
            <tbody>
              {FEE_TIERS.map((ft) => (
                <tr
                  key={ft.tier}
                  aria-current={ft.tier === account?.feeTier ? 'true' : undefined}
                  className={`border-b border-site-border ${ft.tier === account?.feeTier ? 'font-semibold' : ''}`}
                >
                  <td className={TD}>{ft.tier}</td>
                  <td className={TD}>
                    {ft.minVolume ? `≥ ${formatDec(String(ft.minVolume), 0)}` : `< ${formatDec('1000000', 0)}`}
                  </td>
                  <td className={`${TD} text-end`}>
                    {formatRate('stock', ft.stock.maker)} / {formatRate('stock', ft.stock.taker)}
                  </td>
                  <td className={`${TD} text-end`}>
                    {formatRate('crypto', ft.crypto.maker)} / {formatRate('crypto', ft.crypto.taker)}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Section>
      <Section title={t('account.season', { defaultValue: 'Season and resets' })}>
        <p className="t-body">
          {account
            ? t('account.seasonDates', {
                defaultValue: 'Season {{id}} runs {{from}} to {{to}}.',
                id: account.season.id,
                from: date(account.season.startsAt),
                to: date(account.season.endsAt),
              })
            : null}{' '}
          {t('account.resetRules', {
            defaultValue:
              'Every member starts a season with 100,000.00 RMHUSD. At season end the top 10 by return earn badges, then every account resets to 100,000.00 and the markets are redrawn. Your fee tier carries over. RMHUSD is play money: it cannot be bought, sold or turned into RMH Coins.',
          })}
        </p>
      </Section>
      <Section title={t('account.settings', { defaultValue: 'Settings' })}>
        <label className="flex items-center justify-between gap-4 pe-2">
          <span className="t-body">
            {t('account.escConfirm', { defaultValue: 'Ask before Esc cancels all open orders in a symbol' })}
          </span>
          <Switch checked={escConfirm} onCheckedChange={setEscConfirm} />
        </label>
      </Section>
    </Page>
  );
}

const WS_SNIPPET = `const ws = new WebSocket('wss://rmhstudios.com/exchange-ws/v1/stream');
ws.onopen = () => ws.send(JSON.stringify({
  op: 'subscribe',
  channels: ['ticker:PEAR', 'book:PEAR', 'trades:PEAR'],
}));
// {ch, type: 'snapshot' | 'update', seq, data}
// book:<SYM> deltas carry seq; a gap means resubscribe.
ws.onmessage = (e) => console.log(JSON.parse(e.data));`;

export function ApiView() {
  const { t } = useTranslation('rmexchange');
  return (
    <Page
      title={t('api.title', { defaultValue: 'API' })}
      lede={t('api.lede', {
        defaultValue:
          'Trade the same markets from code with your developer API key: REST under /api/v1/exchange and a WebSocket stream.',
      })}
    >
      <Section title={t('api.scopes', { defaultValue: 'Scopes' })}>
        <Definitions>
          <Definition label="read:market">
            {t('api.scopeMarket', {
              defaultValue:
                'Markets, tickers, books, trades, candles, news. Also open without a key at a lower rate limit.',
            })}
          </Definition>
          <Definition label="read:account">
            {t('api.scopeAccount', { defaultValue: 'Your balance, positions, orders and fills.' })}
          </Definition>
          <Definition label="trade:orders">
            {t('api.scopeTrade', { defaultValue: 'Place and cancel orders. 10 orders a second, bursts of 20.' })}
          </Definition>
        </Definitions>
        <p className="t-body flex flex-wrap gap-x-4">
          <a className="underline" href="/developer">
            {t('api.keys', { defaultValue: 'Manage developer keys' })}
          </a>
          <a className="underline" href="/api/v1/openapi.json">
            {t('api.openapi', { defaultValue: 'OpenAPI spec' })}
          </a>
        </p>
      </Section>
      <Section title={t('api.ws', { defaultValue: 'WebSocket quick start' })}>
        <p className="t-body text-site-text-muted">
          {t('api.wsPrivate', {
            defaultValue:
              'Public channels need no token. For orders, fills and account, get a 5-minute token from POST /api/v1/exchange/stream-token and send {"op":"auth","token":...} first.',
          })}
        </p>
        <pre dir="ltr" className="t-meta overflow-x-auto rounded-site bg-site-bg-subtle p-3 font-mono text-site-text">
          <code>{WS_SNIPPET}</code>
        </pre>
      </Section>
      <Section title={t('api.credits', { defaultValue: 'Credits' })}>
        <p className="t-body">
          {t('api.chartCredit', { defaultValue: 'Charts by' })}{' '}
          <a className="underline" href="https://www.tradingview.com/" target="_blank" rel="noreferrer">
            TradingView
          </a>{' '}
          {t('api.chartLicence', { defaultValue: 'Lightweight Charts, Apache License 2.0.' })}
        </p>
      </Section>
    </Page>
  );
}
