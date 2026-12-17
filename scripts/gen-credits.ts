/* eslint-disable no-console -- CLI script */
/**
 * Builds the /credits page's data from the provenance records kept beside the assets (docs/design-sources.md SR4).
 *
 *     pnpm credits:gen      writes components/credits/credits.gen.ts
 *     pnpm credits:check    exits 1 when that file differs from what the records produce
 *
 * The records are the repository's own: every tracked or new `CREDITS.md`, `CREDITS.txt`, `SOURCES.md`,
 * `ASSET_SOURCES.md` or `ATTRIBUTION.md`, plus `docs/game-art-credits.md`. Test fixtures and the README screenshots
 * are left out: the site does not ship them. Their shapes differ (a folder's record is written in its own form, SR4
 * step 5), so the parser reads every markdown table by its headers:
 *
 *  - the work is the `Title`, `Exact title` or `Work` column where there is one, else the first column;
 *  - the author is the column named Author, Creator, Photographer, Designer or Credit line;
 *  - the licence is the column named Licence (or Terms); a table without one takes the licence named in brackets in
 *    the heading above it ("... Open Access (CC0)"), and a table with neither is not a credits table;
 *  - the source link is the Link, URL or page column, else the first web address in the row.
 *
 * A row whose licence says the work is the project's own ("The studio's own work", "Project-owned", "ours") is left
 * out: the page lists what others made. `CREDITS.txt` files generated for RMH Music (`== title ==` blocks with
 * `Author:`, `Licence:` and `Source:` lines) are read as sounds.
 *
 * Each row is sorted into one kind (pictures, fonts, models, sounds, code) by its file extension, its headers and
 * the folder of its record. The output is sorted and every field is cut to a fixed length, so the file is the same
 * on every machine and stays small.
 */

import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  CREDIT_KINDS,
  LICENCE_PAGES as KNOWN_PAGES,
  type CreditKind,
  type CreditRow,
} from '../components/credits/credit-types';

export type { CreditKind, CreditRow };

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
export const OUT = 'components/credits/credits.gen.ts';

const RECORD_NAME = /(^|\/)(CREDITS(\.md|\.txt)?|SOURCES\.md|ASSET_SOURCES\.md|ATTRIBUTION(\.md|\.txt)?)$/;
const EXTRA_RECORDS = ['docs/game-art-credits.md'];
/** Records of things the site does not ship. */
const NOT_SHIPPED = [/\/__tests__\//, /^docs\/images\/readme\//, /^node_modules\//];

const MAX = { n: 120, a: 100, l: 48 } as const;
/** Rows per array literal in the generated file (see renderCredits). */
const CHUNK = 300;

// ─────────────────────────────── text helpers ───────────────────────────────

/** Markdown inline → plain text: links keep their text, code ticks and emphasis go. */
function plain(cell: string): string {
  return cell
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/<(https?:\/\/[^>]+)>/g, '$1')
    .replace(/<br\s*\/?>/gi, ' ')
    .replace(/`([^`]*)`/g, '$1')
    .replace(/\*\*([^*]*)\*\*/g, '$1')
    .replace(/(^|\s)\*([^*]+)\*(?=\s|$|[.,;:])/g, '$1$2')
    .replace(/\\\|/g, '|')
    .replace(/\s+/g, ' ')
    .trim();
}

function urls(cell: string): string[] {
  const found: string[] = [];
  for (const m of cell.matchAll(/\]\((https?:\/\/[^)\s]+)\)|<(https?:\/\/[^>\s]+)>|(https?:\/\/[^\s)>\]|`"',;]+)/g)) {
    const url = (m[1] ?? m[2] ?? m[3]).replace(/[.:]+$/, '');
    found.push(url);
  }
  return found;
}

/** Cut at a word boundary to `max` characters. */
function cut(text: string, max: number): string {
  if (text.length <= max) return text;
  const head = text.slice(0, max - 1);
  const space = head.lastIndexOf(' ');
  return `${(space > max * 0.6 ? head.slice(0, space) : head).replace(/[\s,;:.(–-]+$/, '')}…`;
}

const EMPTY = /^(?:[-—–]|n\/a|none|)$/i;

// ─────────────────────────────── licences ───────────────────────────────

