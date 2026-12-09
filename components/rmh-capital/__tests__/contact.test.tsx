// @vitest-environment node
/**
 * The careers page and the not-found page, as the server sends them: plain headings, the programmes and the
 * recruiting process as stacks, the one apply action, and no satire notice in the body.
 */
import { createElement } from 'react';
import type { ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) => {
      let out = o?.defaultValue ?? _k;
      for (const [k, v] of Object.entries(o ?? {})) out = out.replaceAll(`{{${k}}}`, String(v));
      return out;
    },
    i18n: { language: 'en' },
  }),
}));

interface MockLinkProps {
  to: string;
  params?: Record<string, string>;
  children?: ReactNode;
  search?: { type?: string };
  [attr: string]: unknown;
}
function linkProps({ to, params, search, hash: _hash, viewTransition: _vt, activeProps: _ap, ...rest }: MockLinkProps) {
  return {
    ...rest,
    href:
      to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? '') +
      (search?.type ? `?type=${encodeURIComponent(search.type)}` : ''),
  };
}
vi.mock('@tanstack/react-router', () => ({
  createLink:
    (Comp: (p: Record<string, unknown>) => ReactNode) =>
    (p: MockLinkProps) =>
      createElement(Comp, linkProps(p)),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: '/rmh-capital/contact' } }),
  useRouter: () => ({ history: { location: { state: {} } }, subscribe: () => () => {}, navigate: () => {} }),
  useElementScrollRestoration: () => undefined,
  Outlet: () => null,
}));
vi.mock('../tape/gsap', () => ({ gsap: { context: vi.fn() } }));

const { default: ContactPage, OFFICES_STACK_ID } = await import('../ContactPage');
const { OFFICE_AXIS } = await import('../ui/offices');
const CITIES = ['Los Angeles', 'Chicago', 'New York', 'London', 'Zurich', 'Tel Aviv', 'Riyadh', 'Dubai', 'Singapore', 'Hong Kong', 'Shanghai', 'Tokyo'];

