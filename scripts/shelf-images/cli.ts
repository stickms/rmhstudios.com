/* eslint-disable no-console -- a command-line tool: its output is the interface */
/**
 * `pnpm shelf:search | shelf:fetch | shelf:build | shelf:check`: find a picture on a licence-checked source, take it
 * with its record, treat it from a recipe, and verify the record. See docs/design-sources.md, "Pictures from the web".
 */

import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { basename, dirname, extname, join, relative } from 'node:path';
import { parseArgs } from 'node:util';
import sharp from 'sharp';
import { fileKey, readRows, upsertRow, type CreditRow } from './credits';
import { classifyLicence } from './licence';
import { describeChanges, outputFile, validateRecipes, type Format, type Recipe } from './recipe';
import { ROOT, renderRecipe } from './render';
import { get, isSource, record, search, SOURCES, type Candidate } from './sources';

export const CACHE = join(ROOT, '.cache', 'shelf-images');
const INDEX = join(CACHE, 'index.json');
export const RECIPE_FILE = 'images.recipes.json';

/** What `shelf:fetch` keeps about a source, keyed by its `--as` path. */
export type CacheEntry = {
  source: string;
  id: string;
  file: string;
  title: string;
  author: string;
  licence: string;
  sourceLabel: string;
  pageUrl: string;
  taken: string;
};

const readIndex = (): Record<string, CacheEntry> => (existsSync(INDEX) ? JSON.parse(readFileSync(INDEX, 'utf8')) : {});

const today = () => new Date().toISOString().slice(0, 10);

/* --------------------------------- recipe discovery --------------------------------- */

export function findRecipeFiles(root = ROOT): string[] {
  const found: string[] = [];
  const walk = (dir: string) => {
    for (const e of readdirSync(dir, { withFileTypes: true })) {
      if (e.name === 'node_modules' || e.name.startsWith('.') || e.name === '_variants') continue;
      const full = join(dir, e.name);
      if (e.isDirectory()) walk(full);
      else if (e.name === RECIPE_FILE) found.push(full);
    }
  };
  for (const top of ['public', 'features']) if (existsSync(join(root, top))) walk(join(root, top));
  return found.sort();
}

export function loadRecipes(file: string): Recipe[] {
  return validateRecipes(JSON.parse(readFileSync(file, 'utf8')), relative(ROOT, file));
}

/* ------------------------------------- credits ------------------------------------- */

/** The File cell a recipe output is recorded under: `plate.webp` or `plate-*.webp`. */
export function creditCell(out: Recipe['outputs'][number], formats: Format[]): string {
  const name = basename(out.path) + (out.widths.length > 1 ? '-*' : '');
  return formats.length === 1 ? `\`${name}.${formats[0]}\`` : `\`${name}.{${formats.join(',')}}\``;
}

const defaultFormats = (out: Recipe['outputs'][number], _alpha: boolean): Format[] => out.formats ?? ['webp'];

/* -------------------------------------- commands -------------------------------------- */

const pad = (s: string, n: number) => (s.length >= n ? s : s + ' '.repeat(n - s.length));

async function cmdSearch(argv: string[]) {
  const { values } = parseArgs({ args: argv, options: { source: { type: 'string' }, q: { type: 'string' }, limit: { type: 'string', default: '20' } } });
  if (!values.source || !isSource(values.source) || !values.q) {
    throw new Error(`usage: pnpm shelf:search --source ${SOURCES.join('|')} --q "<terms>" [--limit 20]`);
  }
  const limit = Math.max(1, Math.min(50, Number(values.limit) || 20));
  const found = await search(values.source, values.q, limit);
  if (!found.length) console.log('no candidates');
  for (const c of found) {
    const verdict = classifyLicence(c.licence, c.source);
    console.log(`${verdict.ok ? 'OK    ' : 'REFUSE'} ${c.id}`);
    console.log(`  title    ${c.title}`);
    console.log(`  licence  ${c.licence || '(none stated)'}${verdict.ok ? '' : `  -> ${verdict.reason}`}`);
    console.log(`  author   ${c.author}`);
    console.log(`  size     ${c.width && c.height ? `${c.width}x${c.height}` : 'unknown'}`);
    console.log(`  page     ${c.pageUrl}`);
    console.log(`  file     ${c.fileUrl}`);
    if (c.restrictions) console.log(`  note     ${c.restrictions}`);
  }
}

const EXT = new Set(['.jpg', '.jpeg', '.png', '.webp']);

