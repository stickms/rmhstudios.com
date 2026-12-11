// @vitest-environment node
/**
 * The clinic walk: every room link opens a real Deeplink address, room ids are unique, the page renders its eight
 * headings with the whole text readable, and the scheme's text pairs hold 4.5:1 at the worst point under the wash.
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
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/deeplink' } }),
}));

const { ClinicPage } = await import('../clinic/ClinicPage');
const { CLINIC_ROOMS, FORM, roomOfPath } = await import('../clinic/rooms');
const { CAPABILITY_IDS, DEEPLINK_PAGES, REGION_IDS } = await import('@/lib/deeplink/site');

const addresses = new Set<string>([
  '/deeplink',
  ...DEEPLINK_PAGES.map((p) => `/deeplink/${p}`),
  ...CAPABILITY_IDS.map((c) => `/deeplink/capabilities/${c}`),
  ...REGION_IDS.map((r) => `/deeplink/atlas/${r}`),
]);

describe('the clinic rooms', () => {
  it('has eight rooms with unique ids and unique forms', () => {
    expect(CLINIC_ROOMS).toHaveLength(8);
    expect(new Set(CLINIC_ROOMS.map((r) => r.id)).size).toBe(8);
    expect(new Set(CLINIC_ROOMS.map((r) => r.form)).size).toBe(8);
    expect(CLINIC_ROOMS[1]!.form).toBe(FORM.chip);
    expect(CLINIC_ROOMS[4]!.form).toBe(FORM.spine);
  });
  it('puts the words on the side opposite the form: right form, left words first, then alternating', () => {
    CLINIC_ROOMS.forEach((r, i) => expect(r.words).toBe(i % 2 === 0 ? 'start' : 'end'));
  });
  it('opens only real Deeplink addresses, each room with at least one link', () => {
    for (const r of CLINIC_ROOMS) {
      expect(r.links.length, r.id).toBeGreaterThan(0);
      for (const to of r.links) expect(addresses.has(to), `${r.id}: ${to}`).toBe(true);
    }
  });
});

describe('the clinic page', () => {
  const html = renderToString(createElement(ClinicPage));
  const text = (s: string) => s.replace(/<!-- -->/g, '').replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ');

  it('renders eight headings, one of them the h1, each named in full', () => {
    expect(html.match(/<h1[ >]/g)).toHaveLength(1);
    expect(html.match(/<h2[ >]/g)).toHaveLength(7);
    const labels = [...html.matchAll(/<h[12][^>]*aria-label="([^"]+)"/g)].map((m) => m[1]);
    expect(labels).toEqual([
      'Cyberware for sight, thought and strength.',
      'The co-scientist, a research partner on a chip.',
      'Diagnostics that map your nervous system.',
      'Optics that see past human range.',
      'Neural links that read intent directly.',
      'Limbs and blades machined in house.',
      'A biomonitor in every system.',
      'Firmware that keeps every implant tuned.',
    ]);
    for (const label of labels) expect(label!.split(' ').length, label).toBeLessThanOrEqual(8);
  });
  it('hides the split letters from a screen reader', () => {
    expect(html).toContain('class="dlc-w" aria-hidden="true"');
  });
  it('links every room to its pages and has a rail button per room', () => {
    for (const r of CLINIC_ROOMS) for (const to of r.links) expect(html).toContain(`href="${to}"`);
    expect(html.match(/<button type="button" class="dlc-node"/g)).toHaveLength(8);
    expect(html).toContain('aria-current="step"');
    expect(html).toContain('Room 1 of 8, Lobby');
    expect(text(html)).toContain('00 metres in / Lobby');
  });
  it('carries the Arasaka line with its article', () => {
    expect(text(html)).toContain('steel from the Arasaka Corporation');
  });
});

describe('the clinic scheme contrast', () => {
  const lum = (hex: string) => {
    const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
    return 0.2126 * c[0]! + 0.7152 * c[1]! + 0.0722 * c[2]!;
  };
  const ratio = (a: string, b: string) => {
    const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
    return (hi! + 0.05) / (lo! + 0.05);
  };
  const mix = (top: string, bottom: string, alpha: number) =>
    `#${[1, 3, 5].map((i) => Math.round(parseInt(top.slice(i, i + 2), 16) * alpha + parseInt(bottom.slice(i, i + 2), 16) * (1 - alpha)).toString(16).padStart(2, '0')).join('')}`;
  const css = new URL('../styles/clinic.css', import.meta.url);
  const wash = mix('#ffffff', '#000000', 0.92);
  it.each([
    ['ink', '#0c1116'],
    ['soft', '#46505a'],
    ['acc-ink', '#005f57'],
  ])('%s holds 4.5:1 on the ground and on the words card over black', async (_n, fg) => {
    const { readFileSync } = await import('node:fs');
    expect(readFileSync(css, 'utf8')).toContain(`#${fg.slice(1)}`);
    expect(ratio(fg, '#eef1f3')).toBeGreaterThanOrEqual(4.5);
    expect(ratio(fg, wash)).toBeGreaterThanOrEqual(4.5);
  });
});

describe('the room of a page', () => {
  it('is the room whose words link to it', () => {
    expect(roomOfPath('/deeplink/capabilities/signal-quality').id).toBe('optics');
    expect(roomOfPath('/deeplink/methods/').id).toBe('research');
    expect(roomOfPath('/deeplink/overview').id).toBe('lobby');
  });
  it('is the room of its kind for a page no room names', () => {
    expect(roomOfPath('/deeplink/capabilities/decoder-design').id).toBe('optics');
    expect(roomOfPath('/deeplink/atlas/motor').id).toBe('neural');
    expect(roomOfPath('/deeplink/nowhere').id).toBe('lobby');
  });
  it('gives every address a room', () => {
    for (const a of addresses) expect(roomOfPath(a).id, a).toBeTruthy();
  });
});
