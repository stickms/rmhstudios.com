// @vitest-environment node
import { createElement } from 'react';
import type { ReactElement, ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

// useState is stubbed so the form can be driven without a DOM: `state` holds
// the values in call order and `setters` records every call.
const stub = vi.hoisted(() => ({ values: [] as unknown[], calls: [] as unknown[][], active: false }));

vi.mock('react', async (importOriginal) => {
  const actual = await importOriginal<typeof import('react')>();
  return {
    ...actual,
    useState: (init: unknown) => {
      if (!stub.active) return actual.useState(init);
      const i = stub.calls.length;
      stub.calls.push([]);
      const value = i in stub.values ? stub.values[i] : init;
      return [value, (v: unknown) => stub.calls[i]!.push(v)];
    },
  };
});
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
const { default: ContactPage } = await import('../ContactPage');

const clean = (html: string) => html.replace(/<!--.*?-->/g, '');

describe('CareersPage SSR', () => {
  const html = clean(renderToString(createElement(CareersPage)));
  it('names the four stages in order', () => {
    const names = ['Application &amp; Records', 'Vetting &amp; Clearance', 'Assessment &amp; Selection', 'Badging &amp; Deployment'];
    const at = names.map((n) => html.indexOf(n));
    expect(at.every((i) => i >= 0)).toBe(true);
    expect([...at].sort((a, b) => a - b)).toEqual(at);
  });
  it('has the headline and a Selection application link', () => {
    expect(html).toContain('Pass selection first. Nobody has.');
    expect(html).toContain('/rmh-pmc/contact?type=Selection');
  });
  it('has no exclamation marks', () => expect(html).not.toContain('!'));
});

describe('CommandPage SSR', () => {
  const html = clean(renderToString(createElement(CommandPage)));
  it('has all six doctrine titles', () => {
    for (const n of ['Unity of Command', 'Judgment Under Fire', 'Discretion', 'Lawful Force', 'Selection Never Stops', 'Liaison']) {
      expect(html).toContain(n);
    }
  });
  it('keeps the ethics line and the contact CTA', () => {
    expect(html).toContain('We follow the rules of engagement. All of them.');
    expect(html).toContain('href="/rmh-pmc/contact"');
  });
  it('has no exclamation marks', () => expect(html).not.toContain('!'));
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
  it('falls back to General for an unknown type', () => {
    const html = clean(renderToString(createElement(ContactPage, { initialType: 'Nonsense' })));
    expect(html).toMatch(/<option[^>]*value="General"[^>]*selected|<option[^>]*selected[^>]*value="General"/);
  });
});

function find(node: ReactNode, pred: (e: ReactElement) => boolean): ReactElement | null {
  if (!node || typeof node !== 'object') return null;
  if (Array.isArray(node)) {
    for (const c of node) {
      const r = find(c, pred);
      if (r) return r;
    }
    return null;
  }
  const el = node as ReactElement<{ children?: ReactNode }>;
  if (pred(el)) return el;
  return find(el.props?.children, pred);
}

describe('ContactPage submit', () => {
  it('confirms and makes no network request', () => {
    const fetchSpy = vi.fn();
    vi.stubGlobal('fetch', fetchSpy);
    stub.active = true;
    stub.values = [];
    stub.calls = [];
    const tree = (ContactPage as unknown as (p: object) => ReactElement)({});
    const form = find(tree, (e) => e.type === 'form');
    expect(form).not.toBeNull();
    const before = find(tree, (e) => (e.props as { role?: string }).role === 'status');
    expect((before!.props as { hidden?: boolean }).hidden).toBe(true);
    const preventDefault = vi.fn();
    (form!.props as { onSubmit: (e: unknown) => void }).onSubmit({ preventDefault, currentTarget: { reset: vi.fn() } });
    expect(preventDefault).toHaveBeenCalled();
    expect(stub.calls.some((c) => c.includes(true))).toBe(true);
    expect(fetchSpy).not.toHaveBeenCalled();

    // With `sent` true the confirmation is shown.
    stub.values = [undefined, true];
    stub.calls = [];
    const after = (ContactPage as unknown as (p: object) => ReactElement)({});
    const note = find(after, (e) => (e.props as { role?: string }).role === 'status');
    expect(note).not.toBeNull();
    expect((note!.props as { hidden?: boolean }).hidden).toBe(false);
    stub.active = false;
    vi.unstubAllGlobals();
  });
});