async function cmdFetch(argv: string[]) {
  const { values } = parseArgs({ args: argv, options: { source: { type: 'string' }, id: { type: 'string' }, as: { type: 'string' }, 'owner-approved': { type: 'string' } } });
  if (!values.source || !isSource(values.source) || !values.id || !values.as) {
    throw new Error(`usage: pnpm shelf:fetch --source ${SOURCES.join('|')} --id <id> --as <public/...path/name.jpg> [--owner-approved "<who, when>"]`);
  }
  const as = values.as.replace(/^\.\//, '');
  if (!/^(public|features)\/[\w./-]+$/.test(as) || !EXT.has(extname(as).toLowerCase())) {
    throw new Error(`--as must be a path under public/ or features/ ending .jpg, .png or .webp, got ${as}`);
  }
  // The licence is read again from the item's own record: a search result or a remembered id is not evidence.
  const item: Candidate = await record(values.source, values.id);
  // SR5: `--owner-approved` records the owner's decision on a share-alike (`ask`) item; nothing else is opened by it.
  const approval = values['owner-approved']?.trim();
  if (values['owner-approved'] !== undefined && !approval) throw new Error('--owner-approved needs the approval: who decided, and when');
  const verdict = classifyLicence(item.licence, item.source, { ownerApprovedShareAlike: Boolean(approval) });
  if (!verdict.ok) {
    console.error(`REFUSED ${item.source}:${item.id}\n  licence as stated: ${item.licence || '(none)'}\n  ${verdict.reason}\n  page: ${item.pageUrl}`);
    process.exitCode = 2;
    return;
  }
  if (verdict.use === 'credit' && (!item.author || item.author === 'Unknown')) {
    console.error(`REFUSED ${item.source}:${item.id}: the licence (${verdict.name}) owes a credit and the record names no author`);
    process.exitCode = 2;
    return;
  }
  if (item.restrictions) console.warn(`note: the record carries restrictions to read first: ${item.restrictions}`);

  const res = await get(item.fileUrl);
  const bytes = Buffer.from(await res.arrayBuffer());
  const meta = await sharp(bytes, { failOn: 'none' }).metadata();
  if (!meta.width || !meta.height || !['jpeg', 'png', 'webp', 'tiff'].includes(meta.format ?? '')) {
    throw new Error(`${item.fileUrl} did not download as a raster picture`);
  }
  const safe = `${item.source}-${item.id}`.replace(/\.(jpe?g|png|webp|tiff?)$/i, '').replace(/[^\w.-]+/g, '_').slice(0, 120);
  const ext = meta.format === 'jpeg' ? 'jpg' : (meta.format as string);
  const cacheFile = join(CACHE, `${safe}.${ext}`);
  mkdirSync(CACHE, { recursive: true });
  writeFileSync(cacheFile, bytes);
  const index = readIndex();
  const entry: CacheEntry = {
    source: item.source,
    id: item.id,
    file: relative(ROOT, cacheFile),
    title: item.title,
    author: item.author,
    licence: verdict.name,
    sourceLabel: item.sourceLabel,
    pageUrl: item.pageUrl,
    taken: today(),
  };
  index[as] = entry;
  writeFileSync(INDEX, `${JSON.stringify(index, null, 2)}\n`);

  const row: CreditRow = {
    file: `\`${basename(as)}\` (source, not committed)`,
    source: `${item.sourceLabel}, ${item.id}`,
    author: item.author,
    licence: `${verdict.name} (as stated: ${item.licence})${approval && /SA/.test(verdict.name) ? `; share-alike approved by ${approval}` : ''}`,
    link: item.pageUrl,
    taken: entry.taken,
    changes: 'None yet: the original is kept in .cache/shelf-images only; `pnpm shelf:build` records the treated files.',
  };
  upsertRow(join(ROOT, dirname(as)), row);
  console.log(`ok  ${item.source}:${item.id}  ${meta.width}x${meta.height}  ${(bytes.length / 1024).toFixed(0)} KB`);
  console.log(`    licence ${verdict.name}  (${verdict.use === 'credit' ? 'credit owed' : 'no credit owed'})`);
  console.log(`    cached  ${entry.file}\n    as      ${as}\n    record  ${join(dirname(as), 'CREDITS.md')}`);
}

const kb = (n: number) => `${(n / 1024).toFixed(1)} KB`;

async function cmdBuild(argv: string[]) {
  const { values } = parseArgs({ args: argv, options: { recipe: { type: 'string' } } });
  const files = values.recipe ? [join(ROOT, values.recipe)] : findRecipeFiles();
  if (!files.length) {
    console.log('no recipe files found');
    return;
  }
  const index = readIndex();
  let failed = false;
  for (const file of files) {
    const recipes = loadRecipes(file);
    for (const recipe of recipes) {
      const entry = index[recipe.source];
      if (!entry || !existsSync(join(ROOT, entry.file))) {
        console.error(`SKIP ${recipe.id}: no cached source for ${recipe.source}; run pnpm shelf:fetch --as ${recipe.source}`);
        failed = true;
        continue;
      }
      const t0 = Date.now();
      const { written, alpha } = await renderRecipe(recipe, join(ROOT, entry.file));
      console.log(`${recipe.id}  (${((Date.now() - t0) / 1000).toFixed(1)} s)`);
      for (const w of written) console.log(`  ${pad(w.file, 56)} ${pad(`${w.width}x${w.height}`, 10)} ${kb(w.bytes)}`);
      for (const out of recipe.outputs) {
        const formats = defaultFormats(out, alpha);
        upsertRow(
          join(ROOT, dirname(out.path)),
          {
            file: creditCell(out, formats),
            source: `${entry.sourceLabel}, ${entry.id}`,
            author: entry.author,
            licence: entry.licence,
            link: entry.pageUrl,
            taken: entry.taken,
            changes: describeChanges(recipe, out),
          },
          [basename(recipe.source)],
        );
      }
    }
  }
  if (failed) process.exitCode = 1;
}

export type CheckProblem = string;

/** Cheap verification: every output exists, every output has a CREDITS row. No network, no cache, no rendering. */
export function check(root = ROOT, files = findRecipeFiles(root)): { problems: CheckProblem[]; recipes: number; outputs: number } {
  const problems: CheckProblem[] = [];
  let recipes = 0;
  let outputs = 0;
  for (const file of files) {
    let list: Recipe[];
    try {
      list = validateRecipes(JSON.parse(readFileSync(file, 'utf8')), relative(root, file));
    } catch (e) {
      problems.push((e as Error).message);
      continue;
    }
    for (const recipe of list) {
      recipes += 1;
      for (const out of recipe.outputs) {
        outputs += 1;
        const dir = join(root, dirname(out.path));
        const rows = readRows(dir);
        // WebP carries alpha, so one set covers opaque and cut-out pictures alike.
        const sets: Format[][] = [out.formats ?? ['webp']];
        const complete = sets.some((set) => out.widths.every((w) => set.every((f) => existsSync(join(root, outputFile(out, w, f))))));
        if (!complete) {
          const missing = out.widths.flatMap((w) => (sets[0] as Format[]).map((f) => outputFile(out, w, f))).filter((rel) => !existsSync(join(root, rel)));
          problems.push(`${recipe.id}: missing output ${missing.join(', ')}`);
        }
        const prefix = `${basename(out.path)}${out.widths.length > 1 ? '-*' : ''}.`;
        const row = rows.find((r) => fileKey(r.file).startsWith(prefix));
        if (!row) problems.push(`${recipe.id}: ${join(dirname(out.path), 'CREDITS.md')} has no row for ${prefix}webp`);
        else if (!row.licence || !row.link || !row.author) problems.push(`${recipe.id}: CREDITS row for ${prefix}webp lacks a licence, author or link`);
      }
    }
  }
  return { problems, recipes, outputs };
}

function cmdCheck() {
  const { problems, recipes, outputs } = check();
  if (problems.length) {
    console.error(problems.join('\n'));
    process.exitCode = 1;
    return;
  }
  console.log(`shelf:check ok: ${recipes} recipes, ${outputs} outputs, every one recorded`);
}

async function main() {
  const [cmd, ...rest] = process.argv.slice(2);
  switch (cmd) {
    case 'search':
      return cmdSearch(rest);
    case 'fetch':
      return cmdFetch(rest);
    case 'build':
      return cmdBuild(rest);
    case 'check':
      return cmdCheck();
    default:
      throw new Error('usage: cli.ts search|fetch|build|check');
  }
}

if (process.argv[1] && /shelf-images[\\/]cli\.(ts|js)$/.test(process.argv[1])) {
  main().catch((e) => {
    console.error(e instanceof Error ? e.message : e);
    process.exit(1);
  });
}