const LICENCES: [RegExp, string][] = [
  [/^CC0|public domain dedication/i, 'CC0 1.0'],
  [/^(?:Creative Commons Attribution|CC[- ]BY)(?:[- ]?(SA|ShareAlike))?[- ]?(\d\.\d)?/i, 'CC BY'],
  [/^(?:SIL )?OFL|Open Font License/i, 'OFL 1.1'],
  [/^MIT/i, 'MIT'],
  [/^Apache[- ]?(?:License )?2\.0/i, 'Apache 2.0'],
  [/^BSD[- ]?3/i, 'BSD 3-Clause'],
  [/^BSD[- ]?2/i, 'BSD 2-Clause'],
  [/^ISC/i, 'ISC'],
  [/^Zlib/i, 'Zlib'],
  [/^(?:The )?Unlicense/i, 'Unlicense'],
  [/^UFL/i, 'UFL 1.0'],
  [/^ODbL/i, 'ODbL'],
  [/^Pexels/i, 'Pexels License'],
  [/^Unsplash/i, 'Unsplash License'],
  [/^NASA|not copyrighted/i, 'NASA media, public domain'],
  [/no known restrictions/i, 'No known restrictions (Library of Congress)'],
  [/^public domain|^PD\b/i, 'Public domain'],
];

