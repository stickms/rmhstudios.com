// @vitest-environment node
/**
 * The maximalist front page (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Home") renders
 * whole in server HTML: everything the page had, and every block it gained (the cousins, the almanac, the rutabaga's
 * history, the footnotes, the catalogue of pictures), with nothing hidden before scripts and in an RTL frame too.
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

const text = (html: string) =>
  html
    .replace(/<!-- -->/g, '')
    .replace(/<[^>]+>/g, ' ')
    .replace(/&amp;/g, '&')
    .replace(/&#x27;/g, "'")
    .replace(/&quot;/g, '"')
    .replace(/\s+/g, ' ');

const { HomePage, PX_PER_MM } = await import('../HomePage');
const { COURSE_IDS } = await import('@/lib/rebar-rutabaga/course-ids');

const html = renderToString(createElement(HomePage));
const words = text(html);

describe('the maximalist home page', () => {
  it('keeps everything the page had', () => {
    expect(words).toContain('Rebar & Rutabaga');
    expect(words).toContain('Göteborg · since 2021');
    expect(words).toContain('Nine courses, every one of them a sphere');
    expect(words).toContain('Two stars');
    expect(words).toContain('Wed – Sat');
    expect(words).toMatch(/SEK\s?1,450|1,450/);
    expect(words).toContain('Reserve a table');
    expect(words).toContain('Read the menu');
    expect(words).toContain('A fabrication hall with an overhead crane, standing in for ours.');
    expect(words).toContain('The hall bent steel for thirty-five years. Now it bends liquids.');
    expect(words).toContain('The Dutch painted their banquets');
    expect(words).toContain('The story of the house');
    expect(words).toContain('Nine spheres, from two millimetres to thirty-eight.');
    expect(words).toContain('Rutabaga Sphere, 400 Days');
    expect(words).toContain('38 mm');
    expect(words).toContain('Poured in');
    expect(words).toContain('days in salt.');
    for (const n of [1, 2, 3, 4]) expect(html).toContain(`id="rp-note-${n}"`);
    expect(words).toContain('Three doors off the hall.');
    expect(words).toContain('Two seatings a night. Twenty-two chairs. The candle is already lit.');
    expect(words).toContain('Take a table');
    expect(html).toContain('hall-1600.webp');
    for (const to of ['menu', 'reservations', 'rooms', 'kitchen', 'cellar', 'house']) expect(html).toContain(`href="/rebar-rutabaga/${to}"`);
    for (const id of COURSE_IDS) expect(html).toContain(`href="/rebar-rutabaga/menu/${id}"`);
    expect(PX_PER_MM).toBe(3.78);
  });

  it('draws the spheres at true size', () => {
    // 38 mm at 3.78 px/mm, 2 mm floored to 8 px
    expect(html).toMatch(/inline-size:143\.64px/);
    expect(html).toMatch(/inline-size:8px/);
  });

  it('pairs every sphere with a cousin and says the ratio', () => {
    for (const body of ['Mimas', 'Pluto', 'Earth', 'Europa', 'Io', 'Titan', 'Enceladus', 'Uranus']) expect(words).toContain(body);
    expect(words).toContain('Both are 1 to 13.');
    expect(words).toContain('Both are 4 to 11.');
    expect(words).toContain('139,822 km');
  });

  it('keeps a margin almanac for the render date', () => {
    expect(words).toContain('The almanac in the margin');
    expect(words).toContain('Tonight');
    expect(words).toMatch(/Open tonight|Closed tonight|Shut for|private dining/);
    expect(words).toContain('Daylight in Göteborg');
    expect(words).toMatch(/\d+ h \d+ min of daylight today/);
    expect(words).toMatch(/per cent lit/);
    expect(words).toMatch(/(Spring|Summer|Autumn|Winter), /);
  });

  it('tells the rutabaga’s history in Sweden', () => {
    expect(words).toContain('Kålrot, in six dates');
    expect(words).toContain('Gaspard Bauhin');
    expect(words).toContain('rotabagge');
    expect(words).toContain('rotmos');
    expect(words).toContain('1781');
    expect(words).toContain('Steckrübenwinter');
  });

  it('footnotes every figure and lists every picture', () => {
    expect(words).toContain('Notes on every figure');
    for (let n = 5; n <= 22; n++) {
      expect(html, `note ${n}`).toContain(`id="rp-note-${n}"`);
      expect(html, `mark ${n}`).toContain(`href="#rp-note-${n}"`);
    }
    expect(words).toContain('The cabinet, item by item');
    expect(words).toContain('Katsushika Hokusai');
    expect(words).toContain('Alfred T. Palmer');
  });

  it('hides nothing before scripts', () => {
    expect(html).not.toMatch(/\shidden(=|\s|>)/);
    expect(html).not.toMatch(/style="[^"]*opacity:\s*0[;"]/);
    expect(html).not.toMatch(/visibility:\s*hidden/);
  });

  it('renders inside an RTL frame', () => {
    const rtl = renderToString(createElement('div', { dir: 'rtl' }, createElement(HomePage)));
    expect(text(rtl)).toContain('Rebar & Rutabaga');
    expect(text(rtl)).toContain('Notes on every figure');
  });
});
