/**
 * What the Rust pages (web-rs/, docs/web-rs.md) share with the site, held to its one source: their words are the
 * English catalog's, their icons lucide's, their navigation the site's, and the compiler the image's.
 */
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';
import { FOOT_LINKS } from '@/components/shell/foot-links';
import { LOCALES } from '@/lib/i18n/config';
import { localizedPaths } from '@/lib/i18n/localized-paths';
import { URL_LOCALES } from '@/lib/i18n/url-locale';
import { areaFiles, PAGE_LIST } from '@/scripts/web-rs/crates.mjs';
import { ICONS_FILE, renderIcons } from '@/scripts/web-rs/icons.mjs';
import namespaces from '@/web-rs/crates/ui/namespaces.json';
import { LEGACY_REDIRECTS as DEEPLINK_REDIRECTS } from '@/lib/deeplink/site';
import { LEGACY_REDIRECTS } from '@/lib/route/legacy-redirects';

const ROOT = join(import.meta.dirname, '../../..');
const read = (file: string) => readFileSync(join(ROOT, file), 'utf8');

const within = (dir: string) =>
  readdirSync(join(ROOT, dir), { recursive: true, encoding: 'utf8' })
    .filter((file) => file.endsWith('.rs'))
    .map((file) => ({ file, path: `${dir}/${file}` }));
