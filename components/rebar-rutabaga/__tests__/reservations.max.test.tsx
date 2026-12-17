// @vitest-environment node
/**
 * The maximalist reservations page (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md,
 * "Reservations"): a carnival ledger. It keeps the open month with its nights, seatings, tally marks and seats left,
 * the working form, the facts of a booking, the five house rules, the email for large parties and a signed-in guest's
 * own tables. It gains each night's moon and Swedish name day, a typed card for today, the season's produce week by
 * week, and the house's reason beside every rule. Everything is in server HTML, nothing hidden before scripts; the
 * filled month is rendered from a mocked book.
 */
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

let lang = 'en';
vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_, k: string) => String(o?.[k] ?? '')),
    i18n: { language: lang },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, children, className }: { to: string; children?: unknown; className?: string }) => createElement('a', { href: to, className }, children as never),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rebar-rutabaga/reservations' } }),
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

const { ReservationsPage } = await import('../ReservationsPage');
const { RESERVATIONS_PAIRS } = await import('@/lib/rebar-rutabaga/reservations-palette');
const { ratio } = await import('../menu-palette');

const html = renderToString(createElement(ReservationsPage));
const t = text(html);

describe('the maximalist reservations page keeps everything', () => {
  it('keeps the head, the book, the facts, the email and the rules', () => {
    for (const s of [
      'Reservations',
      'Take a table.',
      'Bookings open on the first of each month at 09:00 CET, for the month after next.',
      'Per guest · nine courses',
      'Next window opens',
      'Guests',
      'Wednesday – Saturday',
      '17:30 · 20:45',
      '2 h 50 min',
      '+46 31 18 14 63',
      'For more than six, or to take the whole room, write to us:',
      'You do not need an account to book.',
      'Five rules, briefly.',
      'Every stroke is a seat taken.',
    ]) {
      expect(t).toContain(s);
    }
    expect(html).toContain('<select');
    expect(html).toContain('mailto:bord@rebarochrutabaga.se');
    for (const r of ['Allergies', 'Lateness', 'Children', 'Photographs', 'The floor']) expect(t).toContain(r);
  });

  it('gives every rule its reason', () => {
    for (const s of ['The bath is made at three.', 'Nine courses run to the minute', 'The hall was built to roll steel', 'A sphere holds for about four minutes.', 'Course nine is rolled to match']) {
      expect(t).toContain(s);
    }
    expect(html.match(/class="rs-why-note"/g)?.length).toBe(5);
  });

  it('adds today, the almanac of the open month and its produce', () => {
    expect(t).toContain('Name day');
    expect(t).toContain('Moon tonight');
    expect(t).toContain('Moons, names, turnips.');
    expect(t).toMatch(/Week \d+/);
    expect(t).toContain('Kitchen’s pick');
    expect(t).toContain('Name days from the Swedish Academy’s almanac.');
    expect(html).toMatch(/lang="sv"/);
  });
});

describe('the maximalist reservations page holds the bar', () => {
  it('shows sixty or more pictures, each sized and in WebP', () => {
    const imgs = [...html.matchAll(/<img [^>]*>/g)].map((m) => m[0]);
    const names = new Set(imgs.map((i) => /\/reservations\/([a-z0-9-]+)-\d+\.webp/.exec(i)?.[1]));
    expect(names.size).toBeGreaterThanOrEqual(60);
    for (const i of imgs) {
      expect(i).toMatch(/width="\d+"/);
      expect(i).toMatch(/height="\d+"/);
      expect(i).toMatch(/\.webp/);
      expect(i).toContain('alt=""');
    }
  });

  it('hides nothing before scripts', () => {
    expect(html).not.toContain('data-armed');
    expect(html).not.toMatch(/style="[^"]*opacity:\s*0[;"]/);
    expect(html).not.toMatch(/visibility:\s*hidden/);
  });

  it('keeps every block of words under 45', () => {
    const blocks = [...html.matchAll(/<(p|li|dd|figcaption)(?:\s[^>]*)?>([\s\S]*?)<\/\1>/g)]
      // innermost blocks only: a rule's card and its reason are two slips inside one list item
      .filter((m) => !/<(p|li|dd|div|h3|ul|ol)[\s>]/.test(m[2]!))
      .map((m) => text(m[2]!).trim());
    for (const b of blocks) expect(b.split(' ').length, b).toBeLessThanOrEqual(45);
  });

  it('keeps every text pair at 4.5:1 or more', () => {
    for (const [fg, bg] of RESERVATIONS_PAIRS) expect(ratio(fg, bg), `${fg} on ${bg}`).toBeGreaterThanOrEqual(4.5);
  });

  it('renders right to left too', () => {
    lang = 'ar';
    const ar = renderToString(createElement(ReservationsPage));
    lang = 'en';
    expect(ar).toContain('<select');
    expect(ar).toContain('mailto:bord@rebarochrutabaga.se');
  });
});

describe('the marks of a filled night', () => {
  // The nights themselves come from the book after mount (BookingLedger.tsx); the browser check renders a filled month
  // with the request intercepted. Here: the strokes and the moon each night draws.
  it('draws a full seating as four gates and two strokes, by hand, and the moon in straight steps', async () => {
    const { Tally, Moon } = await import('../BookingLedger');
    const tally = renderToString(createElement(Tally, { taken: 22, seed: 3 }));
    const d = [...tally.matchAll(/ d="([^"]+)"/g)].map((m) => m[1]!);
    expect(d).toHaveLength(2);
    // 4 gates x (4 strokes + 1 bar) + 2 loose strokes = 22 marks
    expect(d[1]!.match(/M/g)?.length).toBe(22);
    for (const p of d) expect(p).not.toMatch(/[ACQSTacqst]/);
    const moon = renderToString(createElement(Moon, { iso: '2027-02-20', seed: 4 }));
    expect(moon).not.toMatch(/ d="[^"]*[ACQSTacqst]/);
  });
});