const html = (node: ReactNode) => renderToString(node);
const text = (s: string) =>
  s
    .replace(/<[^>]+>/g, ' ')
    .replace(/&#x27;|&#39;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/\s+/g, ' ');
const headings = (s: string) =>
  [...s.matchAll(/<(h[123])\b[^>]*>([\s\S]*?)<\/\1>/g)].map((m) => text(m[2]!).trim());

describe('contact page', () => {
  const out = html(createElement(ContactPage));
  const page = out.slice(0, out.indexOf('data-rc-end-panel'));
  const stack = page.slice(page.indexOf(`id="${OFFICES_STACK_ID}"`), page.indexOf('rc-contact-formpanel'));

  it('names its parts plainly, in order, with one h1', () => {
    expect(out.match(/<h1[\s>]/g)?.length).toBe(1);
    const hs = headings(page);
    expect(hs.slice(0, 2)).toEqual(['Contact', 'Our offices']);
    expect(hs).toContain('Write to us');
    for (const h of hs) expect(h).not.toMatch(/—|\?/);
  });

  it('lists the mail addresses once each', () => {
    for (const a of ['hello@rmhcapital.example', 'press@rmhcapital.example'])
      expect(page.match(new RegExp(`href="mailto:${a}"`, 'g'))?.length).toBe(1);
  });

  it('holds the twelve offices in one scenes stack, with the one globe in the aside', () => {
    expect(stack).toContain('data-rc-stack="scenes"');
    expect(stack.match(/data-rc-item=""/g)?.length).toBe(12);
    expect(page.match(/class="rc-globe /g)?.length).toBe(1);
    expect(stack.slice(0, stack.indexOf('rc-stack-window'))).toContain('class="rc-globe ');
    for (const city of CITIES) expect(headings(stack)).toContain(city);
    expect(headings(stack).filter((h) => CITIES.includes(h))).toEqual(CITIES);
  });

  it('gives each office its role, address and picture, with the city before the time', () => {
    for (const name of OFFICE_AXIS.map((o) => o.plate))
      expect(page).toMatch(new RegExp(`<img [^>]*src="[^"]*${name}-960[.]webp"`));
    expect(page).not.toContain('<figcaption');
    const items = stack.match(/<article[^>]*data-rc-item[\s\S]*?<\/article>/g) ?? [];
    expect(items).toHaveLength(12);
    for (const item of items) {
      expect(item.indexOf('<h3')).toBeLessThan(item.indexOf('rc-contact-time'));
      expect(item.indexOf('rc-contact-time')).toBeLessThan(item.indexOf('rc-contact-address'));
    }
    expect(text(items[0]!)).toContain('Bunker Hill Platform Tower, Downtown, Los Angeles, CA');
    expect(text(items[0]!)).toContain('West Coast');
    expect(text(items[2]!)).toContain('One Platform Plaza, New York, NY');
    expect(text(items[3]!)).toContain('United Kingdom');
    expect(text(items[4]!)).toContain('Limmatquai Exchange House, Altstadt, Zurich');
    expect(text(items[5]!)).toContain('Israel time');
    expect(text(items[6]!)).toContain('Olaya Platform Tower, Al Olaya, Riyadh');
    expect(text(items[7]!)).toContain('Gulf');
    expect(text(items[8]!)).toContain('Southeast Asia');
    expect(text(items[9]!)).toContain('Hong Kong');
    expect(text(items[10]!)).toContain('Lujiazui Ring Tower, Pudong, Shanghai');
    expect(text(items[11]!)).toContain('Marunouchi Platform Building, Chiyoda, Tokyo');
    // No office claims a region another office now covers.
    expect(text(stack)).not.toMatch(/EMEA|APAC/);
  });

  it('builds the form from glass fields and keeps its behaviour hooks', () => {
    const form = page.slice(page.indexOf('<form'), page.indexOf('</form>'));
    expect(form).toMatch(/noValidate/i);
    for (const tag of ['input', 'select', 'textarea'])
      for (const m of form.matchAll(new RegExp(`<${tag}\b[^>]*>`, 'g'))) expect(m[0]).toContain('rc-glass rc-glass--field');
    for (const id of ['inquiry-type', 'name', 'email', 'org', 'phone', 'message'])
      expect(form).toContain(`<label for="${id}"`);
    expect(form).toMatch(/<button[^>]*type="submit"[^>]*class="rc-cta rc-cta--solid"/);
    expect(form).not.toMatch(/<button[^>]*rc-glass/);
    expect(form).not.toContain('Our client relations team');
    expect(form).toContain('By submitting, you agree');
  });

  it('offers an inquiry type for each of the six businesses, then careers, media and general', () => {
    const form = page.slice(page.indexOf('<form'), page.indexOf('</form>'));
    const select = form.slice(form.indexOf('<select'), form.indexOf('</select>'));
    const options = [...select.matchAll(/<option[^>]*>([^<]*)<\/option>/g)].map((m) => m[1]);
    expect(options).toEqual([
      'Investment Banking',
      'Markets',
      'Corporate Banking',
      'Venture Capital',
      'Management Consulting',
      'Private Equity',
      'Careers',
      'Media',
      'General inquiry',
    ]);
  });

  it('describes what the office pictures show, and marks both optional fields', () => {
    expect(page).not.toMatch(/Colleagues at work/);
    for (const alt of ['The Manhattan skyline at dusk', 'Office towers in the City of London', "Singapore&#x27;s business district", 'The towers of Central, Hong Kong', 'The Lujiazui skyline in Shanghai', 'Office towers in Marunouchi, Tokyo'])
      expect(page).toContain(`alt="${alt}`);
    const form = page.slice(page.indexOf('<form'), page.indexOf('</form>'));
    expect(form.match(/class="rc-contact-optional"/g)?.length).toBe(2);
  });

  it('carries no satire notice in the body', () => {
    expect(page).not.toMatch(/work of (fiction|satire)/i);
    expect(page).not.toContain('rc-notice');
  });
});