/** What the pages are drawn with (named from its crate), the pages (`pages/news.rs`) and the med pages. */
const sources = [
  ...within('web-rs/crates/ui/src'),
  ...areaFiles('pages').map(({ name, path }) => ({ file: `pages/${name}`, path })),
  ...within('web-rs/crates/med/src').map(({ file, path }) => ({ file: `med/${file}`, path })),
]
  // Unit tests make up words of their own, and comments give examples.
  .map(({ file, path }) => ({
    file,
    path,
    code: read(path)
      .split(/#\[cfg\((?:all\()?test\b/)[0]!
      .replace(/^\s*\/\/.*$/gm, ''),
  }));

/** A Rust string literal's value. */
const unquote = (literal: string) =>
  JSON.parse(
    literal.replace(/\\\n\s*/g, '').replace(/\\u\{(\w+)\}/g, (_, hex) => String.fromCodePoint(parseInt(hex, 16))),
  ) as string;
const STRING = String.raw`"(?:[^"\\]|\\[\s\S])*"`;

/** Every `t.s("key", "English")`, `.with(…)` and `.count("key", "one", "other", n)`, with the namespace of its `t`. */
function calls({ file, code }: { file: string; code: string }) {
  const found: { at: string; namespaces: string[]; key: string; english: string }[] = [];
  // `pages/tool_forms/` write with the `Form` of `pages/tool.rs`, and the tools in the browser are handed the `t` of
  // their page: the toolbox's, unless a file asks for another besides.
  const own = [...code.matchAll(/use_t\("([\w-]+)"\)/g)].map((m) => m[1]!);
  // RMH Research's pages take theirs from `research::words()`.
  if (/^(pages|browser)\/research\//.test(file)) own.push('c-rmh-research');
  const names = [...new Set(/^(pages\/tool_forms|browser\/toolbox)\//.test(file) ? ['toolbox', ...own] : own)];
  const pattern = new RegExp(String.raw`\.(s|with|count)\(\s*(${STRING}),\s*(${STRING})(?:,\s*(${STRING}))?`, 'g');
  for (const [, kind, key, first, second] of code.matchAll(pattern)) {
    const at = `${file} ${key}`;
    if (kind === 'count') {
      found.push({ at, namespaces: names, key: `${unquote(key!)}_one`, english: unquote(first!) });
      found.push({ at, namespaces: names, key: `${unquote(key!)}_other`, english: unquote(second!) });
    } else found.push({ at, namespaces: names, key: unquote(key!), english: unquote(first!) });
  }
  return found;
}

const catalog = (namespace: string) => JSON.parse(read(`locales/en/${namespace}.json`)) as Record<string, string>;

describe('the Rust pages', () => {
  it('say what the English catalog says, under the same key', () => {
    const english = Object.fromEntries(namespaces.map((ns) => [ns, catalog(ns)]));
    const all = sources.flatMap(calls);
    expect(all.length).toBeGreaterThan(150);
    // `nav.rs` takes its `t` from its caller; every caller passes the shell's.
    const wrong = all
      .filter(
        ({ namespaces: ns, key, english: text }) =>
          !(ns.length ? ns : ['feed']).some((n) => english[n]?.[key] === text),
      )
      .map(({ at, english: text }) => `${at}: ${text.slice(0, 60)}`);
    expect(wrong).toEqual([]);
  });

  it('name every namespace they read, so the build hands over its translations', () => {
    const used = new Set(sources.flatMap(({ code }) => [...code.matchAll(/use_t\("([\w-]+)"\)/g)].map((m) => m[1]!)));
    expect([...used].filter((ns) => !namespaces.includes(ns))).toEqual([]);
  });

  it('give each page the title and description of its translated copy', () => {
    const seo = catalog('seo');
    const pages = sources.find(({ path }) => path === PAGE_LIST)!.code;
    // A page about one thing (an article) makes its head from that, and has none of these.
    const translated = [...pages.matchAll(/^ {4}Page \{\n([\s\S]*?)^ {4}\},/gm)].flatMap(([, page]) => {
      const name = /seo: Some\("([\w-]+)"\)/.exec(page!)?.[1];
      return name ? [{ name, page: page! }] : [];
    });
    expect(translated.length).toBeGreaterThanOrEqual(5);
    for (const { name, page } of translated) {
      const field = (of: string) => unquote(new RegExp(`${of}:\\s*(${STRING}),`).exec(page)![1]!);
      expect(seo[`${name}-title`]).toBe(field('title'));
      expect(seo[`${name}-description`]).toBe(field('description'));
    }
  });

  it('draw the icons lucide-react draws (pnpm web-rs:icons)', () => {
    expect(readFileSync(ICONS_FILE, 'utf8')).toBe(renderIcons());
  });

  it('know the languages and pages that have addresses of their own', () => {
    const list = (file: string, name: string) => {
      const code = sources.find((s) => s.file === file)!.code;
      const body = new RegExp(`${name}: \\[&str; \\d+\\] =\\s*\\[([^\\]]*)\\]`).exec(code)![1]!;
      return [...body.matchAll(/"([^"]*)"/g)].map((m) => m[1]);
    };
    expect(list('i18n.rs', 'URL_LOCALES')).toEqual([...URL_LOCALES]);
    expect(LOCALES).toHaveLength(URL_LOCALES.length + 1);
    // A game's own page is one too. Nothing drawn by Rust links to one yet.
    expect(list('i18n.rs', 'LOCALIZED').sort()).toEqual(
      localizedPaths()
        .filter((p) => !p.startsWith('/games/'))
        .sort(),
    );
  });

  it('link to the same pages at the foot', () => {
    const nav = sources.find(({ file }) => file === 'nav.rs')!.code;
    const foot = [...nav.slice(nav.indexOf('fn foot_links')).matchAll(/\("(\/[\w-]+)", t\.s/g)].map((m) => m[1]);
    expect(foot).toEqual(FOOT_LINKS.map((link) => link.to));
  });

  it('are built by the compiler the image has', () => {
    const channel = /channel = "([\d.]+)"/.exec(read('web-rs/rust-toolchain.toml'))![1];
    expect(read('Dockerfile')).toContain(`FROM rust:${channel}-alpine@sha256:`);
  });

  it('have their browser code bound by the wasm-bindgen they are compiled with', () => {
    const version = /name = "wasm-bindgen"\nversion = "([\d.]+)"/.exec(read('web-rs/Cargo.lock'))![1];
    expect(read('Dockerfile')).toContain(`cargo install wasm-bindgen-cli --locked --version =${version}\n`);
  });

  // Neither has the whole repository: the image build copies what it needs, CI's job checks it out.
  it('compile in no file of the site that the image build and CI are not given', () => {
    const files = sources.flatMap(({ path: source, code }) =>
      [...code.matchAll(/include_(?:str|bytes)!\(\s*"([^"]+)"/g)]
        .map((m) => relative(ROOT, join(ROOT, dirname(source), m[1]!)))
        .filter((path) => !path.startsWith('web-rs/')),
    );
    expect(files).toContain('components/explore/nebula/nebula.css');
    const [image, ci] = [read('Dockerfile'), read('.github/workflows/ci-checks.yml')];
    const copies = image.split('\n').filter((line) => /^COPY (app|components|lib|data)\//.test(line));
    expect(files.filter((path) => !copies.some((line) => line.split(' ').includes(path)))).toEqual([]);
    expect(files.filter((path) => !ci.includes(`\n            /${path}\n`))).toEqual([]);
    // The two stages that compile the pages take them on from the stage that copied them.
    const folders = [...new Set(files.map((path) => path.split('/')[0]!))];
    for (const stage of ['rust-client', 'rust-builder']) {
      const body = image.split(new RegExp(`^FROM \\S+ AS ${stage}$`, 'm'))[1]!.split(/^FROM /m)[0]!;
      expect(folders.filter((folder) => !body.includes(`COPY --from=rust-planner /src/${folder} `))).toEqual([]);
    }
  });

  it('send old addresses where React sends them', () => {
    const rust = read('web-rs/crates/pages/registry/src/moved.rs');
    const table = (name: string) =>
      Object.fromEntries(
        [
          ...rust
            .split(`const ${name}:`)[1]!
            .split('];')[0]!
            .matchAll(/\("([^"]+)", "([^"]+)"\)/g),
        ].map((m) => [m[1], m[2]]),
      );
    expect(table('MOVED')).toEqual(LEGACY_REDIRECTS);
    expect(table('DEEPLINK')).toEqual(DEEPLINK_REDIRECTS);
  });
});
