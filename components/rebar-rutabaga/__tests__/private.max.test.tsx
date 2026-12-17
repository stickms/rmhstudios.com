// @vitest-environment node
/**
 * The maximalist private dining page (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Private
 * dining" and "Second pass"): a banquet painting. It keeps the table drawn from above that lays itself for the number
 * chosen, the stepper, the total, the deposit, the rule, the two rooms as the control, the four steps by email and the
 * mailto link. It gains a menu card printed for the party, a seating note, what the deposit covers, a toast for the
 * occasion and the Swedish table customs, with a caption on most of its pictures. Everything is in server HTML,
 * nothing hidden before scripts.
 */
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_, k: string) => String(o?.[k] ?? '')),
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, children, className }: { to: string; children?: unknown; className?: string }) => createElement('a', { href: to, className }, children as never),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rebar-rutabaga/private-dining' } }),
  useRouter: () => ({ invalidate: () => Promise.resolve() }),
  Outlet: () => null,
}));

const text = (html: string) =>
  html
    .replace(/<!-- -->/g, '')
    .replace(/<[^>]+>/g, ' ')
    .replace(/&amp;/g, '&')
    .replace(/&#x27;/g, "'")
    .replace(/&quot;/g, '"')
    .replace(/\s+/g, ' ');

const { PrivateDiningPage } = await import('../PrivateDiningPage');
const { COURSES } = await import('@/lib/rebar-rutabaga/menu');
const { PRIVATE, PRIVATE_PAIRS, menuCard } = await import('@/lib/rebar-rutabaga/private-table');
const { ratio } = await import('../menu-palette');

const html = renderToString(createElement(PrivateDiningPage));
const t = text(html);

describe('the maximalist private dining page keeps everything', () => {
  it('keeps the head, the rooms, the rule and the table', () => {
    for (const s of [
      'Private dining',
      'A room to yourselves.',
      'Rebar & Rutabaga · Verkstadsgatan 4 · Göteborg',
      'Choose the room.',
      'The pattern shop',
      'The whole hall',
      '212 bending templates',
      'On Tuesdays the room is otherwise dark.',
      '6 to 10',
      '14 to 22',
      'Wed–Sat, 17:30 or 20:45',
      'Tuesdays, from 19:00',
      'Nine courses for 8',
      'Deposit to confirm',
      'No room fee. Any service night, Wednesday to Saturday.',
      'Laid on the table',
      '5.4 m',
    ]) {
      expect(t).toContain(s);
    }
    // the table drawn from above, laid for eight in the shop by default
    expect(html).toContain('role="img"');
    expect(html).toContain('The pattern shop seen from above: one steel table, 8 places');
    expect(html.match(/class="rp-place"/g)).toHaveLength(8);
    // the stepper and the two rooms are real controls
    expect(html.match(/<button type="button" class="rp-step-btn"/g)).toHaveLength(2);
    expect(html.match(/<input type="radio" name="rp-room"/g)).toHaveLength(2);
  });

  it('keeps the four steps and the mailto built from the choice', () => {
    expect(t).toContain('Four steps, by email.');
    expect(t).toContain('Write to bord@rebarochrutabaga.se with a date');
    expect(t).toContain('We answer within two working days');
    expect(t).toContain('A deposit of 500 kronor a guest confirms it');
    expect(t).toContain('Ten days before, we ask for the final number');
    expect(t).toContain('Tell us the date. We will lay the table.');
    expect(html).toMatch(/href="mailto:bord@rebarochrutabaga\.se\?subject=Private%20dining%3A%20The%20pattern%20shop%2C%208%20guests&amp;body=/);
    expect(t).toContain('Write to the house');
  });
});

describe('the maximalist private dining page gains', () => {
  it('a menu card printed for the party', () => {
    const card = menuCard(8);
    expect(card.plates).toBe(72);
    expect(card.pours).toBe(64);
    expect(card.rounds).toBe(2);
    expect(t).toContain('Printed for 8 at The pattern shop');
    for (const c of COURSES) expect(html).toContain(`<span class="rpd-card-no" aria-hidden="true">${c.no}</span>`);
    expect(html).toContain('data-guests="8"');
    expect(t).toContain('so each course reaches all 8 places in 2 trips');
  });

  it('a seating note, what the deposit covers, a toast and the customs', () => {
    expect(html).toContain('data-seating="patterns"');
    expect(t).toContain('How it is seated');
    expect(t).toContain('4 along the bath side, 4 along the template wall');
    expect(t).toContain('What the deposit covers');
    expect(t).toContain('about 34 per cent of the menu');
    for (const s of ['The room', 'The shopping', 'The bill', 'The way back']) expect(t).toContain(s);
    expect(t).toContain('Raise the first glass.');
    for (const s of ['A birthday', 'A wedding', 'A company dinner', 'A farewell']) expect(t).toContain(s);
    expect(html.match(/<input type="radio" name="rpd-occasion"/g)).toHaveLength(4);
    expect(t).toContain('To one more year at the table');
    for (const s of ['Skål', 'The spoon on the glass', 'Välkomsttal', 'Tacktal', 'Helan går', 'Göteborg, 1621', 'The jubilee, 1923']) expect(t).toContain(s);
  });

  it('draws its pictures at a declared size, as WebP, with captions', () => {
    const imgs = html.match(/<img [^>]*>/g)!;
    expect(imgs.length).toBeGreaterThanOrEqual(60);
    for (const img of imgs) {
      expect(img).toMatch(/width="\d+"/);
      expect(img).toMatch(/height="\d+"/);
      expect(img).toMatch(/\.webp/);
    }
    // the lute, salt cellar and nautilus stand captionless beside words, so no caption lies over a word
    expect(html.match(/<figcaption/g)!.length).toBeGreaterThanOrEqual(48);
    expect(t).toContain('A candle flame in normal gravity, and one in microgravity');
  });

  it('hides nothing before scripts, and reads the same right to left', () => {
    expect(html).not.toMatch(/\shidden(=|\s|>)/);
    expect(html).not.toMatch(/style="[^"]*opacity:\s*0[;"]/);
    expect(html).not.toMatch(/visibility:\s*hidden/);
    const rtl = text(renderToString(createElement('div', { dir: 'rtl' }, createElement(PrivateDiningPage))));
    expect(rtl).toContain('The whole hall');
    expect(rtl).toContain('Raise the first glass.');
  });

  it('holds every text pair to 4.5:1 and keeps magenta off text', () => {
    for (const [fg, bg] of PRIVATE_PAIRS) expect(ratio(fg, bg), `${fg} on ${bg}`).toBeGreaterThanOrEqual(4.5);
    expect(PRIVATE_PAIRS.some(([fg, bg]) => fg === PRIVATE.magenta || bg === PRIVATE.magenta)).toBe(false);
  });
});
