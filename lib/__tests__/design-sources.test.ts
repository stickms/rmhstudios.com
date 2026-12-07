import { describe, it, expect } from 'vitest';
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { classifyFiles } from '../../.github/scripts/classify-change.mjs';

/**
 * Design sources (SR1 to SR7, stated in docs/design-sources.md, section 1).
 *
 * A redesign starts from the shelf of references and asset libraries in `docs/design-sources.md`, and every asset
 * arrives with a record of where it came from and under what licence. Three things here are mechanical enough to hold in
 * a gate; the rest of the rule is a reviewer's job.
 *
 * 1. The shelf is honest. Every row names a source, a link, what it offers, a licence, a note and one of five uses:
 *
 *      ship       may be committed and served; no credit line is owed
 *      credit     may be committed and served with a row in a provenance file (and its licence text where one is owed)
 *      per item   every item carries its own licence: read it and record it for the item you take
 *      ask        a restricted, custom or missing licence: not without the owner
 *      look       a reference. Nothing from it is committed or served
 *
 *    A `ship` or `credit` row's licence cell is written in short names: every part of it, split at semicolons and
 *    commas, starts with a licence this file knows to be permissive (`PERMISSIVE`), and no part names a restriction or
 *    a price (`RESTRICTED`). A licence that is neither is `ask` until someone has read it and a reviewer has agreed to
 *    add its name here. The shelf has at least 100 rows, lists no source twice (by name or by address) and lists the
 *    Awwwards MCP as `look`. Every table row of the guide whose first cell is a link is a shelf row, so a row cannot
 *    leave the checked region by a moved heading, an indent or a quote mark. Section 1 of the guide states SR1 to SR7,
 *    each once: the documents that cite a rule by its id point at something.
 *
 * 2. No asset arrives without a record (SR4). An asset folder is a directory of `public/`, or, under the shared roots
 *    in `ASSET_ROOTS`, each directory one level down; files loose in `public/` or in a shared root count as the folder
 *    they sit in. A folder has a record when a tracked file named CREDITS, SOURCES, ASSET_SOURCES or ATTRIBUTION
 *    (bare, or `.md` / `.txt`) sits in it, or in every one of its sub-folders, or when `RECORDED_BY` names a document
 *    that covers it. A README or a library's own LICENSE file is not a record: it may be one, and then `RECORDED_BY`
 *    says so. The gate checks that a record exists, not that it is complete or true: a reviewer reads it. Assets
 *    outside `public/` (`app/fonts`, a feature's own folder, the R2 channels) are not seen here.
 *
 *    Folders that had no record on 2026-12-06 are in `asset-provenance-baseline.json`, each with the number of files
 *    it held. The list only shrinks, and no number grows:
 *     - a folder without a record that is not listed fails: add `CREDITS.md` to it (source, author, licence, link,
 *       date, what was changed), including when the work is the project's own or machine-made, which the file says;
 *     - a listed folder that holds more files than its number fails the same way: the new files start its record.
 *       The record says plainly which older files nobody has checked yet;
 *     - a listed folder that holds fewer files fails until its number is lowered, so the room cannot be refilled;
 *     - a listed folder that has gained a record, or is gone, fails until its line is deleted.
 *    One file swapped for another in a listed folder is not seen.
 *
 * 3. A pull request that changes only the guide or a credits document this gate reads still runs the tests in CI
 *    (`.github/scripts/classify-change.mjs`).
 *
 * 4. The Awwwards MCP is started at one exact version. `.mcp.json` is committed, so it runs on every machine that
 *    opens the repository; a bare package name, a tag or a range there would run whatever was published last. The
 *    guide names the same version, so the two are raised together.
 */
const root = join(__dirname, '..', '..');
const GUIDE = 'docs/design-sources.md';
const BASELINE = 'lib/__tests__/asset-provenance-baseline.json';

const read = (file: string) => readFileSync(join(root, file), 'utf8');

const USES = ['ship', 'credit', 'per item', 'ask', 'look'] as const;
type Use = (typeof USES)[number];

