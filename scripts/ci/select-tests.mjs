#!/usr/bin/env node
/**
 * Which unit-test files a pull request has to run (ci-checks.yml `test` job, `test-scope: affected`).
 *
 *   BASE_SHA=<sha> node scripts/ci/select-tests.mjs [--out <file>]
 *   CHANGED_FILES=lib/a.ts,components/b.tsx node scripts/ci/select-tests.mjs   # try a diff locally
 *
 * Prints, and writes to GITHUB_OUTPUT when it is set, `mode`:
 *   all   run the whole suite: something global changed, or the diff could not be read
 *   some  run the files listed in --out (one path per line)
 *   none  nothing a unit test can observe changed
 *
 * The answer must never be smaller than the truth, so every doubt widens it:
 *
 * 1. A change to anything every test depends on (the install, the Vitest/Vite/TypeScript configuration, the
 *    workflows, the global setup and everything it imports, the Prisma schema whose client lives in node_modules)
 *    runs everything (`GLOBAL`).
 * 2. Otherwise the selection is every test file that reaches a changed file through the import graph. The graph is
 *    read from the sources on disk (generated files included), not from git, with the suite's own resolution: the
 *    `@/` and `@features/` paths, the aliases in vitest.aliases.mjs, extensionless and `.js`-for-`.ts` specifiers,
 *    `index` files and `?raw`-style queries. Static and dynamic imports, re-exports, `require`, `vi.mock` targets,
 *    `new URL(…, import.meta.url)` and `import.meta.glob` (expanded over the files on disk) are edges. A template
 *    import (`import(\`../features/${id}/feature\`)`) is expanded the way Vite does, as a glob; a computed one that
 *    cannot be (`import(name)`) makes its module unknowable, which is treated like reading the repository (3).
 *    A specifier that resolves to no file (a deleted module) still matches the changed path it named.
 * 3. Plus every test that can reach a module which reads the repository as data, at any depth: the import graph
 *    cannot see a file opened with `readFileSync`, listed with `readdirSync`/`globSync`, or a command run with
 *    `execSync`/`spawnSync`, so those tests run whatever changed. The detection is a pattern, like
 *    vitest.config.ts's NEEDS_OWN_REGISTRY, so a new such test is caught by itself (`READS_REPOSITORY`).
 * 4. Plus every changed test file itself.
 *
 * What it does not see is a test whose outcome depends on a file neither imported nor read by any module it
 * reaches (an environment variable, the clock). main, the nightly run and the run after a promoted merge
 * (deploy.yml) still run the whole suite, so a miss here is caught there, after the merge, not never.
 */
