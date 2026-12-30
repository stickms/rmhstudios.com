import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { COUNT, PARTS, VIEW, ellipses } from '../space/fibres';

/** What the server's drawing is held to as well (web-rs/crates/ui/src/fibres.rs). */
const kept = JSON.parse(
  readFileSync(new URL('../../../web-rs/crates/ui/src/fibres.json', import.meta.url), 'utf8'),
) as { view: number[]; fibres: number[][] }[];

describe('the space behind every page', () => {
  it('is the same in the browser as in the page the server sent', () => {
    expect(kept.length).toBeGreaterThan(2);
    for (const { view, fibres } of kept) {
      expect(view).toHaveLength(VIEW.length);
      const all = ellipses(view);
      const mine = Array.from({ length: COUNT }, (_, k) => Array.from(all.slice(k * PARTS, (k + 1) * PARTS)));
      const seen = mine.filter(([, , r]) => r! > 0);
      expect(seen).toHaveLength(fibres.length);
      seen.forEach((parts, k) => parts.forEach((n, i) => expect(Math.abs(n - fibres[k]![i]!)).toBeLessThan(0.02)));
    }
  });

  it('has a whole turn between a view and itself', () => {
    const { view } = kept[0]!;
    const round = view.map((n, i) => (i >= 2 && i <= 6 ? n + 2 * Math.PI : n));
    ellipses(round).forEach((n, i) => expect(n).toBeCloseTo(ellipses(view)[i]!, 3));
  });
});
