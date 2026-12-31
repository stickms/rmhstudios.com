import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { drawing } from '../space/drawing';
import { COUNT, PARTS, VIEW, ellipses } from '../space/fibres';
import type { Set as Look } from '../space/sets';
import names from '../space/names.json';
import views from '../space/views.json';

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

  it('has every name in names.json, which is all a page of React loads of it', () => {
    expect([...names].sort()).toEqual(Object.keys(views).sort());
  });

  it('is drawn in three sheets that turn against each other, every circle once and each melting at its rim', () => {
    for (const [set, view] of Object.entries(views)) {
      const drawn = drawing(set as Look);
      expect(drawn.match(/<svg /g), set).toHaveLength(3);
      const own = [...view];
      own[8] = own[9] = 0;
      const all = ellipses(own);
      const seen = Array.from({ length: COUNT }, (_, k) => all[k * PARTS + 2]!).filter((r) => r > 0);
      expect(drawn.match(/<ellipse /g), set).toHaveLength(seen.length);
      const marks = [...drawn.matchAll(/ id="([^"]+)"/g)].map(([, id]) => id);
      expect(new Set(marks).size, set).toBe(6);
      for (const [, id] of drawn.matchAll(/url\(#([^)]+)\)/g)) expect(marks, set).toContain(id);
    }
  });

  it('is moved by the compositor alone (docs/design/epoch.md, what keeps it there)', () => {
    const sheet = readFileSync(new URL('../../../web-rs/crates/ui/sheets/ground.css', import.meta.url), 'utf8').replace(
      /\/\*[\s\S]*?\*\//g,
      '',
    );
    const rules = [...sheet.matchAll(/([^{}]*\.(?:set-ground|space-drop)[^{}]*)\{([^{}]*)\}/g)];
    expect(rules.length).toBeGreaterThan(20);
    for (const [, name, body] of rules)
      expect(body, name).not.toMatch(/mask|filter|clip-path|box-shadow|border-radius|will-change|reverse/);
    const frames = [...sheet.matchAll(/@keyframes (space-[\w]+)\{((?:[^{}]*\{[^{}]*\})+)\s*\}/g)];
    expect(frames.map(([, name]) => name)).toEqual(
      expect.arrayContaining(['space-turn', 'space-back', 'space-lean', 'space-born', 'space-lag']),
    );
    for (const [, name, body] of frames)
      for (const [, property] of body!.matchAll(/[{;]\s*([\w-]+):/g))
        expect(['transform', 'rotate', 'scale', 'translate'], name).toContain(property);
  });

  it('has a whole turn between a view and itself', () => {
    const { view } = kept[0]!;
    const round = view.map((n, i) => (i >= 2 && i <= 6 ? n + 2 * Math.PI : n));
    ellipses(round).forEach((n, i) => expect(n).toBeCloseTo(ellipses(view)[i]!, 3));
  });
});
