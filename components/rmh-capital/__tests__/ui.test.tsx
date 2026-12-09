// @vitest-environment node
import { readFileSync } from 'node:fs';
import { createElement } from 'react';
import type { ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

const t = (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) => {
  let out = o?.defaultValue ?? _k;
  for (const [k, v] of Object.entries(o ?? {})) out = out.replaceAll(`{{${k}}}`, String(v));
  return out;
};
vi.mock('react-i18next', () => ({ useTranslation: () => ({ t, i18n: { language: 'en' } }) }));
vi.mock('@tanstack/react-router', () => ({
  createLink:
    (Comp: (p: Record<string, unknown>) => ReactNode) =>
    ({ to, hash: _h, search: _s, viewTransition: _v, activeProps: _a, ...rest }: Record<string, unknown>) =>
      createElement(Comp, { ...rest, href: to }),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/' } }),
  useRouter: () => ({ history: { location: { state: {} } }, subscribe: () => () => {}, navigate: () => {} }),
}));

const { ScaleNote, scaleNotePosition } = await import('../ui/ScaleNote');
const { Figure, figureEm } = await import('../ui/Figure');
const { Ticket } = await import('../ui/Ticket');
const { Cta } = await import('../ui/Cta');
const { getDeal, DEAL_IDS } = await import('../content/deals');
const { DEAL_AMOUNT_USD } = await import('../content/amounts');

describe('scaleNotePosition', () => {
  it('places an amount by its power of ten between $1 and $10 trillion', () => {
    expect(scaleNotePosition(1)).toBe(0);
    expect(scaleNotePosition(1e13)).toBe(100);
    expect(scaleNotePosition(1e6)).toBeCloseTo((6 / 13) * 100, 1);
    expect(scaleNotePosition(955e9)).toBeCloseTo((Math.log10(955e9) / 13) * 100, 1);
  });
  it('holds the ends for amounts off the strip', () => {
    expect(scaleNotePosition(0.5)).toBe(0);
    expect(scaleNotePosition(0)).toBe(0);
    expect(scaleNotePosition(-3)).toBe(0);
    expect(scaleNotePosition(Number.NaN)).toBe(0);
    expect(scaleNotePosition(1e15)).toBe(100);
  });
  it('rises with the amount', () => {
    const xs = [50, 35e6, 225e6, 955e9].map(scaleNotePosition);
    expect([...xs].sort((a, b) => a - b)).toEqual(xs);
  });
});

describe('ScaleNote', () => {
  const out = renderToString(createElement(ScaleNote, { usd: 225e6 }));
  it('is hidden from assistive tech: the figure says the amount', () => {
    expect(out).toMatch(/^<span class="rc-scale-note" aria-hidden="true">/);
  });
  it('draws a tick per power of ten, a longer one every third, and one dot', () => {
    expect(out.match(/rc-scale-note-tick/g)).toHaveLength(14);
    expect(out.match(/data-major/g)).toHaveLength(5);
    expect(out.match(/class="rc-scale-note-dot"/g)).toHaveLength(1);
    expect(out).toContain(`--p:${scaleNotePosition(225e6)}`);
  });
  it('labels its two ends in words', () => {
    expect(out).toContain('<bdi>$1</bdi>');
    expect(out).toContain('<bdi>$10 trillion</bdi>');
  });
  it('marks other amounts as hollow dots', () => {
    const many = renderToString(createElement(ScaleNote, { usd: 50, others: [35e6, 955e9] }));
    expect(many.match(/rc-scale-note-dot--other/g)).toHaveLength(2);
  });
});

describe('Figure', () => {
  it('carries its width in em, wider for a longer figure', () => {
    expect(figureEm('$955', 'billion')).toBeGreaterThan(figureEm('$50', undefined));
    // Measured: "$955 billion" at the one figure width (112.5%) is about 3.9em of the figure face.
    expect(figureEm('$955', 'billion')).toBeGreaterThan(3.9);
    expect(figureEm('$955', 'billion')).toBeLessThan(4.5);
  });
  it('sets every figure at one width, whatever its amount', () => {
    const small = renderToString(createElement(Figure, { value: '$50', amount: 50 }));
    const big = renderToString(createElement(Figure, { value: '$955', unit: 'billion', amount: 955e9 }));
    expect(small).not.toContain('--rc-mag');
    expect(big).not.toContain('--rc-mag');
    const css = readFileSync(new URL('../styles/core.css', import.meta.url), 'utf8');
    const rule = css.slice(css.indexOf('.rc-t-figure {'), css.indexOf('}', css.indexOf('.rc-t-figure {')));
    expect(rule).toContain('font-stretch: var(--rc-wdth-figure)');
    expect(rule).not.toMatch(/--rc-mag|calc\(/);
    expect(css).toMatch(/--rc-wdth-figure: 112\.5%/);
  });
  it('counts only the longest word of a figure that is a word, and lets it wrap', () => {
    expect(figureEm('Strategic advisor', undefined)).toBe(figureEm('Strategic', undefined));
    const out = renderToString(createElement(Figure, { value: 'Strategic advisor', size: 'medium' }));
    expect(out).toContain('data-text=""');
    expect(renderToString(createElement(Figure, { value: '0.000001%' }))).not.toContain('data-text');
  });
  it('writes the width onto the figure and draws a scale note under the number when asked', () => {
    const out = renderToString(createElement(Figure, { value: '$225', unit: 'million', amount: 225e6, scale: true }));
    expect(out).toMatch(/--rc-fig-em:[\d.]+/);
    expect(out.indexOf('rc-figure-n')).toBeLessThan(out.indexOf('rc-scale-note'));
    expect(renderToString(createElement(Figure, { value: '6', scale: true }))).not.toContain('rc-scale-note');
  });
  it('isolates the number so it keeps its own order in a right-to-left page', () => {
    const out = renderToString(createElement(Figure, { value: '$35', unit: 'million' }));
    expect(out).toMatch(/<bdi>\$35(<!-- -->)? <span class="rc-figure-unit">million<\/span><\/bdi>/);
  });
  it('rolls: one span per character, named once, text unchanged', () => {
    const out = renderToString(createElement(Figure, { value: '$955', unit: 'billion', amount: 955e9, roll: true }));
    expect(out).toContain('aria-label="$955 billion"');
    expect(out.match(/class="rc-fig-c"/g)).toHaveLength(4);
    expect(out).toContain('style="--c:0"');
    expect(out).toContain('style="--c:3"');
    expect(out.match(/class="rc-figure-unit"/g)).toHaveLength(1);
    expect(out.replace(/<[^>]+>/g, '').replace(/<!-- -->/g, '')).toBe('$955 billion');
    expect(out).toMatch(/<bdi /);
    expect(out).toContain('dir="ltr"');
  });
  it('rolls nothing by default', () => {
    expect(renderToString(createElement(Figure, { value: '$955', unit: 'billion' }))).not.toContain('rc-fig-c');
  });
  it('hides rolled characters from assistive tech and keeps the unit one span', () => {
    const out = renderToString(createElement(Figure, { value: '$35', unit: 'million', roll: true }));
    expect(out.match(/aria-hidden="true"/g)!.length).toBeGreaterThanOrEqual(4);
    expect(out).toContain('million</span>');
  });
  it('styles the roll under the entrance wrappers only, and with the dollar sign room', () => {
    const css = readFileSync(new URL('../styles/ui.css', import.meta.url), 'utf8');
    expect(css).toContain('[data-rc-watch]:not([data-rc-seen]) .rc-fig-c');
    expect(css).toContain('var(--c, 0) * 28ms');
    expect(css).not.toMatch(/\.rc-figure-n[^{]*\{[^}]*overflow:\s*hidden/);
  });
});

describe('Ticket', () => {
  const deals = DEAL_IDS.map((id) => getDeal(t as never, id));
  it('carries no record line or satire notice: the end panel does', () => {
    for (const d of deals) {
      const out = renderToString(createElement(Ticket, { deal: d }));
      expect(out).not.toMatch(/matter of (record|karma)|satire|fiction/i);
      expect(out).not.toContain('rc-ticket-record');
      expect(out).not.toContain('rc-glass');
    }
  });
  it('reads date, parties, amount, what, role and the way in, in that order', () => {
    const out = renderToString(createElement(Ticket, { deal: deals[0]!, heading: 'h2' }));
    const order = ['rc-ticket-date', 'rc-ticket-parties', 'rc-ticket-amount', 'rc-ticket-what', 'rc-ticket-role', 'rc-ticket-go'].map(
      (c) => out.indexOf(c),
    );
    expect(order.every((x) => x > 0)).toBe(true);
    expect([...order].sort((a, b) => a - b)).toEqual(order);
    expect(out).toContain('<h2 ');
  });
  it('keeps its view-transition name unless travel is off', () => {
    const d = deals[0]!;
    expect(renderToString(createElement(Ticket, { deal: d }))).toContain(`view-transition-name:rc-deal-${d.id}`);
    expect(renderToString(createElement(Ticket, { deal: d, travel: false }))).not.toContain('view-transition-name');
    expect(DEAL_AMOUNT_USD[d.id]).toBeGreaterThan(0);
  });
});

describe('Cta', () => {
  it('is a ledger line: a label on a rule, with no glass for solid or line', () => {
    for (const variant of ['solid', 'line'] as const) {
      const out = renderToString(<Cta to="/rmh-capital/firm" variant={variant}>Open</Cta>);
      expect(out).toContain(`rc-cta rc-cta--${variant}`);
      expect(out).toContain('<span class="rc-cta-label rc-t-head">Open</span>');
      expect(out).not.toContain('rc-glass');
    }
  });
  it('keeps the bare link a plain label', () => {
    const out = renderToString(<Cta to="/rmh-capital/firm" variant="text">Open</Cta>);
    expect(out).toContain('<span class="rc-cta-label">Open</span>');
  });
});
