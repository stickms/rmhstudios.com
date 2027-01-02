/**
 * The pages that have moved to Rust (web-rs/, docs/web-rs.md) say and show what React's do.
 *
 * Each page is fetched twice while both exist: from the server, which draws it in Rust, and from the Node app behind it,
 * which still draws it in React. The two heads must hold the same tags and the two bodies the same elements, attributes
 * and text.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { type HTMLElement, NodeType, parse } from 'node-html-parser';
import { describe, expect, it } from 'vitest';
import { URL_LOCALES } from '@/lib/i18n/url-locale';
import { BASE_URL } from './lib/client';

/** The Node workers, on a port of their own on the loopback (server/web-cluster.mjs). */
const REACT_URL = (() => {
  const url = new URL(BASE_URL);
  url.port = String(Number(url.port || 80) + 10_000);
  return url.origin;
})();

const SOURCE = readFileSync(join(import.meta.dirname, '../../web-rs/crates/pages/registry/src/lib.rs'), 'utf8');
/** Each `Page { path: …, seo: … }`. One with a part that varies (`/news/:slug`) is not in this list. */
const PAGES = [...SOURCE.split('pub static PARTS')[0]!.matchAll(/^ {4}Page \{\n([\s\S]*?)^ {4}\},/gm)]
  .map(([, page]) => ({
    path: /path: "([^"]+)"/.exec(page!)![1]!,
    localized: /\bseo: Some/.test(page!),
    admin: page!.includes('..admin::ADMIN'),
  }))
  .filter(({ path }) => !path.includes(':'));
/** One with a sheet of its own is drawn new (docs/design/sets.md): React's is the page it replaces. */
const REDRAWN = new Set([
  // `web-rs/games/daily-hub` owns `/daily` as a redrawn WASM game and shadows `daily_connections::page`.
  '/daily',
  ...[...SOURCE.matchAll(/^ {4}Page \{\n([\s\S]*?)^ {4}\},/gm)]
    .filter(([, page]) => /^ {8}sheet: Some/m.test(page!))
    .map(([, page]) => /path: "([^"]+)"/.exec(page!)![1]!),
]);
/** A page that needs a query to be one. */
const QUERY: Record<string, string> = {
  '/out': '?url=https%3A%2F%2Fexample.com%2F',
  // React sends a reader without it to the address with it.
  '/share': '?title=&text=&url=&pending=',
  // Avoids an uncached 15–45s third-party item-stats scan on api.deadlock-api.com while still checking Rust SSR parity.
  '/deadlock/items': '?hero=%2299999%22',
};
/** React draws a skeleton, or nothing, until its script is there; Rust draws the page. */
const DRAWN_SOONER = new Set([
  '/museum',
  '/share?title=&text=&url=&pending=',
  '/elections/calendar',
  '/deadlock/stack',
  '/deadlock/heroes',
  '/deadlock/items?hero=%2299999%22',
  '/deadlock/builds',
  '/deadlock/leaderboard',
  '/deadlock/patches',
]);
/** React's tabs swap panels in place; Rust's are links to a page each, so they are a `nav` with no `tabpanel`. */
const TABS_ARE_LINKS = new Set(['/communities']);
/** A visitor is sent away from these, and sees nothing of them. */
const ADMIN = PAGES.filter(({ admin }) => admin).map(({ path }) => path);
const PATHS = PAGES.filter(({ path, admin }) => !admin && !REDRAWN.has(path)).flatMap(({ path, localized }) => [
  path + (QUERY[path] ?? ''),
  ...(localized ? URL_LOCALES.map((locale) => `/${locale}${path === '/' ? '' : path}`) : []),
]);

async function load(path: string, { from = BASE_URL, cookie = '' } = {}) {
  const res = await fetch(from + path, { headers: cookie ? { cookie } : {}, redirect: 'manual' });
  expect(res.status, path).toBe(200);
  const options = { blockTextElements: { script: true, style: true, noscript: false, pre: false } };
  return { headers: res.headers, document: parse(await res.text(), options) };
}

