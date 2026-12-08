// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: { defaultValue?: string }) => o?.defaultValue ?? _k,
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, params, children, className }: { to: string; params?: Record<string, string>; children?: unknown; className?: string }) =>
    createElement('a', { href: to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? ''), className }, children as never),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rmh-pmc/capabilities' } }),
  notFound: () => new Error('notFound'),
}));
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

const { UMBRELLA_IDS, useUmbrellas } = await import('../capabilities');
const { MEDIA } = await import('../media');
const { CapabilitiesPage } = await import('../CapabilitiesPage');
const { UmbrellaPage } = await import('../UmbrellaPage');

const CATCHPHRASES: Record<string, string> = {
  'special-operations': 'Decisive by design.',
  intelligence: 'Total awareness.',
  influence: 'The truth, finalised.',
  'protective-services': 'Quiet is the outcome.',
  'sovereign-solutions': "Governments change. Our clients don't.",
};

describe('capabilities data', () => {
  it('has exactly the five umbrella ids in brief order', () => {
    expect([...UMBRELLA_IDS]).toEqual([
      'special-operations',
      'intelligence',
      'influence',
      'protective-services',
      'sovereign-solutions',
    ]);
  });

  it('carries the exact catchphrases', () => {
    const umbrellas = useUmbrellas();
    for (const u of umbrellas) expect(u.catchphrase).toBe(CATCHPHRASES[u.id]);
  });

  it('gives every umbrella and capability a real media id and copy', () => {
    for (const u of useUmbrellas()) {
      expect(MEDIA[u.media]).toBeDefined();
      expect(u.capabilities.length).toBeGreaterThanOrEqual(2);
      for (const c of u.capabilities) {
        expect(MEDIA[c.media]).toBeDefined();
        expect(c.body.length).toBeGreaterThan(40);
      }
    }
  });

  it('sets special operations as five distinct units, Blade first', () => {
    const so = useUmbrellas().find((u) => u.id === 'special-operations')!;
    expect(so.capabilities.map((c) => c.name)).toEqual([
      '1st Special Operations Group (Blade)',
      'Lantern Recovery Group',
      'Blackthorn Detachment',
      'Nightjar Aviation Squadron',
      'Undertow Raiding Flotilla',
    ]);
    expect(so.capabilities.map((c) => c.line)).toEqual([
      'Direct Action',
      'Hostage Rescue & Recovery',
      'Counterterrorism',
      'Aviation',
      'Maritime',
    ]);
  });

  it('uses no exclamation marks', () => {
    expect(JSON.stringify(useUmbrellas())).not.toContain('!');
  });

  it('names no specific operation: only the Operations page does', () => {
    expect(JSON.stringify(useUmbrellas())).not.toMatch(/Los Sue(ñ|n)os/);
  });
});

describe('CapabilitiesPage', () => {
  it('links the five umbrellas', () => {
    const html = renderToString(createElement(CapabilitiesPage));
    for (const id of UMBRELLA_IDS) expect(html).toContain(`href="/rmh-pmc/capabilities/${id}"`);
    expect(html).toContain('<img');
    expect(html).not.toMatch(/Los Sue(ñ|n)os/);
  });
});

describe('UmbrellaPage', () => {
  it('renders the catchphrase and every capability in server HTML', () => {
    const html = renderToString(createElement(UmbrellaPage, { id: 'special-operations' }));
    expect(html).toContain('Decisive by design.');
    expect(html).toContain('Undertow Raiding Flotilla');
    expect(html).toContain('Maritime');
    expect(html).toContain('<img');
  });
  it('renders each of the other umbrellas', () => {
    for (const id of UMBRELLA_IDS) {
      const html = renderToString(createElement(UmbrellaPage, { id }));
      expect(html).toContain(CATCHPHRASES[id]!.replace("'", '&#x27;'));
      expect(html).not.toMatch(/Los Sue(ñ|n)os/);
    }
  });
});
