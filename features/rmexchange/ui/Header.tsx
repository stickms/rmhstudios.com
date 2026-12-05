/** The symbol header: picker, last, change, H/L/Vol, session countdown, equity. */
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Select } from '@/components/ui/select';
import { INSTRUMENTS, SECTORS } from '@features/rmexchange/engine/instruments';
import { formatCompact, formatDec } from '@features/rmexchange/engine/decimal';
import { selectEquity } from '@features/rmexchange/engine/live-account';
import { toneOf, useExchange, useExchangeStore, useMarket, Num } from './context';
import { sectorLabel } from './labels';

function useNow(active: boolean) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!active) return;
    // The countdown is data (time to the session change), redrawn once a second while it shows.
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, [active]);
  return now;
}

function hms(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  return `${h}:${String(m).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
}

export function SessionStatus({ symbol }: { symbol: string }) {
  const { t } = useTranslation('rmexchange');
  const market = useMarket(symbol);
  const now = useNow(Boolean(market?.nextChange));
  if (!market) return null;
  const open = market.status === 'open' && (!market.nextChange || market.nextChange > now);
  return (
    <span className="t-meta inline-flex items-center gap-1.5 whitespace-nowrap tabular-nums">
      <span aria-hidden className={open ? 'text-site-success' : 'text-site-text-muted'}>
        {open ? '●' : '○'}
      </span>
      {market.nextChange === null
        ? t('session.always', { defaultValue: 'Open 24/7' })
        : open
          ? t('session.openFor', { defaultValue: 'Open, closes in {{time}}', time: hms(market.nextChange - now) })
          : t('session.closedFor', { defaultValue: 'Closed, opens in {{time}}', time: hms(market.nextChange - now) })}
    </span>
  );
}

export function SymbolPicker() {
  const { t } = useTranslation('rmexchange');
  const ex = useExchangeStore();
  const symbol = useExchange((s) => s.symbol);
  return (
    <Select
      controlSize="sm"
      aria-label={t('header.symbol', { defaultValue: 'Symbol' })}
      value={symbol}
      onChange={(e) => ex.selectSymbol(e.target.value)}
      containerClassName="w-60"
    >
      {SECTORS.map((sector) => (
        <optgroup key={sector} label={sectorLabel(t, sector)}>
          {INSTRUMENTS.filter((i) => i.sector === sector).map((i) => (
            <option key={i.symbol} value={i.symbol}>
              {`${i.symbol} · ${i.name}`}
            </option>
          ))}
        </optgroup>
      ))}
    </Select>
  );
}

/** Equity at live prices: its own leaf, so a tick in another symbol re-renders this figure and not the header. */
function Equity() {
  const equity = useExchange(selectEquity);
  return <span className="text-site-text">{formatDec(equity, 2)}</span>;
}

/**
 * `compact` drops the H/L/Vol and equity cells (the phone layout). `'responsive'` keeps them and lets CSS hide them below
 * the desktop breakpoint, for the server-drawn frame, which cannot know the width.
 */
export function Header({ compact = false }: { compact?: boolean | 'responsive' }) {
  const { t } = useTranslation('rmexchange');
  const symbol = useExchange((s) => s.symbol);
  const tk = useExchange((s) => s.tickers[symbol]);
  const tone = toneOf(tk?.change);
  const glyph = Number(tk?.change ?? 0) > 0 ? '▲' : Number(tk?.change ?? 0) < 0 ? '▼' : '';
  return (
    <div className="flex flex-wrap items-center gap-x-5 gap-y-2 py-2">
      <SymbolPicker />
      <div className="flex items-baseline gap-3 tabular-nums">
        <span className="t-heading text-site-text">{formatDec(tk?.last, 2)}</span>
        <span className={`t-body ${tone}`}>
          <span aria-hidden>{glyph} </span>
          <Num>{tk?.changePct ? `${formatDec(tk.changePct, 2, { signed: true })}%` : '–'}</Num>
        </span>
      </div>
      {compact !== true && (
        <dl className={`t-meta gap-4 tabular-nums text-site-text-muted ${compact ? 'hidden xl:flex' : 'flex'}`}>
          <div className="flex gap-1">
            <dt>{t('header.high', { defaultValue: 'H' })}</dt>
            <dd className="text-site-text">{formatDec(tk?.high, 2)}</dd>
          </div>
          <div className="flex gap-1">
            <dt>{t('header.low', { defaultValue: 'L' })}</dt>
            <dd className="text-site-text">{formatDec(tk?.low, 2)}</dd>
          </div>
          <div className="flex gap-1">
            <dt>{t('header.volume', { defaultValue: 'Vol' })}</dt>
            <dd className="text-site-text">{formatCompact(tk?.volume)}</dd>
          </div>
        </dl>
      )}
      <SessionStatus symbol={symbol} />
      {compact !== true && (
        <span
          className={`t-meta ms-auto whitespace-nowrap tabular-nums text-site-text-muted ${compact ? 'hidden xl:inline' : ''}`}
        >
          {t('header.equity', { defaultValue: 'Equity' })}{' '}
          <Equity />
        </span>
      )}
    </div>
  );
}