/** What React writes for its own use, or for this one request. */
const IGNORED_ATTRIBUTES = new Set(['nonce', 'data-precedence']);
/** Attributes that name elements. The two may name one differently (`useId` in React, a plain name in Rust). */
const NAMING = new Set(['id', 'for', 'aria-labelledby', 'aria-describedby', 'aria-controls', 'href', 'popovertarget']);

/** What draws nothing: icons to copy and what is shown only once script says so. */
const isUnseen = (e: HTMLElement) =>
  /^template$/i.test(e.rawTagName) ||
  // Home's trending chips: Rust draws them in the page, React adds them once it is idle.
  e.classList.contains('lq-chips') ||
  e.hasAttribute('hidden');

/** What React's page calls things, which Rust's is read by. */
class Reader {
  private readonly ids: Set<string>;
  private readonly data: Set<string>;

  constructor(
    react: HTMLElement,
    private readonly tabsAreLinks = false,
  ) {
    const all = react.querySelectorAll('*');
    this.ids = new Set(all.map((e) => e.id).filter((id) => id && !id.includes('_R_')));
    this.data = new Set(all.flatMap((e) => Object.keys(e.attributes)).filter((name) => name.startsWith('data-')));
  }

  /** Differences of spelling that mean the same to a browser. */
  private spelled(name: string, value: string): string {
    value = value.replace(/url\(#([^)]+)\)/g, (url, id: string) => (this.ids.has(id) ? url : 'url(#ID)'));
    if (name === 'class') return value.split(/\s+/).filter(Boolean).toSorted().join(' ');
    if (name === 'style') return value.replace(/\s*([:;])\s*/g, '$1').replace(/;$/, '');
    if (!NAMING.has(name)) return value;
    if (name === 'href') return value.startsWith('#') && !this.ids.has(value.slice(1)) ? '#ID' : value;
    return value.replace(/\S+/g, (id) => (this.ids.has(id) ? id : 'ID'));
  }

  /** A name only one of the two has: nothing on React's page has that `data-` attribute, or refers to that id. */
  private unused(name: string, value: string): boolean {
    if (name.startsWith('data-')) return !this.data.has(name);
    return name === 'id' && !this.ids.has(value);
  }

  element(element: HTMLElement): string {
    const panel = this.tabsAreLinks && element.getAttribute('role') === 'tabpanel';
    let iconSize: string | undefined;
    if (element.rawTagName.toLowerCase() === 'svg' && element.classList.contains('lucide')) {
      if (element.classList.contains('size-3.5')) iconSize = '14';
      else if (element.classList.contains('size-5')) iconSize = '20';
    }
    const attributes = Object.entries(element.attributes)
      .map(([name, value]) => [name.toLowerCase(), value] as const)
      .filter(([name, value]) => !IGNORED_ATTRIBUTES.has(name) && !(name === 'class' && !value))
      .filter(([name, value]) => !this.unused(name, value))
      .filter(([name]) => !(panel && (name === 'role' || name === 'aria-labelledby')))
      .map(([name, rawValue]) => {
        const value =
          iconSize && (name === 'width' || name === 'height')
            ? iconSize
            : name === 'class' && iconSize
              ? rawValue.replace(/\s+size-(?:3\.5|5)(?=\s|$)/g, '')
              : rawValue;
        return ` ${name}="${this.spelled(name, value)}"`;
      })
      .sort();
    return `<${element.rawTagName.toLowerCase()}${attributes.join('')}>`;
  }

  /** A row of tabs as its name and theirs, the open one marked. */
  private tabs(row: HTMLElement): string {
    const names = row.querySelectorAll('button, a').map((tab) => {
      const open = tab.getAttribute('aria-selected') === 'true' || tab.getAttribute('aria-current') === 'page';
      return (open ? '*' : '') + tab.text.replaceAll('<!>', '').trim();
    });
    return `tabs ${row.getAttribute('aria-label')}: ${names.join(', ')}`;
  }

  /** The tree as lines, one per element and one per run of text. */
  outline(element: HTMLElement, depth = 0): string[] {
    const pad = '  '.repeat(depth);
    if (this.tabsAreLinks && element.getAttribute('data-slot') === 'liquid-tabs')
      return [`${pad}${this.tabs(element)}`];
    const lines = [pad + this.element(element)];
    if (element.getAttribute('type')?.endsWith('json')) {
      // The order of an object's keys means nothing.
      const sorted = (_: string, v: unknown) =>
        v && typeof v === 'object' && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort()) : v;
      return [...lines, JSON.stringify(JSON.parse(element.rawText), sorted)];
    }
    let text = '';
    const flush = () => {
      // Leptos marks where an island's parts begin.
      text = text.replaceAll('<!>', '');
      if (text) lines.push(`${pad}  ${JSON.stringify(text)}`);
      text = '';
    };
    for (const node of element.childNodes) {
      if (node.nodeType === NodeType.TEXT_NODE) text += node.text;
      if (node.nodeType !== NodeType.ELEMENT_NODE || isUnseen(node as HTMLElement)) continue;
      const child = node as HTMLElement;
      // Rust keeps these live slots/wrappers for its browser script; React renders their text/icons directly.
      if (child.hasAttribute('data-el-sources')) {
        if (child.rawText.trim()) text += child.rawText;
        continue;
      }
      if (child.hasAttribute('data-el-icon')) {
        flush();
        lines.push(...child.children.flatMap((icon) => this.outline(icon, depth + 1)));
        continue;
      }
      // An island is what is inside it.
      if (/^leptos-(?:island|children)$/i.test(child.rawTagName)) {
        flush();
        lines.push(...this.outline(child, depth).slice(1));
        continue;
      }
      flush();
      lines.push(...this.outline(node as HTMLElement, depth + 1));
    }
    flush();
    return lines;
  }
}

/** What names the page's code, which each fetches in its own way; `csp-nonce` is there for React's scripts. */
const isCode = (e: HTMLElement) =>
  e.getAttribute('property') === 'csp-nonce' ||
  e.getAttribute('rel') === 'modulepreload' ||
  e.getAttribute('as') === 'fetch' ||
  e.hasAttribute('data-rmh-css-cookie');

/** The head's tags in any order. A sheet is its address, in the page (a first visit) or linked. */
const headTags = (document: HTMLElement, reader: Reader) =>
  document
    .querySelector('head')!
    .children.filter((e) => !isCode(e) && !e.hasAttribute('data-rmh-css'))
    .map((e) =>
      e.getAttribute('rel') === 'stylesheet' ? `sheet ${e.getAttribute('href')}` : reader.outline(e).join('\n'),
    )
    .sort();

/** What only Rust's document has: how it moves to the next one, and the face its title is set in, asked for early. */
const MOVES = /^(<script type="speculationrules">|<style>\n\s*"(@view-transition|leptos-island)|<link as="font" )/;

/** Rust also asks early for the page's first picture (docs/critical-css.md): one that React's page shows as well. */
const isMainPicture = (tag: string, react: HTMLElement) => {
  const set = /^<link as="image" fetchpriority="high" .*imagesrcset="([^"]+)"/.exec(tag)?.[1];
  return !!set && react.querySelectorAll('body source, body img').some((e) => e.getAttribute('srcset') === set);
};

