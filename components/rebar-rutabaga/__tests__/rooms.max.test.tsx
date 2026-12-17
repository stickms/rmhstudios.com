// @vitest-environment node
/**
 * The maximalist rooms (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Rooms"): an atlas of
 * the sky and the earth. It keeps the 1:100 plan, the title block, the scale bar, the live coordinate readout, the room
 * buttons, the four rooms' words and the materials schedule as a table. It gains, per room, a constellation and why,
 * its brightest star's highest climb, its acoustics, its seats, its light at seven tonight and a history line, and a
 * band on the sun at seven. Everything is in server HTML, nothing hidden before scripts.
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
  Link: ({
    to,
    params,
    children,
    className,
  }: {
    to: string;
    params?: Record<string, string>;
    children?: unknown;
    className?: string;
  }) =>
    createElement(
      'a',
      { href: to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? ''), className },
      children as never,
    ),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: '/rebar-rutabaga/rooms' } }),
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

const { RoomsPage, ROOMS_PAIRS, ROOMS_PAPER_PAIRS, ROOMS_PAPER_MIN } = await import('../RoomsPage');
const { ratio } = await import('../menu-palette');
const { sevenPmAt } = await import('@/lib/rebar-rutabaga/rooms-sky');

const html = renderToString(createElement(RoomsPage));
const t = text(html);

describe('the maximalist rooms keep everything', () => {
  it('keeps the head, the four rooms and their words', () => {
    for (const s of [
      'The rooms',
      'Four rooms, one candle each.',
      'A weighbridge, a hall, a bath and a pattern shop',
      'The weighbridge',
      'The foundry hall',
      'The bath',
      'The pattern shop',
      'You come in where the lorries did',
      'Thirty-one metres by fourteen',
      'Along the north wall, behind glass',
      'The room where the foundry kept its bending templates',
      '15 minutes',
      'Step-free from the street',
      '22 covers',
      '31 × 14 m',
      '4 °C',
      'In view of every chair',
      'Up to 10 guests',
      'Private',
      'Room 1 of four',
      'Room 4 of four',
    ]) {
      expect(t).toContain(s);
    }
    // one button per room, each a toggle
    expect(html.match(/aria-pressed="false"/g)).toHaveLength(4);
  });

  it('keeps the plan, the title block, the scale bar and the readout', () => {
    expect(html).toContain('Plan of the building at 1:100');
    expect(html).toContain('viewBox="-9.000 -3.000 50.400 20.000"');
    for (const s of [
      'Platform scale, 20 t',
      'Calcium bath, 4 °C, behind glass',
      'Pass, 4.8 m',
      '212 templates on the walls',
      '10 m',
      'Sheet',
      'A-01 · Ground floor · 1:100',
      'Hall as built; other rooms indicative',
      'Pointer',
      'x — y —',
      'Drag the plan to move it. The bar is ten metres.',
    ]) {
      expect(t).toContain(s);
    }
    expect(html).toContain('ro-scalebar');
  });

  it('keeps the materials schedule as a real table, and the closing links', () => {
    expect(html).toContain('<table');
    expect(html).toContain('<caption');
    expect(html.match(/<th scope="row"/g)).toHaveLength(9);
    for (const s of [
      'Materials schedule — foundry hall, rev. C',
      'The room, scheduled.',
      'Crane rail',
      'M-01',
      'M-09',
      'Board-formed concrete',
    ]) {
      expect(t).toContain(s);
    }
    expect(t).toContain('The pattern shop seats ten.');
    expect(html).toContain('href="/rebar-rutabaga/private-dining"');
    expect(html).toContain('href="/rebar-rutabaga/reservations"');
  });
});

describe('what the rooms gain', () => {
  it('gives every room a constellation, a star, acoustics, seats, light at seven and a history', () => {
    for (const label of ['Constellation', 'Its brightest star', 'Acoustics', 'Seats', 'At seven tonight', 'History']) {
      expect(html.match(new RegExp(`<dt>${label}</dt>`, 'g')), label).toHaveLength(4);
    }
    for (const s of [
      'Libra',
      'Fornax',
      'Aquarius',
      'Norma',
      'Lacaille first called it the chemical furnace',
      'the set square and rule',
    ]) {
      expect(t).toContain(s);
    }
    // highest climbs over Göteborg, from the declinations (90 - |57.71 - dec|)
    expect(t).toContain('β Librae (Zubeneschamali) climbs at most 22.9° over Göteborg.');
    expect(t).toContain('α Fornacis (Dalim) climbs at most 3.3° over Göteborg.');
    expect(t).toContain('β Aquarii (Sadalsuud) climbs at most 26.7° over Göteborg.');
    expect(t).toContain('γ² Normae stays 17.9° below Göteborg’s horizon at its highest. It never rises here.');
    // seats agree with dining.ts and plan.ts
    expect(t).toContain('22 chairs at 6 steel tables, seating 4, 4, 3, 4, 4, and 3.');
    expect(t).toContain('One 5.4 m steel table for 6 to 10 guests.');
    expect(t).toContain('No seats. It is in view of every chair in the hall.');
    expect(t).toContain('Wool felt hangs in the roof trusses');
    expect(t).toContain('When the last cage left in 1998 the templates stayed');
  });

  it('states the sun at seven for the render date, with its method', () => {
    const s = sevenPmAt(new Date());
    const deg = Math.abs(s.alt).toFixed(1);
    expect(t).toContain(`Today at 19:00 the sun is ${deg}° ${s.alt < 0 ? 'below' : 'above'} the horizon`);
    expect(t).toContain(
      `At 19:00 on 21 June it stands ${s.june.toFixed(1)}° above the horizon; on 21 December, ${Math.abs(s.december).toFixed(1)}° below.`,
    );
    expect(t).toContain('NOAA’s solar position equations');
    expect(html).toContain('The sun’s height at 19:00 over Göteborg');
  });

  it('collides at least fifteen pictures, every one sized and in WebP', () => {
    const imgs = html.match(/<img [^>]*>/g)!;
    expect(imgs.length).toBeGreaterThanOrEqual(15);
    for (const img of imgs) {
      expect(img).toMatch(/width="\d+"/);
      expect(img).toMatch(/height="\d+"/);
      expect(img).toMatch(/\.webp/);
      expect(img).toContain('alt=""');
    }
    expect(t).toContain('Historic American Buildings Survey');
  });

  it('hides nothing before scripts', () => {
    expect(html).not.toMatch(/\shidden(=|\s|>)/);
    expect(html).not.toContain('data-armed');
    expect(html).not.toMatch(/style="[^"]*opacity:\s*0[;"]/);
    expect(html).not.toMatch(/visibility:\s*hidden/);
  });

  it('renders inside a right-to-left page', () => {
    const rtl = text(renderToString(createElement('div', { dir: 'rtl' }, createElement(RoomsPage))));
    expect(rtl).toContain('Four rooms, one candle each.');
    expect(rtl).toContain('Crane rail');
  });

  it('holds 4.5:1 for every text pair on its palette', () => {
    for (const [fg, bg] of ROOMS_PAIRS) expect(ratio(fg, bg), `${fg} on ${bg}`).toBeGreaterThanOrEqual(4.5);
  });

  it('holds 4.5:1 where a paper scan under the words is darkest', () => {
    const darken = (hex: string) =>
      '#' +
      [1, 3, 5]
        .map((i) =>
          Math.round((parseInt(hex.slice(i, i + 2), 16) * ROOMS_PAPER_MIN) / 255)
            .toString(16)
            .padStart(2, '0'),
        )
        .join('');
    for (const [fg, bg] of ROOMS_PAPER_PAIRS)
      expect(ratio(fg, darken(bg)), `${fg} on ${bg} x paper`).toBeGreaterThanOrEqual(4.5);
  });

  it('meets the second-pass bar: many pictures, many treatments of the words, no block over 45 words', () => {
    const imgs = html.match(/<img [^>]*>/g)!;
    expect(new Set(imgs.map((i) => /src="([^"]+)"/.exec(i)![1])).size).toBeGreaterThanOrEqual(60);
    for (const cls of [
      'ro-ticker',
      'ro-curve',
      'ro-vert',
      'ro-stamp',
      'ro-ransom',
      'ro-balloon',
      'ro-fill',
      'ro-numeral',
      'ro-tag',
      'ro-price',
      'ro-index',
      'ro-note',
      'ro-float',
      'ro-frag',
    ]) {
      expect(html, cls).toContain(cls);
    }
    for (const block of html.match(/<(p|dd|h\d)(?=[\s>])[^>]*>[\s\S]*?<\/\1>/g)!) {
      if (block.includes('ro-ticker-run')) continue; // the decorative crawl, aria-hidden, repeats the star names
      expect(text(block).trim().split(/\s+/).length, text(block).slice(0, 60)).toBeLessThanOrEqual(45);
    }
  });
});
