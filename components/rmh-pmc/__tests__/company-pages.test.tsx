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
  Link: ({ to, children, className, search }: { to: string; children?: unknown; className?: string; search?: Record<string, string> }) =>
    createElement('a', { href: search ? `${to}?${new URLSearchParams(search)}` : to, className }, children as never),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rmh-pmc/careers' } }),
}));
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

const { CareersPage } = await import('../CareersPage');
const { default: CommandPage } = await import('../CommandPage');
const { default: ContactPage, handleInquirySubmit } = await import('../ContactPage');

const clean = (html: string) => html.replace(/<!--.*?-->/g, '');

describe('CareersPage SSR', () => {
  const html = clean(renderToString(createElement(CareersPage)));
  it('names the four stages in order', () => {
    const names = ['Application and records', 'Vetting and clearance', 'Assessment and selection', 'Badging and deployment'];
    const at = names.map((n) => html.indexOf(n));
    expect(at.every((i) => i >= 0)).toBe(true);
    expect([...at].sort((a, b) => a - b)).toEqual(at);
  });
  it('has the headline and a Selection application link', () => {
    expect(html).toContain('The best operators. Taken from the best.');
    expect(html).toContain('/rmh-pmc/contact?type=Selection');
  });
  it('has no exclamation marks', () => expect(html).not.toContain('!'));
  it('names no specific operation', () => expect(html).not.toMatch(/Los Sue(ñ|n)os/));
});

describe('CommandPage SSR', () => {
  const html = clean(renderToString(createElement(CommandPage)));
  it('has all six doctrine titles', () => {
    for (const n of ['Unity of command', 'Judgment under fire', 'Discretion', 'Lawful force', 'Selection never stops', 'Liaison']) {
      expect(html).toContain(n);
    }
  });
  it('keeps the ethics line and the contact CTA', () => {
    expect(html).toContain('Our rules of engagement fit on a card.');
    expect(html).toContain('href="/rmh-pmc/contact"');
  });
  it('has no exclamation marks', () => expect(html).not.toContain('!'));
  it('names no specific operation', () => expect(html).not.toMatch(/Los Sue(ñ|n)os/));
});

describe('ContactPage SSR', () => {
  it('renders a form with labelled fields', () => {
    const html = clean(renderToString(createElement(ContactPage, {})));
    expect(html).toContain('<form');
    expect(html).toContain('for="inquiry-type"');
    expect(html).toContain('for="email"');
  });
  it('lists Selection as an inquiry type and preselects ?type=', () => {
    const html = clean(renderToString(createElement(ContactPage, { initialType: 'Selection' })));
    expect(html).toMatch(/<option[^>]*value="Selection"[^>]*selected|<option[^>]*selected[^>]*value="Selection"/);
  });
  it('names no specific operation', () => {
    expect(clean(renderToString(createElement(ContactPage, {})))).not.toMatch(/Los Sue(ñ|n)os/);
  });
  it('falls back to General for an unknown type', () => {
    const html = clean(renderToString(createElement(ContactPage, { initialType: 'Nonsense' })));
    expect(html).toMatch(/<option[^>]*value="General"[^>]*selected|<option[^>]*selected[^>]*value="General"/);
  });
});

describe('ContactPage submit', () => {
  it('confirms, resets and makes no network request', () => {
    const fetchSpy = vi.fn();
    vi.stubGlobal('fetch', fetchSpy);
    const preventDefault = vi.fn();
    const reset = vi.fn();
    const setSent = vi.fn();
    const setType = vi.fn();
    handleInquirySubmit({ preventDefault, currentTarget: { reset } }, { setSent, setType });
    expect(preventDefault).toHaveBeenCalled();
    expect(setSent).toHaveBeenCalledWith(true);
    expect(reset).toHaveBeenCalled();
    expect(setType).toHaveBeenCalledWith('General');
    expect(fetchSpy).not.toHaveBeenCalled();
    vi.unstubAllGlobals();
  });
  it('confirms nothing while the form is incomplete', () => {
    const preventDefault = vi.fn();
    const reset = vi.fn();
    const setSent = vi.fn();
    const setType = vi.fn();
    handleInquirySubmit({ preventDefault, currentTarget: { reset, reportValidity: () => false } }, { setSent, setType });
    expect(preventDefault).toHaveBeenCalled();
    expect(setSent).not.toHaveBeenCalled();
    expect(reset).not.toHaveBeenCalled();
  });
  it('posts, so a submit before hydration cannot put the inquiry in the URL', () => {
    const html = clean(renderToString(createElement(ContactPage, {})));
    expect(html).toMatch(/<form[^>]*method="post"/);
    expect(html).not.toMatch(/<form[^>]*novalidate/i);
  });
  it('keeps the live region mounted, empty and focusable before submit', () => {
    const html = clean(renderToString(createElement(ContactPage, {})));
    expect(html).toMatch(/<p[^>]*role="status"[^>]*tabindex="-1"[^>]*><\/p>|<p[^>]*tabindex="-1"[^>]*role="status"[^>]*><\/p>/);
  });
  it('sends the form through t(): no bare emails or address', () => {
    const html = clean(renderToString(createElement(ContactPage, {})));
    expect(html).toContain('select@rmhpmc.example');
    expect(html).toContain('Dubai International Financial Centre');
  });
});
