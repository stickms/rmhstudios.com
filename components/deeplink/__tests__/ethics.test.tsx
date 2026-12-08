// @vitest-environment node
/**
 * The Ethics deed: every combination of the four release switches gives its ruling, the seal's state (whole and "Sealed"
 * only when nothing refused was offered, otherwise "Withheld") and the status text a screen reader hears. The suite has no
 * DOM, so the page's switch state is fed in by wrapping `useState` and the page is rendered to HTML.
 */
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

type Offer = Record<'raw' | 'derived' | 'ids' | 'times', boolean>;
const forced = vi.hoisted(() => ({ offer: null as Offer | null }));

vi.mock('react', async (importOriginal) => {
  const real = await importOriginal<typeof import('react')>();
  return {
    ...real,
    useState: ((init: unknown) => {
      if (forced.offer && init && typeof init === 'object' && 'raw' in init) return [forced.offer, () => {}];
      return real.useState(init as never);
    }) as unknown as typeof real.useState,
  };
});
vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_, k: string) => String(o?.[k] ?? '')),
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ children, className }: { children?: unknown; className?: string }) => createElement('a', { className }, children as never),
}));

const { EthicsPage } = await import('../pages/EthicsPage');

const text = (html: string) => html.replace(/<!-- -->/g, '').replace(/<[^>]+>/g, ' ').replace(/&#x27;/g, "'").replace(/\s+/g, ' ');
const KEYS = ['raw', 'derived', 'ids', 'times'] as const;
/** Raw recordings and identifiers are refused; derived features and timestamps are accepted (timestamps as aggregates). */
const REFUSED: Record<(typeof KEYS)[number], boolean> = { raw: true, derived: false, ids: true, times: false };

function render(offer: Offer) {
  forced.offer = offer;
  try {
    return renderToString(createElement(EthicsPage));
  } finally {
    forced.offer = null;
  }
}

describe('the deed on the Ethics page', () => {
  it('answers every combination of the four switches with its ruling, seal and status text', () => {
    for (let mask = 0; mask < 16; mask++) {
      const offer = Object.fromEntries(KEYS.map((k, i) => [k, Boolean(mask & (1 << i))])) as Offer;
      const offered = KEYS.filter((k) => offer[k]);
      const refused = offered.filter((k) => REFUSED[k]).length;
      const accepted = offered.length - refused;
      const html = render(offer);
      const body = text(html);
      const label = JSON.stringify(offer);

      expect(body, label).toContain(`Ruling: ${accepted} accepted, ${refused} refused.`);
      expect(html.match(/role="switch" aria-checked="true"/g) ?? [], label).toHaveLength(offered.length);
      expect(html.match(/role="switch" aria-checked="false"/g) ?? [], label).toHaveLength(4 - offered.length);
      expect(html.match(/data-v="refused"/g) ?? [], label).toHaveLength(refused);
      expect(html.match(/Not requested\. Nothing to rule on\./g) ?? [], label).toHaveLength(4 - offered.length);

      const sealed = refused === 0;
      expect(html, label).toContain(`class="et-seal" data-sealed="${sealed}"`);
      expect(body, label).toContain(sealed ? 'Sealed' : 'Withheld');
      expect(body, label).not.toContain(sealed ? 'Withheld' : 'Sealed');
      expect(html, label).toMatch(
        new RegExp(`<p class="dl-sr" role="status" aria-live="polite">Seal: ${sealed ? 'Sealed' : 'Withheld'}</p>`),
      );
    }
  });

  it('starts with everything offered, so the seal opens Withheld', () => {
    const html = renderToString(createElement(EthicsPage));
    expect(text(html)).toContain('Ruling: 2 accepted, 2 refused.');
    expect(html).toContain('data-sealed="false"');
    expect(text(html)).toContain('Seal: Withheld');
  });

  it('words each verdict, and says timestamps are accepted only as aggregates', () => {
    const body = text(render({ raw: true, derived: true, ids: true, times: true }));
    expect(body).toContain('Refused. It never holds raw recordings.');
    expect(body).toContain('Accepted. Accepted for a stated question');
    expect(body).toContain('Accepted as aggregates only. Per-trial timestamps come only as aggregates.');
  });
});
