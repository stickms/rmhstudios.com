/**
 * First-visit critical CSS (lib/critical-css/transform.ts). The rewrite must never cost a page its styling: an
 * unreadable file leaves its link as it was, a head with no big shared sheet is untouched, and the cascade order is the
 * order the links were written in.
 */
import { describe, expect, it } from 'vitest';
import {
  CSS_COOKIE,
  cookieScript,
  cssVersionOf,
  hasCachedCss,
  inlineHead,
  nonceOf,
  stylesheetLinks,
} from '../transform';

const HEAD =
  '<head><meta charSet="utf-8"/>' +
  '<link rel="preload" as="style" href="/assets/site-tier-AbC_12-x.css"/>' +
  '<link rel="stylesheet" href="/assets/site-tier-AbC_12-x.css" nonce="N0nce" data-precedence="default"/>' +
  '<link rel="stylesheet" href="/assets/SiteShell-Q1.css" nonce="N0nce" data-precedence="default"/>' +
  '<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=X"/>' +
  '<link rel="icon" href="/favicon.svg"/></head>';

const files: Record<string, string> = {
  '/assets/site-tier-AbC_12-x.css': ':root{--a:1}body{margin:0}',
  '/assets/SiteShell-Q1.css': '.shell{display:flex}',
};
const read = (href: string) => files[href] ?? null;

describe('stylesheetLinks', () => {
  it('finds only same-origin /assets stylesheets, not preloads, icons or external sheets', () => {
    expect(stylesheetLinks(HEAD).map((l) => l.href)).toEqual([
      '/assets/site-tier-AbC_12-x.css',
      '/assets/SiteShell-Q1.css',
    ]);
  });

  it('leaves a link that already has a media condition alone', () => {
    expect(stylesheetLinks('<link rel="stylesheet" href="/assets/a.css" media="print"/>')).toEqual([]);
  });
});

describe('cssVersionOf / hasCachedCss', () => {
  it('is the hash of the shared site-tier sheet, and null without one', () => {
    expect(cssVersionOf(HEAD)).toBe('AbC_12-x');
    expect(cssVersionOf('<head><link rel="stylesheet" href="/assets/other-1.css"/></head>')).toBeNull();
  });

  it('matches the cookie only when its value is the current version', () => {
    expect(hasCachedCss(`a=1; ${CSS_COOKIE}=AbC_12-x; b=2`, 'AbC_12-x')).toBe(true);
    expect(hasCachedCss(`${CSS_COOKIE}=OLD`, 'AbC_12-x')).toBe(false);
    expect(hasCachedCss('theme=dark', 'AbC_12-x')).toBe(false);
    expect(hasCachedCss(null, 'AbC_12-x')).toBe(false);
    // A cookie whose name merely ends with ours is not ours.
    expect(hasCachedCss(`x${CSS_COOKIE}=AbC_12-x`, 'AbC_12-x')).toBe(false);
  });
});

