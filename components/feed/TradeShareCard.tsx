/**
 * An RMexcHange trade card (R10): a member's round trip or open position, frozen when they shared it. One picture box:
 * the symbol, the P&L large in the theme's gain or loss colour, an SVG mini chart of the hold with its buy and sell (or
 * "now") markers, the prices and dates, then who shared it and the season. The chart is a static path drawn from the
 * frozen points, so a feed full of cards costs no chart instance and nothing runs at rest (R5).
 *
 * Used by the feed (through `TradeShareCardLazy`), the post page, the share page and the share dialog's preview.
 */
import { useTranslation } from 'react-i18next';
import { Link as LinkIcon } from 'lucide-react';
import { CopyButton } from '@/components/ui/copy-button';
import { Handle } from '@/components/ui/handle';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { bpToPct, holdLabel, pnlTone, sparkGeometry, type TradeCard } from '@/lib/exchange/trade-share';
import { cn } from '@/lib/utils';

const W = 320;
const H = 88;

const TONE = { gain: 'text-site-success', loss: 'text-site-danger' } as const;

const day = (ms: number) =>
  new Date(ms).toLocaleString([], {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
  });

/** Thousands separators on a decimal string, without passing through a float. */
function grouped(dec: string): string {
  const neg = dec.startsWith('-');
  const [int, frac] = (neg ? dec.slice(1) : dec).split('.');
  return `${neg ? '−' : ''}${int!.replace(/\B(?=(\d{3})+(?!\d))/g, ',')}${frac !== undefined ? `.${frac}` : ''}`;
}

export function shareUrl(id: string): string {
  const origin = typeof window === 'undefined' ? 'https://rmhstudios.com' : window.location.origin;
  return `${origin}/rmexchange/trade/${id}`;
}

export function TradeShareCard({ card, className }: { card: TradeCard; className?: string }) {
  const { t } = useTranslation('rmexchange');
  const tone = pnlTone(card.pnlBp);
  const open = card.status === 'open';
  const entryPx = Number(card.entryPx) * 100;
  const exitPx = Number(card.exitPx) * 100;
  const g = sparkGeometry(card.chart.points, { t: card.entryAt, px: entryPx }, { t: card.exitAt, px: exitPx }, W, H);
  const who = card.author.name || (card.author.handle ? `@${card.author.handle}` : '');
  const pct = `${bpToPct(card.pnlBp)}%`;
  const amount = card.pnl === null ? null : `${card.pnlBp >= 0 ? '+' : ''}${grouped(card.pnl)} RMHUSD`;

  return (
    // A figure: the card is one picture of the trade, its border the picture's edge (not a group box).
    <figure className={cn('m-0 overflow-hidden rounded-site border border-site-border bg-site-bg', className)}>
      <a
        href={`/rmexchange?symbol=${encodeURIComponent(card.symbol)}`}
        className="block px-3 pt-3 no-underline focus-visible:outline-2 focus-visible:outline-site-text"
        aria-label={t('share.open', { defaultValue: 'Open {{symbol}} on RMexcHange', symbol: card.symbol })}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-baseline justify-between gap-3">
          <p className="min-w-0 truncate">
            <span className="t-heading text-site-text">{card.symbol}</span>{' '}
            <span className="t-body text-site-text-muted">{card.name}</span>
          </p>
          <span className="t-meta shrink-0 text-site-text-muted">
            {t('share.long', { defaultValue: 'Long' })} ·{' '}
            {open
              ? t('share.status-open', { defaultValue: 'Open' })
              : t('share.status-closed', { defaultValue: 'Closed' })}
          </span>
        </div>
        <p className={cn('mt-1 flex flex-wrap items-baseline gap-x-3', TONE[tone])}>
          <bdi dir="ltr" className="t-title tabular-nums">
            {pct}
          </bdi>
          {amount && (
            <bdi dir="ltr" className="t-body tabular-nums">
              {amount}
            </bdi>
          )}
        </p>
        <svg
          viewBox={`0 0 ${W} ${H}`}
          preserveAspectRatio="none"
          className="mt-2 block h-[88px] w-full"
          role="img"
          aria-label={t('share.chart', {
            defaultValue: '{{symbol}} price from {{from}} to {{to}}',
            symbol: card.symbol,
            from: card.entryPx,
            to: card.exitPx,
          })}
        >
          {g.d && (
            <path
              d={g.d}
              fill="none"
              stroke="currentColor"
              strokeWidth={1.5}
              vectorEffect="non-scaling-stroke"
              className="text-site-text-muted"
            />
          )}
          <line
            x1={g.entry.x}
            x2={g.exit.x}
            y1={g.entry.y}
            y2={g.exit.y}
            stroke="currentColor"
            strokeDasharray="3 3"
            vectorEffect="non-scaling-stroke"
            className={TONE[tone]}
          />
          <circle cx={g.entry.x} cy={g.entry.y} r={4} className="fill-site-text" />
          <circle cx={g.exit.x} cy={g.exit.y} r={4} fill="currentColor" className={TONE[tone]} />
        </svg>
        <dl className="mt-2 grid grid-cols-3 gap-2 border-t border-site-border py-2">
          <div className="min-w-0">
            <dt className="t-meta text-site-text-muted">{t('share.bought', { defaultValue: 'Bought' })}</dt>
            <dd className="t-body tabular-nums text-site-text">{grouped(card.entryPx)}</dd>
            <dd className="t-meta truncate text-site-text-muted">{day(card.entryAt)}</dd>
          </div>
          <div className="min-w-0">
            <dt className="t-meta text-site-text-muted">
              {open ? t('share.now', { defaultValue: 'Now' }) : t('share.sold', { defaultValue: 'Sold' })}
            </dt>
            <dd className="t-body tabular-nums text-site-text">{grouped(card.exitPx)}</dd>
            <dd className="t-meta truncate text-site-text-muted">{day(card.exitAt)}</dd>
          </div>
          <div className="min-w-0">
            <dt className="t-meta text-site-text-muted">{t('share.held', { defaultValue: 'Held' })}</dt>
            <dd className="t-body tabular-nums text-site-text">{holdLabel(card.exitAt - card.entryAt)}</dd>
            {card.qty !== null && (
              <dd className="t-meta truncate text-site-text-muted">
                {t('share.qty', { defaultValue: 'Qty {{qty}}', qty: card.qty })}
              </dd>
            )}
          </div>
        </dl>
      </a>
      <div className="flex items-center gap-2 border-t border-site-border px-3 py-2">
        <UserAvatar src={card.author.image} alt="" size={20} fallbackName={who} />
        <p className="t-meta min-w-0 flex-1 text-site-text-muted">
          <span className="block truncate">
            {card.author.handle ? <Handle handle={card.author.handle} /> : who} ·{' '}
            {t('share.brand', { defaultValue: 'RMexcHange season {{season}}', season: card.season })}
          </span>
          {/* The small print is never cut: it is what makes the card honest. */}
          <span className="block">{t('share.play-money', { defaultValue: 'Simulated, play money' })}</span>
        </p>
        {card.id && (
          <CopyButton
            value={shareUrl(card.id)}
            icon={LinkIcon}
            size="xs"
            label={t('share.copy-link', { defaultValue: 'Copy link' })}
            onClick={(e) => e.stopPropagation()}
          />
        )}
      </div>
    </figure>
  );
}
