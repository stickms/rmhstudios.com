// @vitest-environment node
/**
 * The maximalist kitchen (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Kitchen"): a market
 * bazaar crossed with a Dutch still life and a railway signal box. It keeps the ticket rail with the seating clipped
 * across, one docket per course (when it leaves the pass, its size, what is in the glass), the prep sheet, the
 * stations, the suppliers and the printed map slip. It gains a live "on the pass now" marker on every docket, a house
 * story and a crow-flies distance per supplier, a tool drawing and note per station, and a caption on every picture.
 * Everything is in server HTML, nothing hidden before scripts.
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
  Link: ({ to, params, children, className }: { to: string; params?: Record<string, string>; children?: unknown; className?: string }) =>
    createElement('a', { href: to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? ''), className }, children as never),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rebar-rutabaga/kitchen' } }),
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

const { KitchenPage, LEAVES_PASS_MIN: PAGE_LEAVES, SEATING_MIN: PAGE_SEATING } = await import('../KitchenPage');
const { COURSES } = await import('@/lib/rebar-rutabaga/menu');
const { PRODUCERS } = await import('@/lib/rebar-rutabaga/producers');
const { COURSE_FIELD, HOUSE, greatCircleKm } = await import('@/lib/rebar-rutabaga/course-field');
const { LEAVES_PASS_MIN, PLATING_MIN, SUPPLIER_PLACES, crowKm, nextDocket, passBoard } = await import('@/lib/rebar-rutabaga/kitchen-pass');
const { KITCHEN_PAIRS } = await import('@/lib/rebar-rutabaga/kitchen-palette');
const { ratio } = await import('../menu-palette');

const html = renderToString(createElement(KitchenPage));
const t = text(html);

describe('the maximalist kitchen keeps everything', () => {
  it('keeps the head, the service, the dockets and the closing', () => {
    for (const s of [
      'The kitchen',
      'Chemistry, timed to the minute.',
      'Nine courses in two hours and fifty minutes.',
      'Leaves the pass',
      'At the table',
      'The bath is made at three. The doors open at quarter past five.',
      'Take a table',
    ]) {
      expect(t).toContain(s);
    }
    for (const c of COURSES) expect(html).toContain(`href="/rebar-rutabaga/menu/${c.id}"`);
    expect(html).toContain('href="/rebar-rutabaga/reservations"');
    // one docket per course: number, time leaving the pass, size, glass
    expect(html.match(/data-docket=/g)).toHaveLength(COURSES.length);
    for (const s of ['No. 1', 'No. 9', '0:12', '2:38', '2 mm', '38 mm', 'None. It would be in the way.', 'Savagnin, Jura 2018', 'Coffee, Kaffeverket']) {
      expect(t).toContain(s);
    }
    for (const s of ['Courses 1 to 3', 'Courses 4 to 6', 'Courses 7 to 9']) expect(html).toContain(s);
  });

  it('keeps the prep sheet, the stations, the suppliers and the map slip', () => {
    for (const s of [
      'Six ways to give a liquid a skin.',
      'Reverse spherification',
      'Nine cooks for twenty-two guests.',
      'Who cooks, and what they own',
      'Garde-manger',
      'Eleven suppliers, and how far each one travels.',
      'Birch sap',
      'A Sámi herding family near Sarek',
      '1100 km',
      'Map slip',
      'Centred on Verkstadsgatan',
      'Radius is distance, drawn linear',
    ]) {
      expect(t).toContain(s);
    }
    expect(html).toContain('<table');
    expect(html).toContain('role="img"');
  });
});

describe('what the kitchen gains', () => {
  it('marks every docket with its place on the pass, for the render time', () => {
    expect(html.match(/data-pass="(pass|gone|due|later)"/g)).toHaveLength(COURSES.length);
    expect(t).toContain('Stockholm time');
  });

  it('tells a house story and a crow-flies distance for every supplier', () => {
    expect(html.match(/data-story=/g)).toHaveLength(PRODUCERS.length);
    expect(t).toContain('House story');
    expect(t).toContain('As the crow flies');
    for (const p of PRODUCERS) expect(t).toContain(`${crowKm(p.id)} km`);
    expect(t).toContain('Roasted Mondays. The roaster delivers by bicycle');
  });

  it('draws a tool and writes a note for every station', () => {
    expect(html.match(/data-tool=/g)).toHaveLength(6);
    for (const s of ['Call bell', 'Cook’s knife', 'Slotted spoon', 'Oyster knife', 'Balloon whisk', 'Docket spike']) expect(t).toContain(s);
  });

  it('captions its pictures with what they are', () => {
    for (const s of [
      'Willem Claesz Heda',
      'Abraham van Beyeren',
      'Adriaen Coorte, Still Life with Asparagus, 1697',
      'Pieter Claesz, Still Life with a Turkey Pie, 1627',
      'Bergen Canning Co.',
      'Munkedal',
      'Bohus Line',
      'Feskekôrka',
      'about 2028 BCE',
    ]) {
      expect(t).toContain(s);
    }
    const imgs = html.match(/<img [^>]*>/g)!;
    expect(imgs.length).toBeGreaterThanOrEqual(15);
    for (const img of imgs) {
      expect(img).toMatch(/width="\d+"/);
      expect(img).toMatch(/height="\d+"/);
      expect(img).toMatch(/\.webp/);
    }
  });

  // second pass (owner, 2026-12-17): "way more assets", "never a wall of text"
  it('lays three layers of pictures, each one a decoration under the words', () => {
    const files = new Set([...html.matchAll(/\/collage\/kitchen\/([a-z0-9-]+)-\d+\.webp/g)].map((m) => m[1]));
    expect(files.size).toBeGreaterThanOrEqual(55);
    expect(html.match(/class="rk-ground /g)!.length).toBeGreaterThanOrEqual(20);
    expect(html.match(/class="rk-cut /g)!.length).toBeGreaterThanOrEqual(8);
    for (const img of html.match(/<img [^>]*>/g)!) expect(img).toContain('alt=""');
  });

  it('breaks every passage into blocks of 45 words or fewer', () => {
    // as scripts/rr-density.cjs counts: a block is the nearest p, li, dd, blockquote, figcaption or td around some
    // words, and its count is every word inside it (a block that only holds other blocks is not one)
    const nested = /<(p|li|dd|blockquote|figcaption|td)[\s>][\s\S]*?<\/\1>/g;
    let blocks = 0;
    for (const m of html.matchAll(/<(p|li|dd|blockquote|figcaption|td)[\s>][\s\S]*?<\/\1>/g)) {
      const own = m[0].slice(m[0].indexOf('>') + 1).replace(nested, ' ');
      if (!text(own).trim()) continue;
      blocks++;
      const words = text(m[0]).trim().split(/\s+/).filter(Boolean);
      expect(words.length, words.slice(0, 8).join(' ')).toBeLessThanOrEqual(45);
    }
    expect(blocks).toBeGreaterThan(100);
  });

  it('hides nothing before scripts', () => {
    expect(html).not.toMatch(/\shidden(=|\s|>)/);
    expect(html).not.toContain('data-armed');
    expect(html).not.toMatch(/style="[^"]*opacity:\s*0[;"]/);
    expect(html).not.toMatch(/visibility:\s*hidden/);
  });

  it('renders inside a right-to-left page', () => {
    const rtl = text(renderToString(createElement('div', { dir: 'rtl' }, createElement(KitchenPage))));
    expect(rtl).toContain('Nine cooks for twenty-two guests.');
  });

  it('holds 4.5:1 for every text pair on its palette', () => {
    for (const [fg, bg] of KITCHEN_PAIRS) expect(ratio(fg, bg), `${fg} on ${bg}`).toBeGreaterThanOrEqual(4.5);
  });
});

describe('passBoard', () => {
  // December is CET, UTC+1: 17:10Z is 18:10 in Stockholm.
  it('puts course three on the pass at 18:10 on a Thursday', () => {
    const b = passBoard(new Date('2026-12-17T17:10:00Z'));
    expect(b.live).toBe(true);
    expect(b.seating).toBe(0);
    expect(b.onPass).toBe(2);
    expect(b.dockets[0]).toEqual({ kind: 'gone', left: 17 * 60 + 42, ago: 28 });
    expect(b.dockets[2]).toEqual({ kind: 'pass', leaves: 17 * 60 + 30 + 41 });
    expect(b.dockets[3]).toEqual({ kind: 'due', leaves: 17 * 60 + 30 + 62, inMin: 22 });
    expect(nextDocket(b)).toBe(2);
  });

  it('is plating only in the last minutes before a docket leaves', () => {
    const b = passBoard(new Date('2026-12-17T16:57:00Z')); // 17:57, course two leaves 17:54, three at 18:11
    expect(b.onPass).toBeNull();
    expect(b.dockets.filter((d) => d.kind === 'pass')).toHaveLength(0);
    expect(PLATING_MIN).toBe(4);
  });

  it('waits for the first seating in the afternoon, and for the second between them', () => {
    const afternoon = passBoard(new Date('2026-12-17T13:00:00Z'));
    expect(afternoon.live).toBe(false);
    expect(afternoon.today).toBe(true);
    expect(afternoon.dockets[0]).toMatchObject({ kind: 'later', leaves: 17 * 60 + 42, today: true, seating: 0 });
    const between = passBoard(new Date('2026-12-17T19:30:00Z')); // 20:30
    expect(between.seating).toBe(1);
    expect(between.dockets[0]).toMatchObject({ kind: 'later', leaves: 20 * 60 + 57, today: true, seating: 1 });
    const second = passBoard(new Date('2026-12-17T21:30:00Z')); // 22:30, 105 min into the second seating
    expect(second.live).toBe(true);
    expect(second.dockets.slice(0, 6).every((d) => d.kind === 'gone')).toBe(true);
  });

  it('rolls over to the next service day after the second seating and through closures', () => {
    const late = passBoard(new Date('2026-12-17T22:40:00Z')); // 23:40 Thursday
    expect(late.day).toEqual({ y: 2026, m: 12, d: 18 });
    expect(late.today).toBe(false);
    // Sunday 20 December: shut Sunday and Monday, then the winter closure from the 22nd to 7 January.
    const sunday = passBoard(new Date('2026-12-20T11:00:00Z'));
    expect(sunday.day).toEqual({ y: 2027, m: 1, d: 8 });
    expect(sunday.dockets[8]).toMatchObject({ kind: 'later', leaves: 17 * 60 + 30 + 158, today: false });
  });

  it('keeps the page and the lib on one running order', () => {
    expect(PAGE_LEAVES).toBe(LEAVES_PASS_MIN);
    expect(PAGE_SEATING).toBe(170);
  });
});

describe('crowKm', () => {
  it('is never more than the road distance', () => {
    for (const p of PRODUCERS) expect(crowKm(p.id), p.id).toBeLessThanOrEqual(p.km);
  });

  it('uses the course pages’ points where a course names the same producer', () => {
    for (const f of Object.values(COURSE_FIELD)) {
      if (f.producer === 'beer') continue; // the gravel's point is the house itself, not the brewery
      expect(SUPPLIER_PLACES[f.producer].lat).toBe(f.from.lat);
      expect(SUPPLIER_PLACES[f.producer].lon).toBe(f.from.lon);
    }
  });

  it('measures Alingsås and Mellerud on the haversine', () => {
    expect(crowKm('birch')).toBe(Math.round(greatCircleKm(HOUSE, { lat: 57.9303, lon: 12.5334 })));
    expect(crowKm('lingon')).toBeGreaterThan(100);
    expect(crowKm('lingon')).toBeLessThan(130);
  });
});
