// @vitest-environment node
/**
 * The maximalist visit page (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Visit"): a
 * travel-poster wall. It keeps the oversized address, the live sign, the standing hours, the street plan with its
 * marching arrows, the taxi, parking and telephone facts, the four pictogram panels and the closing line. It gains the
 * Västtrafik stops with walking times, the car parks and the congestion tax, the landmarks, tonight's sunset and a
 * note per season. Everything is in server HTML, nothing hidden before scripts.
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
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rebar-rutabaga/visit' } }),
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

const { VisitPage } = await import('../VisitPage');
const { LANDMARKS, PARKING, STOPS, metresFrom, walkMinutes } = await import('@/lib/rebar-rutabaga/visit-way');
const { sunsetOn, seasonSunset } = await import('@/lib/rebar-rutabaga/visit-sun');
const { VISIT_PAIRS } = await import('@/lib/rebar-rutabaga/visit-palette');
const { ratio } = await import('../menu-palette');

const html = renderToString(createElement(VisitPage));
const t = text(html);

describe('the maximalist visit page keeps everything', () => {
  it('keeps the address, the sign, the hours and the head', () => {
    expect(t).toContain('Verkstadsgatan 4');
    expect(t).toContain('417 07 Göteborg, Sverige');
    expect(t).toContain('The door by the weighbridge.');
    expect(t).toContain('lorry scale set into the pavement');
    expect(html).toContain('role="status"');
    expect(t).toContain('The sign');
    expect(t).toContain('Doors open');
    expect(t).toContain('17:15');
    expect(t).toContain('20:30');
    expect(t).toContain('Wednesday to Saturday');
    expect(t).toMatch(/Stockholm \d{1,2}:\d{2}/);
  });

  it('keeps the street plan, its labels and its arrows', () => {
    expect(html).toContain('role="img"');
    expect(html).toContain('Plan of the block');
    for (const s of ['Foundry hall', 'Pattern shop', 'Weighbridge', 'Verkstadsgatan', 'side street', 'You are here']) expect(t).toContain(s);
    expect(html.match(/class="rv-chev"/g)!.length).toBeGreaterThan(20);
    expect(t).toContain('Turn in from the side street');
  });

  it('keeps the facts, the four panels and the closing', () => {
    for (const s of [
      'From Centralstationen',
      'About 14 minutes by taxi',
      'Four spaces on the apron, first come',
      '+46 31 18 14 63',
      'Access',
      'Step-free from the street',
      'What to wear',
      'nineteen degrees',
      'The light',
      'nine per cent and a candle',
      'When we are closed',
      'from 22 December to 7 January',
      'Take a table',
    ]) {
      expect(t).toContain(s);
    }
    expect(html).toContain('aria-label="Doors at quarter past five. The bath is already cold."');
    expect(html).toContain('href="/rebar-rutabaga/reservations"');
  });
});

describe('what the visit page gains', () => {
  it('lists the stops, their lines and the walk from the door', () => {
    expect(t).toContain('Tram, bus and ferry');
    for (const s of STOPS) {
      expect(t).toContain(s.name);
      expect(t).toContain(`${metresFrom(s.at)} m from the door`);
      for (const l of s.lines) expect(t).toMatch(new RegExp(`(Tram|Bus|Ferry) ${l.line}\\b`));
    }
    expect(t).toContain('check Västtrafik');
  });

  it('gives the car parks and the congestion tax', () => {
    expect(t).toContain(`Skeppsbron, a pay car park on the quay, ${metresFrom(PARKING.skeppsbron)} m away.`);
    expect(t).toContain(`Rosenlundsgatan, ${metresFrom(PARKING.rosenlund)} m away.`);
    expect(t).toContain('Congestion tax');
    expect(t).toContain('16 kr from 17:00');
  });

  it('names the landmarks a short walk away', () => {
    for (const l of LANDMARKS) expect(t).toContain(`${metresFrom(l.at)} m, ${walkMinutes(l.at)} min on foot`);
    for (const s of ['Feskekôrka', 'Barken Viking', 'Gustavi domkyrka', 'Göteborgs stadsmuseum', 'Stenpiren']) expect(t).toContain(s);
  });

  it('computes tonight’s sunset and a note for every season', () => {
    expect(t).toContain('Sunset tonight');
    expect(t).toMatch(/The sun is (down|still up) \d+ minutes/);
    for (const s of ['Spring', 'Summer', 'Autumn', 'Winter']) expect(t).toContain(s);
    expect(t).toContain('Now');
    expect(t).toMatch(/Sunset on the June solstice: 2\d:\d\d\./);
  });

  it('pastes its pictures as webp with their size, alt-less and in decorative wrappers', () => {
    const imgs = html.match(/<img [^>]*>/g)!;
    expect(imgs.length).toBeGreaterThanOrEqual(60);
    for (const img of imgs) {
      expect(img).toMatch(/width="\d+"/);
      expect(img).toMatch(/height="\d+"/);
      expect(img).toMatch(/\.webp/);
      expect(img).toContain('alt=""');
    }
    expect(new Set(imgs.map((i) => /src="[^"]*\/([a-z0-9-]+)-\d+\.webp"/.exec(i)?.[1])).size).toBeGreaterThanOrEqual(55);
  });

  it('hides nothing before scripts', () => {
    expect(html).not.toMatch(/\shidden(=|\s|>)/);
    expect(html).not.toMatch(/style="[^"]*opacity:\s*0[;"]/);
    expect(html).not.toMatch(/visibility:\s*hidden/);
  });

  it('renders inside a right-to-left page', () => {
    const rtl = text(renderToString(createElement('div', { dir: 'rtl' }, createElement(VisitPage))));
    expect(rtl).toContain('Verkstadsgatan 4');
    expect(rtl).toContain('Tram, bus and ferry');
  });

  it('holds 4.5:1 for every text pair on its palette', () => {
    for (const [fg, bg] of VISIT_PAIRS) expect(ratio(fg, bg), `${fg} on ${bg}`).toBeGreaterThanOrEqual(4.5);
  });
});

describe('the walk and the sun', () => {
  it('walks from the door at 80 m a minute with a third for corners', () => {
    const [sten, dom, jarn] = STOPS;
    expect([metresFrom(sten!.at), walkMinutes(sten!.at)]).toEqual([160, 3]);
    expect([metresFrom(dom!.at), walkMinutes(dom!.at)]).toEqual([440, 8]);
    expect([metresFrom(jarn!.at), walkMinutes(jarn!.at)]).toEqual([510, 9]);
    expect(sten!.lines.filter((l) => l.mode === 'tram').map((l) => l.line)).toEqual(['1', '11']);
  });

  it('sets the sun within three minutes of the published time', () => {
    // timeanddate.com, Gothenburg: 17 December 2026 sunset 15:24, 21 December 15:26.
    const a = sunsetOn({ y: 2026, m: 12, d: 17 })!;
    expect(Math.abs(a.min - (15 * 60 + 24))).toBeLessThanOrEqual(3);
    expect(a.beforeDoors).toBe(17 * 60 + 15 - a.min);
    const b = sunsetOn({ y: 2026, m: 12, d: 21 })!;
    expect(Math.abs(b.min - (15 * 60 + 26))).toBeLessThanOrEqual(3);
    const june = seasonSunset(2027, 'june-solstice');
    expect(june.day).toEqual({ y: 2027, m: 6, d: 21 });
    expect(june.sunset!.min).toBeGreaterThan(22 * 60);
  });
});