import { execFileSync } from 'node:child_process';
import { appendFileSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

/** A change to any of these can change the outcome of any test: run everything. */
export const GLOBAL = [
  /(^|\/)package\.json$/,
  /^pnpm-lock\.yaml$/,
  /^pnpm-workspace\.yaml$/,
  /^\.npmrc$/,
  /^\.nvmrc$/,
  /^patches\//,
  /^vitest[^/]*\.(ts|mts|mjs|js|cjs|json)$/,
  /^vite[^/]*\.(ts|mts|mjs|js|cjs)$/,
  /^tsconfig[^/]*\.json$/,
  /^(i18n-runtime-aliases|framer-motion-internals)\.mjs$/,
  /^\.github\//,
  /^scripts\/ci\/select-tests\.mjs$/,
  /^scripts\/vitest-global-gen\.ts$/,
  /^testing\/[^/]*\.(ts|tsx|mts|mjs|js)$/,
  /(^|\/)(setup|vitest\.setup|test-setup)\.(ts|tsx|mts|mjs|js)$/,
  /^prisma\/schema\//,
  /^prisma\.config\.ts$/,
];
/** The main suite's global setup: a change to anything it imports changes every run. */
const GLOBAL_SETUP = ['scripts/vitest-global-gen.ts'];

/**
 * A module that reads the repository at run time, or runs a command over it. The import graph cannot follow what
 * these open, so every test that reaches one runs whatever changed.
 */
export const READS_REPOSITORY =
  /\b(readFileSync|readFile|readdirSync|readdir|opendirSync|globSync|existsSync|statSync|lstatSync|createReadStream|execSync|execFileSync|spawnSync)\s*\(|['"`]git\s|['"](node:)?fs\/promises['"]|['"](node:)?child_process['"]/;
/**
 * Outside the tests and their helpers, reading files is common (a server reads /proc, an upload store reads its
 * directory), and only a read anchored in the checkout makes a module depend on repository files the graph cannot
 * see. So a source module counts as a reader when it also names the checkout: the working directory, its own
 * location, or git.
 */
export const NAMES_THE_CHECKOUT = /process\.cwd\(\)|import\.meta\.(dirname|filename|url)|\b__dirname\b|\b__filename\b|['"`]git\s/;
const TEST_SIDE = /(^|\/)(__tests__|__mocks__|testing)\/|\.test\.(ts|tsx|mts|js|mjs)$/;

/**
 * The text without its comments, so prose that mentions `import (…)` or `git mv` is not read as code. Block
 * comments, and line comments that start a line; a trailing `// …` stays, which can only widen the answer.
 */
export function stripComments(source) {
  return source.replace(/\/\*[\s\S]*?\*\//g, ' ').replace(/^[ \t]*\/\/.*$/gm, '');
}

/** Whether a module's own text makes it read the repository as data. */
export function readsRepository(file, source) {
  if (!READS_REPOSITORY.test(source)) return false;
  return TEST_SIDE.test(file) || NAMES_THE_CHECKOUT.test(source);
}

const CODE = /\.(ts|tsx|mts|cts|js|jsx|mjs|cjs)$/;
const TEST = /\.test\.(ts|tsx)$/;
const RESOLVE_EXTENSIONS = ['.ts', '.tsx', '.mts', '.cts', '.js', '.jsx', '.mjs', '.cjs', '.json'];
/** Never part of the graph: dependencies, build output, caches, agent worktrees. */
const SKIP_DIRS = new Set(['node_modules', '.git', '.output', '.cache', 'dist', 'dist-server', 'coverage', '.tanstack', '.vinxi', '.next', 'worktrees', 'target']);

export function isGlobalChange(file) {
  return GLOBAL.some((pattern) => pattern.test(file));
}

/** A template literal's static parts joined by `*`, the way Vite's dynamic-import-vars reads it; null if it starts computed. */
function templateToGlob(body) {
  if (!body.includes('${')) return { literal: body };
  if (body.startsWith('${')) return null;
  return { glob: body.replace(/\$\{[^}]*\}/g, '*') };
}

/**
 * Every module reference in a source file.
 * @param {string} source
 * @returns {{ specifiers: string[], globs: string[], computed: boolean }}
 */
export function extractReferences(source) {
  const specifiers = [];
  const globs = [];
  let computed = false;
  const add = (quote, body) => {
    if (quote !== '`') return void specifiers.push(body);
    const parsed = templateToGlob(body);
    if (!parsed) computed = true;
    else if (parsed.literal !== undefined) specifiers.push(parsed.literal);
    else globs.push(parsed.glob);
  };
  for (const m of source.matchAll(/(?:^|[^.\w$])(?:import|export)\s*(?:[\w*{}\s,$]+?\s*from\s*)?(['"])([^'"\n]+)\1/g)) specifiers.push(m[2]);
  for (const m of source.matchAll(/(?:^|[^.\w$])(?:import|require)\s*\(\s*(['"`])((?:(?!\1)[^\\\n]|\\.)*)\1\s*[,)]/g)) add(m[1], m[2]);
  // `import(name)` or `require(name)`: the target is computed at run time.
  if (/(?:^|[^.\w$])(?:import|require)\s*\(\s*(?![\s'"`)])/.test(source)) computed = true;
  for (const m of source.matchAll(/\bvi\.(?:mock|doMock|unmock|doUnmock|importActual|importMock)\s*(?:<[^>]*>)?\s*\(\s*(['"`])((?:(?!\1)[^\\\n]|\\.)*)\1/g)) add(m[1], m[2]);
  for (const m of source.matchAll(/new\s+URL\(\s*(['"`])((?:(?!\1)[^\\\n]|\\.)*)\1\s*,\s*import\.meta\.url/g)) add(m[1], m[2]);
  for (const m of source.matchAll(/import\.meta\.glob(?:<[^>]*>)?\s*\(\s*(\[[^\]]*\]|(['"`])[^'"`]*\2)/g)) {
    for (const lit of m[1].matchAll(/(['"`])([^'"`]*)\1/g)) if (!lit[2].startsWith('!')) globs.push(lit[2]);
  }
  return { specifiers, globs, computed };
}

/**
 * Resolves specifiers the way the suite does. `files` is every file on disk (repository-relative, `/`-separated).
 * Returns the resolved file, or `{ missing: stem }` for a local specifier that names no file (a deleted module).
 */
export function createResolver(files, aliases = {}, root = process.cwd()) {
  const aliasEntries = Object.entries(aliases)
    .map(([key, target]) => [key, path.relative(root, target).split(path.sep).join('/')])
    .sort((a, b) => b[0].length - a[0].length);
  const tryFile = (candidate) => {
    const clean = path.posix.normalize(candidate);
    if (clean.startsWith('..')) return null;
    if (files.has(clean)) return clean;
    const stem = clean.replace(/\.(js|jsx|mjs|cjs)$/, '');
    for (const ext of RESOLVE_EXTENSIONS) {
      if (files.has(stem + ext)) return stem + ext;
      if (files.has(clean + ext)) return clean + ext;
    }
    for (const ext of RESOLVE_EXTENSIONS) if (files.has(`${clean}/index${ext}`)) return `${clean}/index${ext}`;
    return null;
  };
  return (from, specifier) => {
    const spec = specifier.split('?')[0];
    if (!spec) return null;
    let target = null;
    if (spec.startsWith('./') || spec.startsWith('../') || spec === '.' || spec === '..') target = path.posix.join(path.posix.dirname(from), spec);
    else if (spec.startsWith('/')) target = spec.slice(1);
    else {
      for (const [key, dest] of aliasEntries) {
        if (spec === key) { target = dest; break; }
        if (spec.startsWith(`${key}/`)) { target = path.posix.join(dest, spec.slice(key.length + 1)); break; }
      }
    }
    if (target === null) return null; // a package: covered by the install inputs in GLOBAL
    if (target.startsWith('node_modules/') || target.includes('/node_modules/')) return null;
    return tryFile(target) ?? { missing: path.posix.normalize(target).replace(/\.(ts|tsx|mts|cts|js|jsx|mjs|cjs|json)$/, '') };
  };
}

/**
 * The decision, from the changed paths and the sources on disk.
 * `exclude` is the main suite's EXCLUDE (vitest.config.ts): a test another suite owns is never selected or counted.
 * @param {{ changed: string[], sources: Map<string, string>, files: Set<string>, aliases?: Record<string, string>, exclude?: string[], root?: string, maxShare?: number }} input
 * @returns {{ mode: 'all' | 'some' | 'none', reason: string, tests: string[] }}
 */
export function selectTests({ changed, sources, files, aliases = {}, exclude = [], root = process.cwd(), maxShare = 0.85 }) {
  if (!changed.length) return { mode: 'all', reason: 'no changed files were read', tests: [] };
  const global = changed.find(isGlobalChange);
  if (global) return { mode: 'all', reason: `${global} changes every test`, tests: [] };

  const resolve = createResolver(files, aliases, root);
  /** reverse edges: file -> modules that reference it */
  const importers = new Map();
  const missingImporters = new Map();
  const forward = new Map();
  const edge = (to, from) => {
    if (!importers.has(to)) importers.set(to, new Set());
    importers.get(to).add(from);
    if (!forward.has(from)) forward.set(from, new Set());
    forward.get(from).add(to);
  };
  const readers = new Set();
  const fileList = [...files];
  for (const [file, text] of sources) {
    const source = stripComments(text);
    if (readsRepository(file, source)) readers.add(file);
    const { specifiers, globs, computed } = extractReferences(source);
    if (computed) readers.add(file);
    for (const spec of specifiers) {
      const hit = resolve(file, spec);
      if (!hit) continue;
      if (typeof hit === 'string') edge(hit, file);
      else {
        if (!missingImporters.has(hit.missing)) missingImporters.set(hit.missing, new Set());
        missingImporters.get(hit.missing).add(file);
      }
    }
    for (const pattern of globs) {
      const base = pattern.startsWith('/') ? pattern.slice(1) : path.posix.join(path.posix.dirname(file), pattern);
      const glob = path.posix.normalize(base);
      for (const candidate of fileList) if (path.posix.matchesGlob(candidate, glob)) edge(candidate, file);
    }
  }

  // The global setup's own imports are global too.
  const setupClosure = new Set();
  const stack = [...GLOBAL_SETUP];
  while (stack.length) {
    const file = stack.pop();
    if (setupClosure.has(file)) continue;
    setupClosure.add(file);
    for (const next of forward.get(file) ?? []) stack.push(next);
  }
  const setupHit = changed.find((file) => setupClosure.has(file));
  if (setupHit) return { mode: 'all', reason: `${setupHit} is imported by the global setup`, tests: [] };

  const reach = (roots) => {
    const seen = new Set();
    const queue = [...roots];
    while (queue.length) {
      const file = queue.pop();
      if (seen.has(file)) continue;
      seen.add(file);
      for (const from of importers.get(file) ?? []) queue.push(from);
    }
    return seen;
  };
  const changedRoots = [];
  for (const file of changed) {
    changedRoots.push(file);
    const stem = file.replace(/\.(ts|tsx|mts|cts|js|jsx|mjs|cjs|json)$/, '');
    for (const from of missingImporters.get(stem) ?? []) changedRoots.push(from);
    for (const from of missingImporters.get(stem.replace(/\/index$/, '')) ?? []) changedRoots.push(from);
  }
  const inSuite = (file) => TEST.test(file) && files.has(file) && !exclude.some((glob) => path.posix.matchesGlob(file, glob));
  const allTests = fileList.filter(inSuite);
  const selected = new Set();
  for (const file of reach(changedRoots)) if (inSuite(file)) selected.add(file);
  const fromChanges = selected.size;
  for (const file of reach(readers)) if (inSuite(file)) selected.add(file);
  if (!selected.size) return { mode: 'none', reason: 'no test reaches a changed file', tests: [] };
  if (selected.size >= allTests.length * maxShare)
    return { mode: 'all', reason: `${selected.size} of ${allTests.length} test files are affected`, tests: [] };
  return {
    mode: 'some',
    reason: `${selected.size} of ${allTests.length} test files (${fromChanges} reach a changed file, the rest read the repository)`,
    tests: [...selected].sort(),
  };
}

/** Every file on disk under `root`, repository-relative, minus dependencies and build output. */
export function listFiles(root) {
  const out = [];
  const walk = (dir) => {
    for (const entry of readdirSync(path.join(root, dir), { withFileTypes: true })) {
      if (entry.isDirectory()) {
        if (SKIP_DIRS.has(entry.name) || entry.name.startsWith('bazel-')) continue;
        walk(dir ? `${dir}/${entry.name}` : entry.name);
      } else if (entry.isFile() || entry.isSymbolicLink()) out.push(dir ? `${dir}/${entry.name}` : entry.name);
    }
  };
  walk('');
  return out;
}

function changedFiles(base) {
  if (!base || !/^[0-9a-f]{40}$/.test(base)) return null;
  try {
    return execFileSync('git', ['-c', 'diff.renames=false', 'diff', '--name-only', '-z', base, 'HEAD'], { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 })
      .split('\0')
      .filter(Boolean);
  } catch {
    return null;
  }
}

async function main() {
  const root = process.cwd();
  const outIndex = process.argv.indexOf('--out');
  const out = outIndex > 0 ? process.argv[outIndex + 1] : null;
  const started = Date.now();
  let result;
  // CHANGED_FILES (comma or newline separated) stands in for the diff, to try a selection locally.
  const changed = process.env.CHANGED_FILES
    ? process.env.CHANGED_FILES.split(/[,\n]/).map((file) => file.trim()).filter(Boolean)
    : changedFiles(process.env.BASE_SHA);
  if (!changed) result = { mode: 'all', reason: 'the diff against the base could not be read', tests: [] };
  else if (changed.some(isGlobalChange)) result = selectTests({ changed, sources: new Map(), files: new Set() });
  else {
    const files = listFiles(root);
    const sources = new Map();
    for (const file of files) {
      if (!CODE.test(file) || file.startsWith('public/')) continue;
      try {
        if (statSync(path.join(root, file)).size > 4 * 1024 * 1024) continue;
        sources.set(file, readFileSync(path.join(root, file), 'utf8'));
      } catch {
        /* a broken link reads as no source */
      }
    }
    const { uiTestAliases } = await import(pathToFileURL(path.join(root, 'vitest.aliases.mjs')).href);
    // Node strips the config's types itself; EXCLUDE is the list the suite collects by.
    const { EXCLUDE } = await import(pathToFileURL(path.join(root, 'vitest.config.ts')).href);
    result = selectTests({ changed, sources, files: new Set(files), aliases: uiTestAliases, exclude: EXCLUDE, root });
  }
  if (out) writeFileSync(out, result.tests.map((file) => `${file}\n`).join(''));
  process.stdout.write(`select-tests: ${result.mode} (${result.reason}) in ${Date.now() - started} ms\n`);
  if (changed) process.stdout.write(`select-tests: ${changed.length} changed file(s)\n`);
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `mode=${result.mode}\ncount=${result.tests.length}\n`);
}

if (process.argv[1] && pathToFileURL(path.resolve(process.argv[1])).href === import.meta.url) {
  main().catch((error) => {
    // A selector that fails must widen, never narrow: report `all` and let the job run everything.
    process.stdout.write(`::warning::select-tests failed (${error instanceof Error ? error.message : error}); running the whole suite.\n`);
    if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, 'mode=all\ncount=0\n');
  });
}
