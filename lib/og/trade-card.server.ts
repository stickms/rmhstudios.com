/**
 * The link-preview card for a shared RMexcHange trade (R10): the generic page card, with the trade's mini chart as its
 * picture. The chart is drawn here as SVG (entry and exit markers, the dashed line between them in the gain or loss
 * colour) and handed to the page card as `artBytes`; the figures go in the title, subtitle and chips.
 */
import { renderPageCard } from '@/lib/og/page-card.server';
import { DANGER, INK, MUTED, SUCCESS, WELL } from '@/lib/og/shared.server';
import { bpToPct, holdLabel, pnlTone, sparkGeometry, type TradeCard } from '@/lib/exchange/trade-share';

const W = 640;
const H = 400;

/** The chart as SVG bytes (no `currentColor`: the rasteriser has no CSS). Drawn here from numbers, never from input. */
export function tradeChartSvg(card: TradeCard): Buffer {
  const colour = pnlTone(card.pnlBp) === 'gain' ? SUCCESS : DANGER;
  const g = sparkGeometry(
    card.chart.points,
    { t: card.entryAt, px: Number(card.entryPx) * 100 },
    { t: card.exitAt, px: Number(card.exitPx) * 100 },
    W,
    H,
    40,
  );
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}">
<rect width="${W}" height="${H}" fill="${WELL}"/>
${g.d ? `<path d="${g.d}" fill="none" stroke="${MUTED}" stroke-width="4" stroke-linejoin="round"/>` : ''}
<line x1="${g.entry.x}" y1="${g.entry.y}" x2="${g.exit.x}" y2="${g.exit.y}" stroke="${colour}" stroke-width="3" stroke-dasharray="10 8"/>
<circle cx="${g.entry.x}" cy="${g.entry.y}" r="12" fill="${INK}"/>
<circle cx="${g.exit.x}" cy="${g.exit.y}" r="12" fill="${colour}"/>
</svg>`;
  return Buffer.from(svg);
}

export function renderTradeCard(card: TradeCard): Promise<Buffer> {
  const open = card.status === 'open';
  const pct = `${bpToPct(card.pnlBp)}%`;
  const stats = [
    { value: pct, label: open ? 'unrealized' : 'P&L', lead: true },
    ...(card.pnl === null ? [] : [{ value: `${card.pnlBp >= 0 ? '+' : ''}${card.pnl}`, label: 'RMHUSD' }]),
    { value: holdLabel(card.exitAt - card.entryAt), label: open ? 'held so far' : 'held' },
  ];
  return renderPageCard({
    // The snapshot never changes, so the share id is the whole identity.
    cacheKey: `rmexchange-trade:${card.id}`,
    eyebrow: 'RMexcHange trade',
    lead: `${card.name} · long`,
    title: `${card.symbol} ${pct}`,
    subtitle: `Bought at ${card.entryPx}, ${open ? 'now' : 'sold at'} ${card.exitPx}. Season ${card.season}. Simulated, play money.`,
    stats,
    byline:
      card.author.name || card.author.handle
        ? { name: card.author.name || `@${card.author.handle}`, handle: card.author.handle, image: card.author.image }
        : null,
    artBytes: tradeChartSvg(card),
    path: `/rmexchange/trade/${card.id}`,
  });
}