/** What is asked for early. On a first visit Rust leaves out the sheet, which is in the page. */
const early = (headers: Headers) =>
  headers
    .get('link')!
    .split(', ')
    .filter((link) => !link.includes('as=style'));

/** The page's frame and all in it: the site's, or a page's own (the games library, /design). */
const shell = (document: HTMLElement, reader: Reader) =>
  reader
    .outline(document.querySelector('.site-shell, .steam, .el-root, .dl-app, main.orbit-stand, .spatial-design-page')!)
    .join('\n');

// `WEB_RS=0` is the same switch the server has (server/web-cluster.mjs): this run has no Rust server to compare.
describe.skipIf(process.env.WEB_RS === '0')('pages drawn by Rust', () => {
  it('finds them', () => {
    expect(PAGES.length).toBeGreaterThanOrEqual(6);
    expect(PATHS).toContain('/es/privacy');
  });

  it.each(PATHS)('%s is what React draws', async (path) => {
    const [rust, react] = await Promise.all([load(path), load(path, { from: REACT_URL })]);
    expect(rust.headers.get('server-timing')).toMatch(/^rust,/);
    expect(react.headers.get('server-timing') ?? '').not.toMatch(/^rust,/);

    const reader = new Reader(react.document, TABS_ARE_LINKS.has(path));
    const html = (document: HTMLElement) => reader.element(document.querySelector('html')!);
    expect(html(rust.document)).toBe(html(react.document));
    const [ours, theirs] = [headTags(rust.document, reader), headTags(react.document, reader)];
    // React asks early for every picture in its markup, a small drawing too.
    const wanted = theirs.filter((tag) => !/^<link as="image" href="[^"]+\.svg"/.test(tag));
    expect(wanted.filter((tag) => !ours.includes(tag))).toEqual([]);
    // React's script fetches the sheets that Rust's page with script links.
    const scripted = rust.document.querySelector('script[type="module"]') !== null;
    const own = (tag: string) =>
      MOVES.test(tag) || (scripted && tag.startsWith('sheet ')) || isMainPicture(tag, react.document);
    expect(ours.filter((tag) => !theirs.includes(tag) && !own(tag))).toEqual([]);
    if (!DRAWN_SOONER.has(path)) expect(shell(rust.document, reader)).toBe(shell(react.document, reader));

    // Set on every response, whoever draws it. Not equal: a signed-in reader's cache-control, and the report-only
    // policy, where React's page names its request's nonce and Rust's names its scripts' hashes.
    const headers = [
      'content-language',
      'content-type',
      'content-security-policy',
      'referrer-policy',
      'reporting-endpoints',
      'x-content-type-options',
      'x-permitted-cross-domain-policies',
    ];
    const pick = (h: Headers) => Object.fromEntries(headers.map((name) => [name, h.get(name)?.toLowerCase()]));
    expect(pick(rust.headers)).toEqual(pick(react.headers));
    expect(early(rust.headers)).toEqual(early(react.headers));
  });

  it('sends a visitor away from every admin page as React does, with nothing of it', async () => {
    for (const path of ADMIN) {
      const [rust, react] = await Promise.all(
        [BASE_URL, REACT_URL].map((from) => fetch(from + path, { redirect: 'manual' })),
      );
      const said = async (res: Response) => [res.status, res.headers.get('location'), await res.text()];
      const [ours, theirs] = [await said(rust!), await said(react!)];
      expect(ours, path).toEqual(theirs);
      expect(ours[0], path).toBe(307);
      expect(ours[2], path).toBe('');
    }
  });

  it('sets a reader who chose fonts here in them, as React does', async () => {
    const fonts = 'rmh-fonts=inter.geist.geist-mono';
    const [rust, react] = await Promise.all([
      load('/privacy', { cookie: fonts }),
      // A session, though it names none: React says who may keep a page only for a reader with one.
      load('/privacy', { cookie: `${fonts}; better-auth.session_token=none`, from: REACT_URL }),
    ]);
    expect(rust.headers.get('server-timing')).toMatch(/^rust,/);
    const reader = new Reader(react.document);
    const html = reader.element(rust.document.querySelector('html')!);
    expect(html).toContain('data-font-main=');
    expect(html).toBe(reader.element(react.document.querySelector('html')!));
    expect(headTags(rust.document, reader)).toEqual(headTags(react.document, reader));
    expect(early(rust.headers)).toEqual(early(react.headers));
    expect(rust.headers.get('cache-control')).toBe(react.headers.get('cache-control'));
  });

  it('allows every inline script it carries, by hash', async () => {
    const { headers, document } = await load('/privacy');
    const policy = headers.get('content-security-policy-report-only') ?? '';
    const inline = document
      .querySelectorAll('script')
      .filter((s) => !s.hasAttribute('src') && !/json$/.test(s.getAttribute('type') ?? ''));
    expect(inline.length).toBe(3);
    for (const script of inline) {
      const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(script.rawText));
      expect(policy).toContain(`'sha256-${Buffer.from(digest).toString('base64')}'`);
    }
  });

  it('answers with nothing when the reader has the page already', async () => {
    const first = await load('/terms');
    const res = await fetch(`${BASE_URL}/terms`, { headers: { 'if-none-match': first.headers.get('etag')! } });
    expect(res.status).toBe(304);
  });
});
