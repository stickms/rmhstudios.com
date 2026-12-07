// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (_k: string, o?: { defaultValue?: string }) => o?.defaultValue ?? _k }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, children, className }: { to: string; children?: unknown; className?: string }) =>
    createElement('a', { href: to, className }, children as never),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rmh-pmc' } }),
}));

const { MenuOverlay } = await import('../shared');
const { cubicBezier, menuHidden, nextPhase, settlePhase } = await import('../motion/menu-math');

describe('MenuOverlay server HTML', () => {
  it('a closed menu is hidden but fully rendered', () => {
    const html = renderToString(createElement(MenuOverlay, { open: false, onClose: () => {} }));
    expect(html).toMatch(/id="pmc-menu"[^>]*hidden/);
    expect(html).toContain('Capabilities');
    expect(html).toContain('Request a briefing');
    expect(html).not.toContain('<img');
  });
  it('an open menu is visible', () => {
    const html = renderToString(createElement(MenuOverlay, { open: true, onClose: () => {} }));
    expect(html).not.toMatch(/id="pmc-menu"[^>]*hidden/);
    expect(html).toContain('data-phase="open"');
  });
});

describe('menu phases', () => {
  it('opening makes the menu visible at once and animates', () => {
    expect(menuHidden('closed', true)).toBe(false);
    expect(nextPhase('closed', true, false)).toBe('opening');
    expect(settlePhase('opening')).toBe('open');
  });
  it('closing keeps it visible until the animation settles', () => {
    expect(nextPhase('open', false, false)).toBe('closing');
    expect(menuHidden('closing', false)).toBe(false);
    expect(settlePhase('closing')).toBe('closed');
    expect(menuHidden('closed', false)).toBe(true);
  });
  it('reduced motion shows and hides instantly', () => {
    expect(nextPhase('closed', true, true)).toBe('open');
    expect(nextPhase('open', false, true)).toBe('closed');
    expect(nextPhase('opening', false, true)).toBe('closed');
  });
  it('a fast double toggle reverses mid-flight and never strands', () => {
    let p = nextPhase('closed', true, false);
    p = nextPhase(p, false, false);
    expect(p).toBe('closing');
    p = nextPhase(p, true, false);
    expect(p).toBe('opening');
    expect(settlePhase(settlePhase(p))).toBe('open');
    expect(nextPhase('open', true, false)).toBe('open');
    expect(nextPhase('closed', false, false)).toBe('closed');
  });
});

describe('cubicBezier', () => {
  const ease = cubicBezier(0.77, 0, 0.18, 1);
  it('hits its endpoints and is monotonic', () => {
    expect(ease(0)).toBe(0);
    expect(ease(1)).toBe(1);
    let last = 0;
    for (let i = 1; i <= 20; i += 1) {
      const v = ease(i / 20);
      expect(v).toBeGreaterThanOrEqual(last);
      last = v;
    }
  });
  it('starts slow and ends slow', () => {
    expect(ease(0.1)).toBeLessThan(0.1);
    expect(ease(0.9)).toBeGreaterThan(0.9);
  });
});