describe('inlineHead', () => {
  it('puts each sheet inline where its link was, defers the link, and adds the cookie script', () => {
    const r = inlineHead(HEAD, read, 'N0nce');
    expect(r.inlined).toBe(2);
    expect(r.version).toBe('AbC_12-x');
    const h = r.html;
    // Order is the cascade order: site-tier's style, then its link, then SiteShell's style, then its link.
    const order = [
      h.indexOf('<style data-rmh-css="/assets/site-tier-AbC_12-x.css">'),
      h.indexOf('href="/assets/site-tier-AbC_12-x.css" nonce'),
      h.indexOf('<style data-rmh-css="/assets/SiteShell-Q1.css">'),
      h.indexOf('href="/assets/SiteShell-Q1.css" nonce'),
    ];
    expect([...order].sort((a, b) => a - b)).toEqual(order);
    expect(order.every((i) => i > 0)).toBe(true);
    expect(h).toContain(':root{--a:1}body{margin:0}');
    // The kept links no longer block paint but keep their identity for React's hydration lookup.
    expect(h).toContain('<link media="print" data-rmh-defer="" rel="stylesheet" href="/assets/site-tier-AbC_12-x.css"');
    expect(h).toContain('data-precedence="default"');
    // The preload, the icon and the external sheet are untouched.
    expect(h).toContain('<link rel="preload" as="style" href="/assets/site-tier-AbC_12-x.css"/>');
    expect(h).toContain('<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=X"/>');
    // One script, nonce'd, immediately before </head>.
    expect(h.match(/<script/g)).toHaveLength(1);
    expect(h).toContain('<script nonce="N0nce" data-rmh-css-cookie>');
    expect(h.endsWith('</script></head>')).toBe(true);
  });

  it('leaves a link as it was when its file cannot be read, and inlines the rest', () => {
    const r = inlineHead(HEAD, (href) => (href.includes('SiteShell') ? null : read(href)), null);
    expect(r.inlined).toBe(1);
    expect(r.html).toContain(
      '<link rel="stylesheet" href="/assets/SiteShell-Q1.css" nonce="N0nce" data-precedence="default"/>',
    );
    expect(r.html).toContain('<script data-rmh-css-cookie>');
  });

  it('returns the head unchanged when nothing can be read or there is no shared sheet', () => {
    expect(inlineHead(HEAD, () => null, null)).toEqual({ html: HEAD, inlined: 0, version: 'AbC_12-x' });
    const plain = '<head><link rel="stylesheet" href="/assets/other-1.css"/></head>';
    expect(inlineHead(plain, read, null)).toEqual({ html: plain, inlined: 0, version: null });
  });

  it('cannot be broken out of by a closing style tag inside the CSS', () => {
    const evil: Record<string, string> = {
      ...files,
      '/assets/SiteShell-Q1.css': 'a{content:"</style><script>x()</script>"}',
    };
    const r = inlineHead(HEAD, (h) => evil[h] ?? null, null);
    expect(r.html).not.toContain('</style><script>x()');
    expect(r.html).toContain('<\\/style>');
  });
});

describe('cookieScript / nonceOf', () => {
  it('sets only the version it was given, as a year-long lax cookie', () => {
    const s = cookieScript('AbC_12-x');
    expect(s).toContain(`document.cookie='${CSS_COOKIE}='+"AbC_12-x"+';max-age=31536000;path=/;samesite=lax'`);
    expect(() => new Function(s)).not.toThrow();
  });

  it('puts the whole sheets in place of their parts once none is on its way, and keeps no cookie if one was lost', () => {
    const run = (lost: boolean) => {
      const links = ['a', 'b'].map((name) => {
        const attributes = new Set(['data-rmh-part', 'data-rmh-defer']);
        const on: Record<string, () => void> = {};
        return {
          name,
          on,
          attributes,
          media: 'print',
          sheet: null as object | null,
          previousSibling: { gone: false, remove() { this.gone = true; } }, // prettier-ignore
          hasAttribute: (of: string) => attributes.has(of),
          removeAttribute: (of: string) => attributes.delete(of),
          addEventListener: (of: string, run: () => void) => (on[of] = run),
        };
      });
      const page = { cookie: '', querySelectorAll: () => links };
      new Function('document', cookieScript('v1'))(page);
      links[0]!.sheet = { cssRules: [1] };
      links[0]!.on.load!();
      expect(links[0]!.media).toBe('print');
      links[1]!.sheet = { cssRules: lost ? [] : [1] };
      links[1]!.on[lost ? 'error' : 'load']!();
      return { cookie: page.cookie, media: links.map((l) => l.media), gone: links.map((l) => l.previousSibling.gone) };
    };
    expect(run(false)).toMatchObject({ media: ['all', 'all'], gone: [true, true] });
    expect(run(false).cookie).toContain('rmh-css=v1');
    expect(run(true)).toEqual({ cookie: '', media: ['all', 'print'], gone: [true, false] });
  });

  it('reads the nonce the page already carries', () => {
    expect(nonceOf(HEAD)).toBe('N0nce');
    expect(nonceOf('<head></head>')).toBeNull();
  });
});
