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
  Link: ({ to, children, className }: { to: string; children?: unknown; className?: string }) =>
    createElement('a', { href: to, className }, children as never),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rmh-pmc' } }),
}));
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

const { ClosingBand, Cta } = await import('../shared');

describe('ClosingBand SSR', () => {
  const html = renderToString(
    <ClosingBand tunnel line="We get the last word." body="Say it plainly.">
      <Cta to="/rmh-pmc/contact">Request a briefing</Cta>
    </ClosingBand>,
  );
  it('is the closing copy as plain text, with the call to action, before any script runs', () => {
    expect(html).toContain('We get the last word.');
    expect(html).toContain('Say it plainly.');
    expect(html).toContain('href="/rmh-pmc/contact"');
    expect(html).toContain('Request a briefing');
  });
  it('has no canvas and is not in its tall live layout', () => {
    expect(html).not.toContain('<canvas');
    expect(html).not.toContain('closing-live');
  });
  it('hides the empty canvas host from assistive technology', () => {
    expect(html).toContain('class="closing-gl" aria-hidden="true"');
  });
});

describe('ClosingBand without the tunnel', () => {
  const html = renderToString(
    <ClosingBand line="We get the last word.">
      <Cta to="/rmh-pmc/contact">Request a briefing</Cta>
    </ClosingBand>,
  );
  it('is a plain band with no canvas host', () => {
    expect(html).toContain('We get the last word.');
    expect(html).toContain('href="/rmh-pmc/contact"');
    expect(html).not.toContain('closing-gl');
  });
});
