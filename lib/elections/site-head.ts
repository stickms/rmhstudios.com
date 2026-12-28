import type { ElectionSection } from './site';

/**
 * The share card every RMH Elections page names: the live board drawn by
 * /api/og/elections (lib/og/api/og.elections.server.ts). The card is dynamic, so
 * `v` changes every 5 minutes and crawlers that cache by URL pick up a moving
 * board; a shared prediction map (`p`), a race (`race`) or a page (`section`) draws that instead.
 * The picks themselves are never drawn, only counted.
 *
 * Client-safe and tiny: route heads import it.
 */
export function electionsCard(
  cycle: { kind: string; year: number; date: string } | undefined,
  extra: { p?: string; race?: string; section?: ElectionSection } = {},
  now = Date.now(),
): string {
  const bucket = Math.floor(now / 300_000);
  const cycleParam = cycle ? (cycle.kind === 'other' ? cycle.date : String(cycle.year)) : '';
  let url = `/api/og/elections?cycle=${cycleParam}&v=${bucket}`;
  if (extra.p) url += `&p=${encodeURIComponent(extra.p)}`;
  else if (extra.race) url += `&race=${encodeURIComponent(extra.race)}`;
  else if (extra.section) url += `&section=${extra.section}`;
  return url;
}