/**
 * Licences a `ship` or `credit` row may carry, by the short name the shelf writes. A part of a licence cell (parts are
 * split at semicolons and commas) must start with one, and the name must end there: "MIT-style" and "CC BY-SA" are not on this list. The named ones at the end
 * are not open-source licences; each was read at its source and allows use on a site that takes payments. Adding a
 * name here is a reviewed decision.
 */
const PERMISSIVE =
  /^(MIT(-0)?|ISC|0BSD|BSD([- ][23]-Clause)?|Zlib|Apache[- ]2\.0|(The )?Unlicense|CC0([- ]1\.0)?|CC[- ]BY([- ][1-4]\.0)?|(SIL )?OFL([- ]1\.1)?|UFL([- ]1\.0)?|Public domain|Not copyrighted|Pexels License|Unsplash License|Lottie Simple License|Webflow standard no-charge licence)(?![-\w])/i;

/** A licence that limits commercial use or copying, forces its own terms on derived work, has a price, or is not known. */
const RESTRICTED =
  /non[- ]?commercial|\b(not for|no) commercial|commercial use (is |are )?(prohibited|forbidden|not |requires|needs)|\bNC\b|share-?alike|\bSA\b|\bND\b|no[- ]?deriv|ODbL|\bL?A?GPL|copyleft|SSPL|BUSL|Commons Clause|Prosperity|Hippocratic|proprietary|all rights reserved|personal (and \w+ )?(use|projects)|educational|editorial|non-free|\bpaid\b|\bpro\b|\bpremium\b|\btiers?\b|per seat|subscription|\bonly\b|\bcustom\b|\bbut\b|\bexcept|\bunless\b|-style\b|-based\b|unknown|unclear|unlicensed|no licen[sc]e|not read/i;

/** True when a licence cell may be marked `ship` or `credit`. */
const permissive = (licence: string) =>
  !RESTRICTED.test(licence) && licence.split(/[;,]/).every((part) => PERMISSIVE.test(part.trim()));

type Row = {
  name: string;
  url: string;
  offers: string;
  licence: string;
  use: string;
  note: string;
  cells: number;
  line: number;
};

const guideLines = () => read(GUIDE).split(/\r?\n/);

