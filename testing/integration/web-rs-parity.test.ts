/**
 * The pages that have moved to Rust (web-rs/, docs/web-rs.md) say and show what React's do.
 *
 * While both exist, the server answers a signed-out reader with Rust and a signed-in one with React. So each page is
 * fetched twice: plainly, and with a session cookie that names no session, which React then draws signed out. The two
 * heads must hold the same tags and the two bodies the same elements, attributes and text. When a page's React version
 * is deleted, it leaves this list's reach by itself: the server stops handing it to React.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { type HTMLElement, NodeType, parse } from 'node-html-parser';
import { describe, expect, it } from 'vitest';
import { URL_LOCALES } from '@/lib/i18n/url-locale';
import { BASE_URL } from './lib/client';

const SOURCE = readFileSync(join(import.meta.dirname, '../../web-rs/crates/ui/src/pages/mod.rs'), 'utf8');
/** Each `Page { path: …, seo: … }`. */
const PAGES = [...SOURCE.matchAll(/^ {8}path: "([^"]+)",[\s\S]*?^ {8}seo: (Some|None)/gm)].map(([, path, seo]) => ({
  path,
  localized: seo === 'Some',
}));
const PATHS = PAGES.flatMap(({ path, localized }) => [
  path,
  ...(localized ? URL_LOCALES.map((locale) => `/${locale}${path}`) : []),
]);

async function load(path: string, cookie?: string) {
  const res = await fetch(BASE_URL + path, { headers: cookie ? { cookie } : {}, redirect: 'manual' });
  expect(res.status, path).toBe(200);
  const options = { blockTextElements: { script: true, style: true, noscript: false, pre: false } };
  return { headers: res.headers, document: parse(await res.text(), options) };
}

/** What React writes for its own use, or for this one request. */
const IGNORED_ATTRIBUTES = new Set(['nonce', 'data-precedence']);
/** `useId` in React, a plain name in Rust. */
const GENERATED_ID = /_R_\w*_(-\w+)?|\b(page-description|globe-pins|globe-body|globe-dots|margin-search)\b/g;

/** Differences of spelling that mean the same to a browser. */
const spelled = (name: string, value: string) =>
  name === 'style' ? value.replace(/\s*([:;])\s*/g, '$1').replace(/;$/, '') : value.replace(GENERATED_ID, 'ID');

function describeElement(element: HTMLElement): string {
  const attributes = Object.entries(element.attributes)
    .map(([name, value]) => [name.toLowerCase(), value] as const)
    .filter(([name, value]) => !IGNORED_ATTRIBUTES.has(name) && !(name === 'class' && !value))
    .map(([name, value]) => ` ${name}="${spelled(name, value)}"`)
    .sort();
  return `<${element.rawTagName.toLowerCase()}${attributes.join('')}>`;
}

/** The tree as lines, one per element and one per run of text. */
function outline(element: HTMLElement, depth = 0): string[] {
  const pad = '  '.repeat(depth);
  const lines = [pad + describeElement(element)];
  if (element.getAttribute('type')?.endsWith('json')) {
    // The order of an object's keys means nothing.
    const sorted = (_: string, v: unknown) =>
      v && typeof v === 'object' && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort()) : v;
    return [...lines, JSON.stringify(JSON.parse(element.rawText), sorted)];
  }
  let text = '';
  const flush = () => {
    if (text) lines.push(`${pad}  ${JSON.stringify(text)}`);
    text = '';
  };
  for (const node of element.childNodes) {
    if (node.nodeType === NodeType.TEXT_NODE) text += node.text;
    if (node.nodeType !== NodeType.ELEMENT_NODE) continue;
    flush();
    lines.push(...outline(node as HTMLElement, depth + 1));
  }
  flush();
  return lines;
}

/** The head's tags in any order; `csp-nonce` is there for React's own scripts. */
const headTags = (document: HTMLElement) =>
  document
    .querySelector('head')!
    .children.filter((e) => e.getAttribute('property') !== 'csp-nonce')
    .map((e) => outline(e).join('\n'))
    .sort();

const shell = (document: HTMLElement) => outline(document.querySelector('.site-shell')!);

// `WEB_RS=0` is the same switch the server has (server/web-cluster.mjs): this run has no Rust server to compare.
describe.skipIf(process.env.WEB_RS === '0')('pages drawn by Rust', () => {
  it('finds them', () => {
    expect(PAGES.length).toBeGreaterThanOrEqual(6);
    expect(PATHS).toContain('/es/privacy');
  });

  it.each(PATHS)('%s is what React draws', async (path) => {
    const [rust, react] = await Promise.all([load(path), load(path, 'better-auth.session_token=none')]);
    expect(rust.headers.get('server-timing')).toMatch(/^rust,/);
    expect(react.headers.get('server-timing') ?? '').not.toMatch(/^rust,/);

    expect(describeElement(rust.document.querySelector('html')!)).toBe(
      describeElement(react.document.querySelector('html')!),
    );
    expect(headTags(rust.document)).toEqual(headTags(react.document));
    expect(shell(rust.document).join('\n')).toBe(shell(react.document).join('\n'));

    // Set on every response, whoever draws it. Not equal: a signed-in reader's cache-control, and the report-only
    // policy, where React's page names its request's nonce and Rust's names its scripts' hashes.
    const headers = [
      'content-language',
      'content-type',
      'content-security-policy',
      'link',
      'referrer-policy',
      'reporting-endpoints',
      'x-content-type-options',
      'x-permitted-cross-domain-policies',
    ];
    const pick = (h: Headers) => Object.fromEntries(headers.map((name) => [name, h.get(name)?.toLowerCase()]));
    expect(pick(rust.headers)).toEqual(pick(react.headers));
  });

  it('sets a reader who chose fonts here in them, as React does', async () => {
    const fonts = 'rmh-fonts=inter.geist.geist-mono';
    const [rust, react] = await Promise.all([
      load('/privacy', fonts),
      load('/privacy', `${fonts}; better-auth.session_token=none`),
    ]);
    expect(rust.headers.get('server-timing')).toMatch(/^rust,/);
    const html = describeElement(rust.document.querySelector('html')!);
    expect(html).toContain('data-font-main=');
    expect(html).toBe(describeElement(react.document.querySelector('html')!));
    expect(headTags(rust.document)).toEqual(headTags(react.document));
    for (const name of ['link', 'cache-control']) expect(rust.headers.get(name), name).toBe(react.headers.get(name));
  });

  it('allows every inline script it carries, by hash', async () => {
    const { headers, document } = await load('/privacy');
    const policy = headers.get('content-security-policy-report-only') ?? '';
    const inline = document.querySelectorAll('script').filter((s) => !/json$/.test(s.getAttribute('type') ?? ''));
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