/** The short name of a licence cell, and its own address when the name is not one `LICENCE_PAGES` knows. */
export function shortLicence(cell: string): { l: string; lu?: string } {
  const text = plain(cell).replace(/^["“]/, '');
  const own = urls(cell)[0];
  const withPage = (l: string) => (KNOWN_PAGES[l] || !own ? { l } : { l, lu: own });
  for (const [pattern, name] of LICENCES) {
    const m = pattern.exec(text);
    if (!m) continue;
    if (name === 'CC BY') {
      const version = m[2] ?? /\b([1-4]\.[05])\b/.exec(text)?.[1];
      const sa = m[1] ? '-SA' : '';
      return withPage(version ? `CC BY${sa} ${version}` : `CC BY${sa}`);
    }
    return withPage(name);
  }
  // Something else: keep its first clause, and its own address if the cell gives one.
  const first = text.split(/\s\(|[.;](?:\s|$)/)[0].trim();
  return withPage(cut(first || text, MAX.l));
}

/** The project's own work, or a row that is not a licence at all. */
const OWN_WORK =
  /\b(?:the (?:studio|project)['’]s own|project[- ]owned|^ours$|our own|original work of the project|RMH Studios \(original\)|same terms as the repository|drawn in code|no outside source|in-house|machine-made|not a third-party work|owner['’]s own)/i;

// ─────────────────────────────── kinds ───────────────────────────────

const EXT_KIND: [RegExp, CreditKind][] = [
  [/\.(?:woff2?|ttf|otf)\b/i, 'fonts'],
  [/\.(?:glb|gltf|mdl|obj|fbx|vtx|vvd|phy|usdz)\b/i, 'models'],
  [/\.(?:mp3|ogg|wav|flac|m4a|opus|sfz)\b/i, 'sounds'],
  [/\.(?:webp|png|jpe?g|gif|avif|svg|mp4|webm|tiff?|hdr|exr)\b/i, 'pictures'],
  [/\.(?:json|bin|gz|csv|topojson|geojson)\b/i, 'data'],
];
const CODE_EXT = /\.(?:[cm]?[jt]sx?|glsl|frag|vert|wgsl|css|py|go)\b/i;
const PICTURE_WORDS =
  /\b(?:portraits?|plates?|pictures?|photo(?:graph)?s?|prints?|drawings?|textures?|images?|engravings?|maps? of)\b/i;
const DATA_WORDS = /\b(?:coastlines?|map data|raster tiles|base map|dataset|metadata)\b/i;

function kindOf(name: string, headers: string[], record: string, licence: string, source: string): CreditKind {
  for (const [pattern, kind] of EXT_KIND) if (pattern.test(name)) return kind;
  const first = (headers[0] ?? '').toLowerCase();
  if (/^(?:family|font|face|wordmark)\b/.test(first)) return 'fonts';
  if (first === 'source') return 'data';
  if (/\bfonts?\b|\/fonts\//i.test(record)) return 'fonts';
  if (/\/models\//.test(record)) return 'models';
  if (/\/(?:music|audio|sounds?)\//.test(record)) return 'sounds';
  if (/\b(?:bgm|sfx|sample library)\b/i.test(name)) return 'sounds';
  if (/\b(?:typeface|font)\b|@fontsource/i.test(`${name} ${source}`)) return 'fonts';
  if (/^ODbL|terms of use|^facts/i.test(licence) || DATA_WORDS.test(name)) return 'data';
  if (PICTURE_WORDS.test(name)) return 'pictures';
  if (CODE_EXT.test(name) || /^(?:MIT|Apache|BSD|ISC|Zlib|Unlicense)/.test(licence)) return 'code';
  if (/\b(?:shader|code|script|library|algorithm|function)\b/i.test(name)) return 'code';
  for (const [pattern, kind] of EXT_KIND) if (pattern.test(source)) return kind;
  return 'pictures';
}

/** A font's own page: Fontsource for a package, the Google Fonts tree for an `ofl/` path. */
function fontPage(text: string): string | undefined {
  const pkg = /@fontsource(?:-variable)?\/([a-z0-9-]+)/.exec(text);
  if (pkg) return `https://fontsource.org/fonts/${pkg[1]}`;
  const ofl = /\bofl\/([a-z0-9]+)/.exec(text);
  if (ofl) return `https://github.com/google/fonts/tree/main/ofl/${ofl[1]}`;
  return undefined;
}

/** A name that is only an address ("https://www.pexels.com/photo/18441167/") reads as "Pexels photo 18441167". */
function nameFromUrl(url: string): string {
  try {
    const u = new URL(url);
    const host = u.hostname.replace(/^www\./, '').split('.')[0];
    const parts = u.pathname.split('/').filter(Boolean);
    const what = parts.length > 1 ? parts[0] : '';
    return [host.charAt(0).toUpperCase() + host.slice(1), what, parts.at(-1) ?? ''].filter(Boolean).join(' ');
  } catch {
    return url;
  }
}

// ─────────────────────────────── parsing ───────────────────────────────

function cells(line: string): string[] {
  const body = line.trim().replace(/^\|/, '').replace(/\|$/, '');
  const out: string[] = [];
  let cur = '';
  let tick = false;
  for (let i = 0; i < body.length; i++) {
    const ch = body[i];
    if (ch === '\\' && body[i + 1] === '|') {
      cur += '|';
      i++;
    } else if (ch === '`') {
      tick = !tick;
      cur += ch;
    } else if (ch === '|' && !tick) {
      out.push(cur.trim());
      cur = '';
    } else cur += ch;
  }
  out.push(cur.trim());
  return out;
}

const SEPARATOR = /^\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/;

interface Roles {
  name: number;
  author: number;
  licence: number;
  link: number;
  source: number;
}

function roles(headers: string[]): Roles {
  const h = headers.map((x) => plain(x).toLowerCase());
  const find = (re: RegExp) => h.findIndex((x) => re.test(x));
  let name = find(/^(?:exact )?title$|^work$|^source face$/);
  if (name < 0) name = h[0] === '#' && h.length > 1 ? 1 : 0;
  return {
    name,
    author: find(/author|creator|photographer|designer|credit line/),
    licence: find(/licen[cs]e|terms/),
    link: find(/^(?:link|url|source url)$|page$|^taken from$/),
    source: find(/^source|package|title \/ creator/),
  };
}

/** A licence named in brackets in the nearest heading: "## silk/ — ambientCG (CC0)". */
function headingLicence(heading: string): string | null {
  const m = /\(([^)]*)\)\s*$/.exec(heading);
  if (!m) return null;
  return LICENCES.some(([pattern]) => pattern.test(m[1].trim())) ? m[1] : null;
}

interface Raw extends Omit<CreditRow, 'r'> {
  record: string;
}

const JOINT_LICENCE = /Pexels License|Unsplash License|Public domain|No known restrictions|Not copyrighted|CC0|CC BY/i;

export function parseMarkdown(record: string, text: string): Raw[] {
  const lines = text.split('\n');
  const rows: Raw[] = [];
  let heading = '';
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (/^#{1,6}\s/.test(line)) heading = line.replace(/^#+\s*/, '');
    if (!line.trim().startsWith('|') || !SEPARATOR.test(lines[i + 1] ?? '')) continue;
    const headers = cells(line);
    const role = roles(headers);
    const fallbackLicence = role.licence < 0 ? headingLicence(heading) : null;
    let j = i + 2;
    for (; j < lines.length && lines[j].trim().startsWith('|'); j++) {
      if (role.licence < 0 && !fallbackLicence) continue;
      const row = cells(lines[j]);
      const at = (k: number) => (k >= 0 ? (row[k] ?? '') : '');
      const licenceCell = role.licence >= 0 ? at(role.licence) : (fallbackLicence ?? '');
      let name = plain(at(role.name));
      if (/^https?:\/\/\S+$/.test(name)) name = nameFromUrl(name);
      const authorCell = at(role.author);
      const sourceCell = at(role.source >= 0 && role.source !== role.name ? role.source : -1);
      // "As above", "as ancestor-x.webp": a second file of a work already listed.
      if (EMPTY.test(name) || EMPTY.test(plain(licenceCell)) || /^as\s/i.test(plain(licenceCell))) continue;
      if (OWN_WORK.test(plain(licenceCell)) || OWN_WORK.test(plain(authorCell)) || OWN_WORK.test(plain(sourceCell)))
        continue;
      // "Author and licence" holds both: the licence starts at the first licence name in it.
      const joint = /author and licen/i.test(headers[role.licence] ?? '');
      const jointAt = joint ? plain(licenceCell).search(JOINT_LICENCE) : -1;
      const { l, lu } = shortLicence(jointAt > 0 ? plain(licenceCell).slice(jointAt) : licenceCell);
      let author = plain(authorCell);
      if (jointAt > 0) author = author.slice(0, jointAt).replace(/[\s.;,]+$/, '');
      author = author
        .replace(/\(\s*talk\s*\)/gi, '')
        // Addresses belong in the source link, not in the author's name.
        .replace(/\(\s*file [^)]*\)/gi, '')
        .replace(/https?:\/\/\S+/g, '')
        .replace(/\s+/g, ' ')
        .replace(/[\s.,;:]+$/, '')
        .trim();
      if (EMPTY.test(author) || /^as above$/i.test(author)) author = '';
      if (!author && !/^ofl\//.test(plain(sourceCell))) author = plain(sourceCell).split(/[;(]/)[0].trim();
      // "## silk/ — ambientCG (CC0)": the maker named in the heading.
      const headed = heading.replace(/\([^)]*\)\s*$/, '').split(/\s[—–]\s/);
      if (!author && headed.length > 1) author = headed.at(-1)?.trim() ?? '';
      const kind = kindOf(name, headers.map(plain), record, l, plain(sourceCell));
      const link =
        urls(at(role.link))[0] ??
        urls(sourceCell)[0] ??
        urls(authorCell)[0] ??
        urls(at(role.name))[0] ??
        row.flatMap((c, k) => (k === role.licence ? [] : urls(c)))[0] ??
        (kind === 'fonts' ? fontPage(row.join(' ')) : undefined);
      // A table keyed by slot id ("pg-home-hero") names the work by its page instead.
      if (/^id$/i.test(plain(headers[0] ?? '')) && link) name = nameFromUrl(link);
      rows.push({
        record,
        k: kind,
        n: cut(name, MAX.n),
        a: cut(author, MAX.a),
        l,
        ...(lu ? { lu } : {}),
        ...(link ? { u: link } : {}),
      });
    }
    i = j - 1;
  }
  return rows;
}

/** RMH Music's generated record: `== title ==` blocks with Author, Licence and Source lines. */
function parseTextBlocks(record: string, text: string): Raw[] {
  const rows: Raw[] = [];
  for (const block of text.split(/^== /m).slice(1)) {
    const title = block.split(' ==')[0].trim();
    const field = (name: string) => new RegExp(`^${name}:\\s*(.+)$`, 'm').exec(block)?.[1].trim() ?? '';
    const licence = field('Licence');
    if (!licence || OWN_WORK.test(licence)) continue;
    const { l, lu } = shortLicence(licence);
    const source = urls(field('Source'))[0];
    rows.push({
      record,
      k: 'sounds',
      n: cut(title, MAX.n),
      a: cut(field('Author'), MAX.a),
      l,
      ...(lu ? { lu } : {}),
      ...(source ? { u: source } : {}),
    });
  }
  return rows;
}

export function recordFiles(root = ROOT): string[] {
  const listed = execFileSync(
    'git',
    ['-c', 'core.quotepath=false', 'ls-files', '--cached', '--others', '--exclude-standard'],
    {
      cwd: root,
      encoding: 'utf8',
      maxBuffer: 64 * 1024 * 1024,
    },
  )
    .split('\n')
    .filter((f) => RECORD_NAME.test(f) && !NOT_SHIPPED.some((re) => re.test(f)));
  return [...new Set([...listed, ...EXTRA_RECORDS])].sort();
}

const KIND_ORDER: readonly CreditKind[] = CREDIT_KINDS;

/** Names sort by their first word, past any opening quote or bracket. */
const sortKey = (name: string) => name.replace(/^[\s"“'‘[(]+/, '');

export function collectCredits(root = ROOT): { records: string[]; rows: CreditRow[] } {
  const raw: Raw[] = [];
  for (const file of recordFiles(root)) {
    let text: string;
    try {
      text = readFileSync(join(root, file), 'utf8');
    } catch {
      continue; // listed by git but deleted in the working tree
    }
    raw.push(...(file.endsWith('.txt') ? parseTextBlocks(file, text) : parseMarkdown(file, text)));
  }
  const seen = new Set<string>();
  const unique = raw.filter((row) => {
    const key = [row.k, row.n, row.a, row.l, row.u ?? ''].join('\u0000');
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
  unique.sort(
    (x, y) =>
      KIND_ORDER.indexOf(x.k) - KIND_ORDER.indexOf(y.k) ||
      sortKey(x.n).localeCompare(sortKey(y.n), 'en') ||
      x.n.localeCompare(y.n, 'en') ||
      x.a.localeCompare(y.a, 'en') ||
      x.record.localeCompare(y.record, 'en'),
  );
  const records = [...new Set(unique.map((row) => row.record))].sort();
  const rows = unique.map(({ record, ...row }) => ({ ...row, r: records.indexOf(record) }));
  return { records, rows };
}

export function renderCredits(root = ROOT): string {
  const { records, rows } = collectCredits(root);
  const chunks: CreditRow[][] = [];
  for (let i = 0; i < rows.length; i += CHUNK) chunks.push(rows.slice(i, i + CHUNK));
  return [
    '// GENERATED by scripts/gen-credits.ts from the CREDITS.md and SOURCES.md records beside the assets.',
    '// Do not edit. Run `pnpm credits:gen` after changing a record; components/credits/__tests__/credits-gen.test.ts',
    '// fails while this file is stale.',
    '',
    "import type { CreditRow } from './credit-types';",
    '',
    '/** The records the rows came from, repository-relative. */',
    `export const CREDIT_RECORDS: readonly string[] = ${JSON.stringify(records, null, 1).replace(/\n\s*/g, ' ')};`,
    '',
    // TypeScript types an array literal as the union of its elements, and past about a thousand object literals that
    // union is too complex to represent (TS2590), so the rows are written in parts of CHUNK and joined.
    ...chunks.flatMap((part, i) => [
      `const ROWS_${i}: readonly CreditRow[] = [`,
      ...part.map((row) => `  ${JSON.stringify(row)},`),
      '];',
      '',
    ]),
    '/** One row per third-party work: kind, name, author, licence, licence page, source page, record. */',
    `export const CREDIT_ROWS: readonly CreditRow[] = [${chunks.map((_, i) => `...ROWS_${i}`).join(', ')}];`,
    '',
  ].join('\n');
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const out = join(ROOT, OUT);
  const next = renderCredits();
  if (process.argv.includes('--check')) {
    let now = '';
    try {
      now = readFileSync(out, 'utf8');
    } catch {
      /* missing */
    }
    if (now !== next) {
      console.error(`${OUT} is stale. Run \`pnpm credits:gen\`.`);
      process.exit(1);
    }
    console.log(`${OUT} is current.`);
  } else {
    writeFileSync(out, next);
    const { rows } = collectCredits();
    const counts = Object.fromEntries(KIND_ORDER.map((k) => [k, rows.filter((r) => r.k === k).length]));
    console.log(`Wrote ${OUT}: ${rows.length} rows ${JSON.stringify(counts)}, ${Buffer.byteLength(next)} B`);
  }
}