/** Table rows of the guide's shelf: from the `## 4.` heading to the next `## ` heading. */
function shelf(): Row[] {
  const lines = guideLines();
  const start = lines.findIndex((l) => /^## 4\. /.test(l));
  const end = lines.findIndex((l, i) => i > start && /^## /.test(l));
  const rows: Row[] = [];
  if (start === -1) return rows;
  for (let i = start + 1; i < (end === -1 ? lines.length : end); i += 1) {
    const line = lines[i];
    if (!line.startsWith('|') || /^\|[\s:|-]+$/.test(line) || /^\|\s*Source\s*\|/.test(line)) continue;
    const cells = line
      .replace(/^\||\|\s*$/g, '')
      .split(/(?<!\\)\|/)
      .map((c) => c.trim());
    const link = /^\[([^\]]+)\]\((\S+)\)$/.exec(cells[0] ?? '');
    rows.push({
      name: link?.[1] ?? cells[0] ?? '',
      url: link?.[2] ?? '',
      offers: cells[1] ?? '',
      licence: cells[2] ?? '',
      use: (cells[3] ?? '').replace(/^`|`$/g, ''),
      note: cells[4] ?? '',
      cells: cells.length,
      line: i + 1,
    });
  }
  return rows;
}

const at = (r: Row) => `${GUIDE}:${r.line} (${r.name})`;
const sameSite = (url: string) =>
  url
    .toLowerCase()
    .replace(/^https:\/\/(www\.)?/, '')
    .replace(/\/$/, '');

describe('SR — the shelf of design sources', () => {
  const rows = shelf();

  it('is found, and is a shelf rather than a stub', () => {
    expect(rows.length).toBeGreaterThanOrEqual(100);
  });

  it('every table row of the guide that starts with a link is a shelf row', () => {
    // A heading moved into the middle of section 4, an indented or quoted row, or a bold first cell would otherwise
    // leave a row on the page and out of every check below.
    const linkRows = guideLines().filter((l) => /^[>\s]*\|[\s*_]*\[[^\]]+\]\(/.test(l)).length;
    expect(rows.length, `${GUIDE}: ${linkRows} link rows, ${rows.length} inside section 4 at column 0`).toBe(linkRows);
  });

  it('every row is a linked source, what it offers, a licence, a use and a note', () => {
    const bad = rows
      .filter((r) => r.cells !== 5 || !/^https:\/\//.test(r.url) || !r.offers || !r.licence || !r.note)
      .map(at);
    expect(bad, 'Rows are `| [Name](https://…) | Offers | Licence | Use | Notes |`, with no cell empty').toEqual([]);
  });

  it('every use is one of ship, credit, per item, ask, look', () => {
    const bad = rows.filter((r) => !USES.includes(r.use as Use)).map((r) => `${at(r)}: "${r.use}"`);
    expect(bad).toEqual([]);
  });

  it('no source is listed twice', () => {
    const seen = new Set<string>();
    const twice: string[] = [];
    for (const r of rows) {
      // A source named after its own address (Hoverstat.es) gives one key, not two.
      for (const key of new Set([r.name.toLowerCase(), sameSite(r.url)])) {
        if (seen.has(key)) twice.push(at(r));
        seen.add(key);
      }
    }
    expect(twice).toEqual([]);
  });

  it('a ship or credit row carries only licences known to be permissive, and no restriction', () => {
    const bad = rows
      .filter((r) => r.use === 'ship' || r.use === 'credit')
      .filter((r) => !permissive(r.licence))
      .map((r) => `${at(r)}: "${r.licence}" is marked "${r.use}"`);
    expect(
      bad,
      'Write the licence in short names, one per part, parts split by semicolons ("MIT code; CC0 models"). A ' +
        'restricted, custom or unread licence is "ask" (or "per item", or "look"). A custom licence that was read and ' +
        'allows this use joins PERMISSIVE in lib/__tests__/design-sources.test.ts, in review (SR5).',
    ).toEqual([]);
  });

  it('the licence check refuses the wordings that would slip a restriction through', () => {
    for (const licence of [
      'MIT',
      'OFL-1.1 fonts; MIT build code',
      'Apache-2.0 (`@theatre/core`)',
      'CC0-1.0',
      'CC-BY-4.0',
      'Public Domain',
      'Not copyrighted in the US (NASA media guidelines apply)',
    ]) {
      expect(permissive(licence), licence).toBe(true);
    }
    for (const licence of [
      'CC BY-SA 4.0',
      'CC BY-NC 4.0',
      'MIT-style custom licence',
      'MIT with the Commons Clause',
      'Hippocratic License (MIT-based)',
      'JSON License (MIT, "shall be used for Good, not Evil")',
      'MIT code; commercial use prohibited for the art',
      'CC BY 4.0; commercial use requires a paid licence',
      'CC0 previews; Pro packs paid',
      'MIT code; personal and educational use only for assets',
      'CC0 for most; some non-free',
      'MIT, but not for resale',
      'CC0 previews, Pro packs paid',
      'MIT code, Envato Elements art',
      'MIT, plus a paid licence for commercial use',
      'CC BY 4.0, commercial use needs a licence',
      'CC BY 4.0 for personal projects, paid for commercial',
      'CC0 (free tier), Pro tier per seat',
      'Public domain in the US only',
      'CC BY 4.0, or a paid licence without credit',
      'Not public domain',
      'Pixabay Content Licence',
      'Remix Icon License v1.0',
    ]) {
      expect(permissive(licence), licence).toBe(false);
    }
  });

  it('the Awwwards MCP is on the shelf as a reference', () => {
    const row = rows.find((r) => /awwwards[- ]mcp/i.test(r.name));
    expect(row, `${GUIDE} lists the Awwwards MCP`).toBeDefined();
    expect(row?.use).toBe('look');
  });

  it('the committed MCP config pins the Awwwards MCP to one exact version, the one the guide names', () => {
    const config = JSON.parse(read('.mcp.json')) as {
      mcpServers?: Record<string, { command: string; args: string[] }>;
    };
    const server = config.mcpServers?.awwwards;
    expect(server, '.mcp.json configures a server named awwwards').toBeDefined();
    const launch = [server?.command, ...(server?.args ?? [])].join(' ');
    // Every mention of the package in the launch line carries an exact version: no bare name, tag or range.
    const mentions = [...launch.matchAll(/awwwards-mcp(?:@([^\s'"]*))?/g)].map((m) => m[1] ?? '');
    expect(mentions.length, '.mcp.json starts awwwards-mcp').toBeGreaterThan(0);
    const unpinned = mentions.filter((version) => !/^\d+\.\d+\.\d+$/.test(version));
    expect(unpinned, '.mcp.json names awwwards-mcp without an exact version').toEqual([]);
    const pinned = [...new Set(mentions)];
    expect(pinned.length, '.mcp.json names more than one version of awwwards-mcp').toBe(1);
    const inGuide = [...new Set([...read(GUIDE).matchAll(/awwwards-mcp@(\d+\.\d+\.\d+)/g)].map((m) => m[1]))];
    expect(inGuide, `${GUIDE} section 2 names the version .mcp.json pins, and no other`).toEqual(pinned);
  });

  it('the guide states SR1 to SR7, each once, and cites no other', () => {
    const text = read(GUIDE);
    const stated = [...text.matchAll(/^- (SR\d+)\. \*\*/gm)].map((m) => m[1]);
    expect(stated).toEqual(['SR1', 'SR2', 'SR3', 'SR4', 'SR5', 'SR6', 'SR7']);
    const cited = [...new Set(text.match(/\bSR\d+\b/g) ?? [])].filter((id) => !stated.includes(id));
    expect(cited, `${GUIDE} cites a rule that section 1 does not state`).toEqual([]);
  });
});

/** Roots whose children are separate bodies of work; every other directory of `public/` is one body. */
const ASSET_ROOTS = ['images', 'sprites', 'textures', 'music', 'models', 'fonts', 'vendor'];

const RECORD = /^(credits|sources|asset_sources|attribution)(\.(md|txt))?$/i;

/**
 * Folders whose record is a named document rather than a file the pattern above knows: a README that states source
 * and licence, a credits document under `docs/`, or the licence file of a library that is the folder's whole content.
 * The document must exist and, when it lives outside the folder, must name the folder. A document that covers only
 * part of a folder does not go here: the folder stays in the baseline until its record is whole.
 */
const RECORDED_BY: Record<string, string> = {
  'public/balatro': 'public/balatro/engine/LICENSE.txt',
  'public/fonts/web': 'public/fonts/web/README.md',
  'public/sprites/altair': 'docs/game-art-credits.md',
  'public/sprites/void-breaker': 'docs/void-breaker/ASSET_SOURCES.md',
  'public/vendor/basic-pitch': 'public/vendor/basic-pitch/README.md',
  'public/vendor/pdfjs': 'public/vendor/pdfjs/README.md',
};

function gitFiles(...flags: string[]): string[] {
  return execFileSync('git', ['-c', 'core.quotepath=false', 'ls-files', ...flags, 'public'], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  })
    .split('\n')
    .filter(Boolean);
}

/** The asset folder a file under `public/` belongs to, and the file's path inside it. */
function place(file: string): [folder: string, inside: string] {
  const parts = file.split('/');
  const depth = Math.min(ASSET_ROOTS.includes(parts[1]) ? 3 : 2, parts.length - 1);
  return [parts.slice(0, depth).join('/'), parts.slice(depth).join('/')];
}

/** Asset folder → its files. Untracked files count, so a folder cannot hide by not being added yet. */
function assetFolders(): Map<string, string[]> {
  const folders = new Map<string, string[]>();
  for (const file of gitFiles('--cached', '--others', '--exclude-standard')) {
    const [folder, inside] = place(file);
    folders.set(folder, [...(folders.get(folder) ?? []), inside]);
  }
  return folders;
}

/** Tracked record files only: an untracked CREDITS.md would pass here and fail in CI. */
function trackedRecords(): Map<string, string[]> {
  const records = new Map<string, string[]>();
  for (const file of gitFiles('--cached')) {
    const [folder, inside] = place(file);
    const parts = inside.split('/');
    if (parts.length <= 2 && RECORD.test(parts[parts.length - 1])) {
      records.set(folder, [...(records.get(folder) ?? []), inside]);
    }
  }
  return records;
}

/** Folders without a record → how many files each holds. */
function unrecorded(): Map<string, number> {
  const records = trackedRecords();
  const missing = new Map<string, number>();
  for (const [folder, files] of [...assetFolders()].sort(([a], [b]) => (a < b ? -1 : 1))) {
    if (RECORDED_BY[folder]) continue;
    const found = records.get(folder) ?? [];
    if (found.some((r) => !r.includes('/'))) continue;
    // No record in the folder itself: every sub-folder must carry its own, and nothing may sit loose.
    const subs = new Set(files.map((f) => (f.includes('/') ? f.split('/')[0] : '')));
    const bySub = subs.size > 0 && [...subs].every((sub) => sub !== '' && found.some((r) => r.startsWith(`${sub}/`)));
    if (!bySub) missing.set(folder, files.length);
  }
  return missing;
}

describe('SR4 — an asset folder has a record of where it came from', () => {
  const baseline: Record<string, number> = JSON.parse(read(BASELINE)).folders;
  const missing = unrecorded();
  const how =
    `Add a tracked CREDITS.md to the folder: source, author, licence, link, date and what was changed (${GUIDE}, ` +
    'SR4). Original and machine-made work is recorded the same way. A README does not count.';

  it('finds the asset folders at all', () => {
    expect(assetFolders().size).toBeGreaterThan(20);
  });

  it('every document that stands in for a record exists and names its folder', () => {
    const bad = Object.entries(RECORDED_BY).filter(([folder, doc]) => {
      if (!existsSync(join(root, doc))) return true;
      return !doc.startsWith(`${folder}/`) && !read(doc).includes(folder.replace(/^public/, ''));
    });
    expect(bad.map(([folder, doc]) => `${folder} → ${doc}`)).toEqual([]);
  });

  it('a change to a document this gate reads is tested in CI, not skipped as docs-only', () => {
    // .github/scripts/classify-change.mjs lets a pull request that touches only docs skip the test job.
    const docs = [GUIDE, ...Object.values(RECORDED_BY).filter((doc) => doc.startsWith('docs/'))];
    const skipped = docs.filter((doc) => !classifyFiles([doc]).checks);
    expect(skipped, 'Add these to `gateInput` in .github/scripts/classify-change.mjs').toEqual([]);
  });

  it('no new asset folder arrives without a record', () => {
    const fresh = [...missing.keys()].filter((f) => !(f in baseline));
    expect(fresh, how).toEqual([]);
  });

  it('no folder on the baseline gains files without starting its record', () => {
    const grown = [...missing]
      .filter(([folder, count]) => folder in baseline && count > baseline[folder])
      .map(([folder, count]) => `${folder}: ${baseline[folder]} files on the baseline, ${count} now`);
    expect(
      grown,
      `${how} Give the new files their rows, say which older files nobody has checked yet, and delete the folder's ` +
        `line from ${BASELINE}.`,
    ).toEqual([]);
  });

  it('the baseline only shrinks', () => {
    const stale = Object.keys(baseline).filter((f) => !missing.has(f));
    expect(stale, `These folders have a record now, or are gone: delete their lines from ${BASELINE}`).toEqual([]);
    const fewer = [...missing]
      .filter(([folder, count]) => folder in baseline && count < baseline[folder])
      .map(([folder, count]) => `${folder}: ${baseline[folder]} on the baseline, ${count} now`);
    expect(fewer, `These folders lost files: lower their numbers in ${BASELINE}`).toEqual([]);
  });
});
