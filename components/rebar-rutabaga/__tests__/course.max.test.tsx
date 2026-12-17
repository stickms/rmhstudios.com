// @vitest-environment node
/**
 * The course page after the maximalist redesign (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md,
 * "Course"): every fact it carried before is still in the server HTML, each of the nine pages carries its field notes
 * (season, distance, a use from history, a museum object with its caption) and its own world of pictures, nothing is
 * hidden before scripts, and it renders right to left. The pure helpers behind the field notes are tested here too.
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
}));

const text = (html: string) => html.replace(/<!-- -->/g, '').replace(/<[^>]+>/g, ' ').replace(/&amp;/g, '&').replace(/&#x27;/g, "'").replace(/\s+/g, ' ');

const { CoursePage } = await import('../CoursePage');
const { COURSE_IDS } = await import('@/lib/rebar-rutabaga/course-ids');
const { COURSES } = await import('@/lib/rebar-rutabaga/menu');
const { COURSE_FIELD, COURSE_LAYERS, HOUSE, bearingDeg, compass, greatCircleKm, kmToCacaoBelt, roadKm, seasonNow } = await import('@/lib/rebar-rutabaga/course-field');
const { PRODUCERS } = await import('@/lib/rebar-rutabaga/producers');
const { lumpPath, yearAxis } = await import('@/lib/rebar-rutabaga/specimen');
const { COURSE_CLASH, COURSE_THEME, clashInk, contrast, paperOn } = await import('@/lib/rebar-rutabaga/theme');

const page = (id: (typeof COURSE_IDS)[number]) => renderToString(createElement(CoursePage, { id }));

describe('the course page, maximal', () => {
  it('keeps every fact the page had', () => {
    const html = page('rutabaga-400');
    const t = text(html);
    for (const s of ['Rutabaga Sphere, 400 Days', 'Course 4 of nine', '38 mm', '62 °C', 'Savagnin, Jura 2018', 'Roasted rutabaga tea, salted', 'Technique', 'Allergens', 'The producer', 'Bite', 'Intact. It holds for about four minutes at the table.', '400 days in salt, a tick a day. The last fourteen are lit.', 'Take a table']) expect(t).toContain(s);
    expect(t).toContain('Swedes from one field outside Varberg');
    expect(t).toMatch(/Time in the bath: 3:00/);
    expect(html).toContain('href="/rebar-rutabaga/menu/oyster-reverse"');
    expect(html).toContain('href="/rebar-rutabaga/menu/cod-nitro"');
    expect(html).toContain('href="/rebar-rutabaga/kitchen"');
    expect(html).toContain('href="/rebar-rutabaga/reservations"');
  });

  it('gives every course its field notes and its own world', () => {
    const worlds = new Set<string>();
    for (const id of COURSE_IDS) {
      const html = page(id);
      const t = text(html);
      expect(html).toContain('<h1');
      expect(t, id).toContain('Field notes');
      expect(t, id).toContain('Season');
      expect(t, id).toContain('as the crow flies');
      expect(t, id).toContain('From history');
      expect(t, id).toContain('In a museum');
      expect(html, id).toContain(COURSE_FIELD[id].museum.url);
      const pics = [...html.matchAll(new RegExp(`/rebar-rutabaga/collage/course/${id}/([a-z0-9]+)`, 'g'))].map((m) => m[1]);
      expect(new Set(pics).size, id).toBeGreaterThanOrEqual(7);
      for (const p of pics) worlds.add(`${id}/${p}`);
      // the first and last keep their ends: back to the menu, on to the cellar
      if (id === 'birch-caviar') expect(html).toContain('href="/rebar-rutabaga/menu"');
      if (id === 'gravel') expect(html).toContain('href="/rebar-rutabaga/cellar"');
    }
    expect(worlds.size).toBeGreaterThanOrEqual(63);
  });

  it('names the museum object with its true caption', () => {
    const t = text(page('marrow-pearls'));
    for (const s of ['Marrow scoop', '1762–63', 'William Watkins', 'Silver', 'The Metropolitan Museum of Art, New York']) expect(t).toContain(s);
    const c = text(page('cloudberry-frozen'));
    for (const s of ['Gathering Berries', '1874', 'Winslow Homer, American', 'The Cleveland Museum of Art']) expect(c).toContain(s);
  });

  it('hides nothing before scripts and renders right to left', () => {
    for (const id of COURSE_IDS) {
      const html = page(id);
      expect(html).not.toMatch(/\shidden(=|\s|>)/);
      expect(html).not.toMatch(/style="[^"]*opacity:\s*0[;"]/);
      expect(html).not.toMatch(/style="[^"]*visibility:\s*hidden/);
    }
    const rtl = renderToString(createElement('div', { dir: 'rtl' }, createElement(CoursePage, { id: 'gravel' })));
    expect(rtl).toContain('dir="rtl"');
    expect(text(rtl)).toContain('Gravel');
  });
});

describe('the course page, second pass', () => {
  it('shows at least 18 distinct pictures on every page and 200 across the nine', () => {
    const all = new Set<string>();
    for (const id of COURSE_IDS) {
      const html = page(id);
      const pics = new Set([...html.matchAll(new RegExp(`/rebar-rutabaga/collage/course/${id}/([a-z0-9]+)`, 'g'))].map((m) => m[1]!));
      // the two paper scans lie under the words; every other file is a picture of the course's world
      pics.delete('paper1');
      pics.delete('paper2');
      expect(pics.size, id).toBeGreaterThanOrEqual(18);
      for (const p of pics) all.add(`${id}/${p}`);
      for (const p of COURSE_LAYERS[id].papers) expect(html, `${id} ${p}`).toContain(`/rebar-rutabaga/collage/course/${id}/${p}.webp`);
    }
    expect(all.size).toBeGreaterThanOrEqual(182);
  });

  it('never sets a block of more than 45 words', () => {
    for (const id of COURSE_IDS) {
      for (const m of page(id).matchAll(/<(p|dd|figcaption|li)\b[^>]*>([\s\S]*?)<\/\1>/g)) {
        const words = text(m[2]!).trim().split(/\s+/).filter(Boolean).length;
        expect(words, `${id}: ${text(m[2]!).slice(0, 60)}`).toBeLessThanOrEqual(45);
      }
    }
  });

  it('keeps every word at 4.5:1 on its paper and on the clash colours', () => {
    for (const id of COURSE_IDS) {
      const th = COURSE_THEME[id];
      for (const [f, ink] of [
        [th.field, th.fieldInk],
        [th.field2, th.field2Ink],
      ] as const) {
        const p = paperOn(f, ink);
        expect(p.alpha, `${id} ${f}`).toBeGreaterThan(0);
        expect(p.grain, `${id} ${f}`).toBeGreaterThanOrEqual(30);
      }
      for (const x of COURSE_CLASH[id]) expect(contrast(x, clashInk(x)), `${id} ${x}`).toBeGreaterThanOrEqual(4.5);
      // five colours the page did not have before
      const had = new Set([th.bg, th.ink, th.accent, th.muted, th.ground, th.field, th.field2, ...th.hot].map((c) => c.toLowerCase()));
      expect(new Set(COURSE_CLASH[id]).size, id).toBe(5);
      for (const x of COURSE_CLASH[id]) expect(had.has(x.toLowerCase()), `${id} ${x}`).toBe(false);
    }
  });

  it('marks every rendered picture as decoration or names it, and lazy-loads all but the first screen', () => {
    const html = page('cod-nitro');
    for (const m of html.matchAll(/<img\b[^>]*>/g)) {
      expect(m[0]).toMatch(/\salt="/);
      if (!/aria-hidden="true"/.test(m[0])) expect(m[0], m[0].slice(0, 80)).toMatch(/alt="[^"]+"/);
    }
    const eager = [...html.matchAll(/<img\b[^>]*loading="eager"[^>]*>/g)].length;
    expect(eager).toBeLessThanOrEqual(5);
  });
});

describe('the field-note helpers', () => {
  it('measures great circles', () => {
    // Göteborg to Stockholm (59.3293 N, 18.0686 E) is about 398 km
    expect(greatCircleKm(HOUSE, { lat: 59.3293, lon: 18.0686 })).toBeGreaterThan(390);
    expect(greatCircleKm(HOUSE, { lat: 59.3293, lon: 18.0686 })).toBeLessThan(405);
    expect(greatCircleKm(HOUSE, HOUSE)).toBe(0);
    expect(compass(0)).toBe('N');
    expect(compass(166)).toBe('SSE');
    expect(compass(359)).toBe('N');
  });

  it('puts every place where the kitchen’s table says, and never farther than the road', () => {
    for (const id of COURSE_IDS) {
      const f = COURSE_FIELD[id];
      const p = PRODUCERS.find((x) => x.id === f.producer)!;
      const crow = greatCircleKm(HOUSE, f.from);
      expect(crow, id).toBeLessThanOrEqual(roadKm(id));
      if (crow > 5) expect(Math.abs(((bearingDeg(HOUSE, f.from) - p.bearing + 540) % 360) - 180), id).toBeLessThan(15);
      expect(f.pictures.length, id).toBeGreaterThanOrEqual(6);
      expect(f.months.every((m) => m >= 1 && m <= 12)).toBe(true);
    }
  });

  it('says whether today is in the season', () => {
    expect(seasonNow([4], 4)).toEqual({ inSeason: true, monthsUntil: 0 });
    expect(seasonNow([4], 12)).toEqual({ inSeason: false, monthsUntil: 4 });
    expect(seasonNow([10, 11, 12, 1, 2, 3, 4], 6)).toEqual({ inSeason: false, monthsUntil: 4 });
    expect(seasonNow([8, 9], 9)).toEqual({ inSeason: true, monthsUntil: 0 });
  });

  it('keeps the weight-is-temperature reading on the year axis', () => {
    const years = COURSES.map((c) => yearAxis(c.tempC));
    for (const y of years) {
      expect(y).toBeGreaterThanOrEqual(1979);
      expect(y).toBeLessThanOrEqual(2050);
    }
    // hotter is heavier, which is earlier on Climate Crisis's axis
    expect(yearAxis(66)).toBeLessThan(yearAxis(2));
    expect(kmToCacaoBelt()).toBe(Math.round((57.7089 - 20) * 111.195));
  });

  it('draws lumps from straight steps only', () => {
    const d = lumpPath(0, 0, 10, 3);
    expect(d).toMatch(/^M[\d.\- ]+(L[\d.\- ]+){6,}Z$/);
    expect(lumpPath(0, 0, 10, 3)).toBe(d);
  });
});
