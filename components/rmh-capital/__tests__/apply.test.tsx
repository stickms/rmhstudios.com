// @vitest-environment node
/**
 * The two application pages, as the server sends them: the door's name as the one h1, one sentence and four facts,
 * then the form with its fields, the twelve offices and the six businesses. The submit handler's behavior (messages, the
 * thanks, no network call) is checked on `checkApplication` and on the page's source.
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
  search?: { type?: string; program?: string };
  [attr: string]: unknown;
}
function linkProps({ to, params, search: _search, hash: _hash, viewTransition: _vt, activeProps: _ap, ...rest }: MockLinkProps) {
  return { ...rest, href: to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? '') };
}
vi.mock('@tanstack/react-router', () => ({
  createLink:
    (Comp: (p: Record<string, unknown>) => ReactNode) =>
    (p: MockLinkProps) =>
      createElement(Comp, linkProps(p)),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: '/rmh-capital/careers/apply/students' } }),
  useRouter: () => ({ history: { location: { state: {} } }, subscribe: () => () => {}, navigate: () => {} }),
  useElementScrollRestoration: () => undefined,
  Outlet: () => null,
  notFound: () => new Error('not found'),
}));
vi.mock('../tape/gsap', () => ({ gsap: { context: vi.fn() } }));

const { default: ApplyPage, checkApplication } = await import('../ApplyPage');
const { APPLY_TRACKS, BUSINESS_IDS, isApplyTrack } = await import('@/lib/rmh-capital/ids');
const { capitalHead } = await import('@/lib/rmh-capital/meta');
const { capitalSitemapRoutes } = await import('@/lib/rmh-capital/sitemap');
const { OFFICE_AXIS } = await import('../ui/offices');

const text = (s: string) =>
  s
    .replace(/<[^>]+>/g, ' ')
    .replace(/&#x27;|&#39;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/\s+/g, ' ')
    .trim();
const render = (track: 'students' | 'experienced', program?: string) => {
  const out = renderToString(createElement(ApplyPage, { track, initialProgram: program }));
  return out.slice(0, out.indexOf('data-rc-end-panel'));
};
/** The `<option>` labels inside the select with this id. */
const options = (page: string, id: string) => {
  const m = new RegExp(`<select [^>]*id="${id}"[^>]*>([\\s\\S]*?)</select>`).exec(page);
  return [...(m?.[1] ?? '').matchAll(/<option [^>]*value="([^"]*)"[^>]*>([^<]*)<\/option>/g)].map((o) => [o[1], o[2]]);
};

