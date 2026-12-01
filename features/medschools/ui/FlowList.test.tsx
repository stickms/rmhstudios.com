import { readFileSync } from 'node:fs';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_key: string, o: { defaultValue: string; [k: string]: unknown }) => {
      const tpl =
        o.count === 1 && typeof o.defaultValue_one === 'string' ? (o.defaultValue_one as string) : o.defaultValue;
      return tpl.replace(/\{\{(\w+)\}\}/g, (_m, k: string) => String(o[k] ?? ''));
    },
    i18n: { language: 'en-US' },
  }),
}));

import { FlowList } from './FlowList';
import { OtherSchoolsCard } from './OtherSchoolsCard';

const edges = [
  { slug: 'yale', name: 'Yale School of Medicine', people: 15, pct: 62, medianGapDays: 9 },
  { slug: 'duke', name: 'Duke', people: 5, pct: 21, medianGapDays: -3 },
  { slug: 'nyu', name: 'NYU', people: 4, pct: 17, medianGapDays: 0 },
  { slug: 'x', name: 'X', people: 3, pct: 12, medianGapDays: null },
];
const css = readFileSync('features/medschools/ui/medschools/sections-charts.css', 'utf8');
const block = (selector: string): string => {
  const m = new RegExp(`${selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\s*\\{([^}]*)\\}`).exec(css);
  return m?.[1] ?? '';
};

describe('FlowList', () => {
  const html = renderToString(<FlowList edges={edges} />);

  it('is one row per school with its share, members and when they interviewed relative to here', () => {
    expect(html.match(/<li/g)).toHaveLength(4);
    expect(html).toContain('Yale School of Medicine');
    expect(html).toContain('62%');
    expect(html).toContain('15 members');
    expect(html).toContain('9 days later');
    expect(html).toContain('3 days earlier');
    expect(html).toContain('same day');
  });

  it('draws a proportional bar per row, hidden from assistive tech (the words carry the numbers)', () => {
    expect(html.match(/aria-hidden="true"/g)?.length).toBeGreaterThanOrEqual(4);
    expect(html).toContain('inline-size:62%');
  });
});

describe('OtherSchoolsCard', () => {
  const html = renderToString(<OtherSchoolsCard edges={edges} />);

  it('is a labelled, keyboard-focusable region holding the list', () => {
    expect(html).toContain('role="region"');
    expect(html).toContain('tabindex="0"');
    expect(html).toMatch(/aria-label="[^"]+"/);
    expect(html).toContain('Yale School of Medicine');
  });

  it('draws nothing for no edges', () => {
    expect(renderToString(<OtherSchoolsCard edges={[]} />)).toBe('');
  });
});

describe('the phone and scroll rules in the stylesheet', () => {
  it('a row is at least a touch target tall', () => {
    expect(block('.medapp-flowrow')).toMatch(/min-block-size:\s*44px/);
  });

  it('the card scrolls inside itself, contained, bounded to the screen, with a sticky header', () => {
    const card = block('.medapp-flowcard');
    expect(card).toMatch(/overflow-y:\s*auto/);
    expect(card).toMatch(/overscroll-behavior:\s*contain/);
    expect(card).toMatch(/max-block-size:\s*min\(24rem,\s*60dvh\)/);
    expect(block('.medapp-flowcard__head')).toMatch(/position:\s*sticky/);
  });

  it('the Sankey stays left to right in Arabic, like the other charts: its labels are start-anchored beside their nodes', () => {
    expect(block('.medapp-flow')).toMatch(/direction:\s*ltr/);
  });

  it('the Sankey is not drawn under 600px and the page never scrolls sideways', () => {
    expect(css).toMatch(/@media \(max-width: 599px\)\s*\{[^@]*\.medapp-flow\s*\{[^}]*display:\s*none/);
    expect(block('.medapp-flowsection')).toMatch(/min-inline-size:\s*0/);
    expect(block('.medapp-flowrow')).toMatch(/overflow-wrap:\s*anywhere/);
  });
});