describe('application pages', () => {
  it('lists the two tracks and rejects any other', () => {
    expect([...APPLY_TRACKS]).toEqual(['students', 'experienced']);
    expect(isApplyTrack('students')).toBe(true);
    expect(isApplyTrack('engineering')).toBe(false);
    expect(() => capitalHead('apply', 'engineering')).toThrow();
  });

  it('gives each page its own title, description and address, and lists both in the sitemap', () => {
    const heads = APPLY_TRACKS.map((t) => capitalHead('apply', t));
    expect(heads.map((h) => h.path)).toEqual(['/rmh-capital/careers/apply/students', '/rmh-capital/careers/apply/experienced']);
    expect(new Set(heads.map((h) => h.title)).size).toBe(2);
    expect(new Set(heads.map((h) => h.description)).size).toBe(2);
    for (const h of heads) {
      expect(h.title).not.toMatch(/—|:/);
      expect(h.description.length).toBeGreaterThan(40);
      expect(capitalSitemapRoutes().map((r) => r.loc)).toContain(h.path);
    }
  });

  for (const track of ['students', 'experienced'] as const) {
    describe(track, () => {
      const page = render(track);
      const name = track === 'students' ? 'Students and graduates' : 'Experienced hires';

      it('has one h1, the door’s name, and a lead of one sentence and four facts', () => {
        expect(page.match(/<h1[\s>]/g)?.length).toBe(1);
        expect(text(/<h1[^>]*>([\s\S]*?)<\/h1>/.exec(page)![1]!)).toBe(name);
        expect(page).not.toMatch(/<h1[^>]*>[^<]*:/);
        const lead = page.slice(page.indexOf('rc-apply-lead'), page.indexOf('rc-apply-formpanel'));
        expect(lead.match(/<dt[^>]*>/g)?.length).toBe(4);
        expect(lead.match(/<dt[^>]*>([^<]+)<\/dt>/g)?.map(text)).toEqual(['For', 'Work', 'When', 'Where']);
        expect(text(lead.match(/<p [^>]*rc-apply-lede[^>]*>([\s\S]*?)<\/p>/)![1]!).match(/\./g)).toHaveLength(1);
        expect(lead).not.toMatch(/\d{4}|deadline|places/i);
      });

      it('has the form fields, a section opener in Ink, and the submit as its only action', () => {
        const names = [...page.matchAll(/<(?:input|select|textarea) [^>]*name="([^"]+)"/g)].map((m) => m[1]);
        expect(names).toEqual(
          track === 'students'
            ? ['name', 'email', 'office', 'business', 'program', 'school', 'why']
            : ['name', 'email', 'office', 'business', 'employer', 'role', 'why'],
        );
        expect(page).toMatch(/<h2 [^>]*class="rc-shift rc-ink rc-t-section|<h2 [^>]*id="rc-apply-form-title"/);
        expect(page).not.toContain('type="file"');
        expect(text(page)).toContain('Why this business?');
        const formHtml = page.slice(page.indexOf('<form'), page.indexOf('</form>'));
        expect(formHtml).not.toContain('<a ');
        expect(formHtml).not.toContain('Back to Careers');
        expect(formHtml.match(/<button /g)).toHaveLength(1);
        expect(page).not.toContain('/rmh-capital/contact');
      });

      it('offers the twelve offices and the six businesses', () => {
        expect(options(page, 'apply-office').map((o) => o[0])).toEqual(['', ...OFFICE_AXIS.map((o) => o.id)]);
        expect(options(page, 'apply-office').map((o) => o[1]).slice(1)).toEqual([
          'Los Angeles',
          'Chicago',
          'New York',
          'London',
          'Zurich',
          'Tel Aviv',
          'Riyadh',
          'Dubai',
          'Singapore',
          'Hong Kong',
          'Shanghai',
          'Tokyo',
        ]);
        const biz = options(page, 'apply-business');
        expect(biz.map((o) => o[0])).toEqual(['', ...BUSINESS_IDS]);
        expect(biz.map((o) => o[1]).slice(1)).toEqual([
          'Investment Banking',
          'Markets',
          'Corporate Banking',
          'Venture Capital',
          'Management Consulting',
          'Private Equity',
        ]);
      });
    });
  }

  it('offers the two student programs and preselects the one a link names', () => {
    expect(options(render('students'), 'apply-program').map((o) => o[0])).toEqual(['campus', 'engineering']);
    expect(render('students')).toMatch(/<option value="campus" selected/);
    expect(render('students', 'engineering')).toMatch(/<option value="engineering" selected/);
    expect(render('students', 'nonsense')).toMatch(/<option value="campus" selected/);
  });

  it('names every empty required field, in the order the form lists them, and a malformed email', () => {
    const empty = () => '';
    expect(Object.keys(checkApplication('students', empty, false))).toEqual(['name', 'email', 'business', 'school', 'why']);
    expect(Object.keys(checkApplication('experienced', empty, false))).toEqual([
      'name',
      'email',
      'business',
      'employer',
      'role',
      'why',
    ]);
    expect(checkApplication('experienced', empty, false).employer).toBe('missing');
    const full = () => 'x';
    expect(checkApplication('students', full, false)).toEqual({});
    expect(checkApplication('experienced', full, false)).toEqual({});
    expect(checkApplication('students', full, true)).toEqual({ email: 'invalid' });
    expect(checkApplication('students', (n) => (n === 'name' ? '   ' : 'x'), false)).toEqual({ name: 'missing' });
  });

  it('writes nothing about how the page works, and does not send or store what is typed', async () => {
    const { readFileSync } = await import('node:fs');
    const src = readFileSync(new URL('../ApplyPage.tsx', import.meta.url), 'utf8');
    expect(src).not.toMatch(/\bfetch\(|XMLHttpRequest|sendBeacon|localStorage|sessionStorage|\bapi\(|indexedDB/);
    for (const track of ['students', 'experienced'] as const)
      expect(text(render(track))).not.toMatch(/not sent|not stored|never share|demo|satire|fiction/i);
  });
});
