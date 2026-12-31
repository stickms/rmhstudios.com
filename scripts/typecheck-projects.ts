/**
 * Writes the build `pnpm typecheck` runs: the committed projects, with the site split in two.
 *
 *     pnpm exec tsx scripts/typecheck-projects.ts      # writes .cache/typecheck/*.json
 *     tsc -b .cache/typecheck/tsconfig.json
 *
 * Why split: the site (tsconfig.site.json) is one program because TanStack Router types every link, navigation and
 * search param from the route tree app/router.tsx registers, so what uses those types cannot sit below the routes. At
 * 850,000 lines its cold check peaked near 12 GB of a 16 GB runner. But about half of it never reaches the router: no
 * module it imports, at any depth, names a router package. That half, `ui`, means the same without the route tree, so
 * it is its own project below the site. The two peak near 8 GB, and a change inside a ui file's bodies stops there.
 *
 * Why generated: which half a file is in follows from what it imports, so a list would be stale after most changes to a
 * component, and a directory rule covers a quarter of it. It is derived here on every run: a file that starts to use
 * `<Link>` moves to the site, with everything that imports it, and nobody edits a config. The output is in .cache (not in
 * git); tsconfig.json still lists the committed projects, which editors, Vite and oxlint read, and the ownership test
 * (lib/__tests__/tsconfig-projects.test.ts) holds the split to the same rules as them.
 *
 * When in doubt a file stays in the site, which is always correct. A ui file that was wrongly below the routes would be
 * typed against no router with no error, so the walk covers lib and every other project too, not only the site's files.
 */
import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { blankComments, extractReferences } from './ci/select-tests.mjs';

export interface Tsconfig {
  extends?: string;
  compilerOptions?: Record<string, unknown>;
  include?: string[];
  exclude?: string[];
  files?: string[];
  references?: { path: string }[];
}

/** Where the generated configs go, relative to the root. Not .cache/tsc: CI caches that directory. */
export const OUT_DIR = '.cache/typecheck';

/** The committed projects, in build order: each may import itself and the ones before it. */
export const COMMITTED = ['core', 'engine', 'lib', 'backend', 'site', 'tests'] as const;
/** What `pnpm typecheck` builds: the same, with `ui` split out of the site. */
export const BUILT = ['core', 'engine', 'lib', 'backend', 'ui', 'site', 'tests'] as const;

/** A package whose types depend on the registered route tree. */
const ROUTER_PACKAGE = /^@tanstack\/(?:[\w-]*router[\w-]*|[\w-]*start[\w-]*|history)(?:\/|$)/;

/**
 * What no project checks: build output, generated copies and `scripts/` (run with tsx, tested by their own suites).
 * Pinned here so that a directory cannot leave the typecheck by being added to a project's `exclude`.
 */
const UNCHECKED = [
  'node_modules',
  'bazel-*',
  'dist-server',
  'public/vibe-packages',
  'server/api-routes',
  'scripts',
  // What a game in Rust takes from its TypeScript (docs/rust-games.md): scripts too, run by tsx.
  'web-rs',
  '.output',
  '.next',
  'next-env.d.ts',
  '.vinxi',
  'proxy.ts',
];

/** Reads a tsconfig. They carry whole-line comments, which is all this strips. */
export function readConfig(root: string, name: string): Tsconfig {
  return JSON.parse(readFileSync(path.join(root, name), 'utf8').replace(/^\s*\/\/.*$/gm, '')) as Tsconfig;
}

/** A tsconfig pattern names a file, a glob, or a directory (then everything under it). */
export function matches(file: string, pattern: string): boolean {
  // The part before the first wildcard settles most pairs, and is far cheaper than a glob match (4 s a run without it).
  const wildcard = pattern.search(/[*?[{]/);
  if (wildcard === -1) return file === pattern || file.startsWith(`${pattern}/`);
  if (!file.startsWith(pattern.slice(0, wildcard))) return false;
  return path.matchesGlob(file, pattern) || path.matchesGlob(file, `${pattern}/**`);
}

export function inProject(config: Tsconfig, file: string): boolean {
  if (config.files?.includes(file)) return true;
  if (!config.include?.some((pattern) => matches(file, pattern))) return false;
  return !config.exclude?.some((pattern) => matches(file, pattern));
}

/** Every .ts/.tsx/.mts file `tsc`'s `**` would reach: not under node_modules or a dot-directory. */
export function sourceFiles(root: string, dir = root, out: string[] = []): string[] {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.name.startsWith('.') || entry.name === 'node_modules' || entry.isSymbolicLink()) continue;
    const full = path.join(dir, entry.name);
    const rel = path.relative(root, full).split(path.sep).join('/');
    if (UNCHECKED.some((pattern) => matches(rel, pattern))) continue;
    if (entry.isDirectory()) sourceFiles(root, full, out);
    else if (/\.(ts|tsx|mts)$/.test(entry.name)) out.push(rel);
  }
  return out;
}

/** The source file a specifier resolves to, or null for a package or an asset. */
export function resolveImport(root: string, from: string, spec: string): string | null {
  let base: string;
  if (spec.startsWith('@/')) base = spec.slice(2);
  else if (spec.startsWith('@features/')) base = `features/${spec.slice('@features/'.length)}`;
  else if (spec.startsWith('.')) base = path.posix.normalize(path.posix.join(path.posix.dirname(from), spec));
  else return null;
  // `./a.js` names a.ts under `moduleResolution: bundler`.
  const stem = base.replace(/\.(js|jsx|mjs)$/, '');
  for (const candidate of [
    base,
    ...['.ts', '.tsx', '/index.ts', '/index.tsx'].flatMap((end) => [base + end, stem + end]),
  ]) {
    if (!/\.(ts|tsx|mts)$/.test(candidate)) continue;
    const full = path.join(root, candidate);
    if (existsSync(full) && statSync(full).isFile()) return candidate;
  }
  return null;
}

/**
 * The site's files that never reach the router, sorted: neither the file nor anything it imports, at any depth and in
 * any project, names a router package. `app/` is always the site: it holds the routes and the router itself.
 */
export function routerFree(
  site: string[],
  read: (file: string) => string,
  resolve: (from: string, spec: string) => string | null,
): string[] {
  const reaches = new Set<string>();
  const importers = new Map<string, Set<string>>();
  const seen = new Set<string>();
  const queue = [...site];
  for (let file = queue.pop(); file !== undefined; file = queue.pop()) {
    if (seen.has(file)) continue;
    seen.add(file);
    const text = read(file);
    const { text: code, ok, comments } = blankComments(text) as { text: string; ok: boolean; comments: string[] };
    // JSX text can look like a comment's start and hide an import after it, so a .tsx file's comments count too. An
    // import in a real comment then costs a file its place in ui, never the reverse. So does text that does not lex.
    const sources = file.endsWith('.tsx') || !ok ? [code, ...comments, ...(ok ? [] : [text])] : [code];
    if (file.startsWith('app/')) reaches.add(file);
    for (const spec of sources.flatMap((source) => extractReferences(source).specifiers as string[])) {
      if (ROUTER_PACKAGE.test(spec)) reaches.add(file);
      const to = resolve(file, spec);
      if (!to) continue;
      if (!importers.has(to)) importers.set(to, new Set());
      importers.get(to)!.add(file);
      queue.push(to);
    }
  }
  const spread = [...reaches];
  for (let file = spread.pop(); file !== undefined; file = spread.pop()) {
    for (const importer of importers.get(file) ?? []) {
      if (reaches.has(importer)) continue;
      reaches.add(importer);
      spread.push(importer);
    }
  }
  return site.filter((file) => !reaches.has(file)).sort();
}

/** The projects `pnpm typecheck` builds, with paths relative to the root (`writeProjects` rewrites them). */
export function builtProjects(root: string): Record<(typeof BUILT)[number], Tsconfig> {
  const [core, engine, lib, backend, site, tests] = COMMITTED.map((name) =>
    readConfig(root, `tsconfig.${name}.json`),
  ) as [Tsconfig, Tsconfig, Tsconfig, Tsconfig, Tsconfig, Tsconfig];
  const own = sourceFiles(root).filter((file) => inProject(site, file));
  // Ambient declarations and JSON modules belong to every program that needs them, so both halves list them.
  const shared = [
    ...own.filter((file) => file.endsWith('.d.ts')),
    ...(site.files ?? []).filter((file) => file.endsWith('.json')),
  ];
  const free = routerFree(
    own.filter((file) => !file.endsWith('.d.ts')),
    (file) => readFileSync(path.join(root, file), 'utf8'),
    (from, spec) => resolveImport(root, from, spec),
  );
  const isFree = new Set(free);
  const ui: Tsconfig = {
    compilerOptions: { ...site.compilerOptions, outDir: '.cache/tsc/ui', tsBuildInfoFile: '.cache/tsc/ui.tsbuildinfo' },
    include: [],
    files: [...new Set([...free, ...shared])],
    references: site.references,
  };
  const uiReference = { path: './tsconfig.ui.json' };
  return {
    core,
    engine,
    lib,
    backend,
    ui,
    site: {
      ...site,
      exclude: [...(site.exclude ?? []), ...free],
      files: site.files?.filter((file) => !isFree.has(file)),
      references: [...(site.references ?? []), uiReference],
    },
    tests: {
      ...tests,
      references: tests.references?.flatMap((ref) =>
        ref.path === './tsconfig.site.json' ? [uiReference, ref] : [ref],
      ),
    },
  };
}

/** Writes a file only when its text changed: `tsc -b` reads a newer config as a reason to load the project. */
function writeIfChanged(file: string, text: string): void {
  if (existsSync(file) && readFileSync(file, 'utf8') === text) return;
  writeFileSync(file, text);
}

/** Writes the three generated projects and the solution that lists them beside the committed four. */
export function writeProjects(root: string): { ui: number } {
  const up = path.posix.relative(OUT_DIR, '.');
  const fromRoot = (file: string): string => `${up}/${file}`;
  const generated = new Set<string>(['ui', 'site', 'tests']);
  const reference = (ref: string): { path: string } => {
    const name = /^\.\/tsconfig\.(\w+)\.json$/.exec(ref)?.[1];
    if (!name) throw new Error(`typecheck-projects: unexpected project reference ${ref}`);
    return { path: generated.has(name) ? ref : fromRoot(`tsconfig.${name}.json`) };
  };
  const projects = builtProjects(root);
  mkdirSync(path.join(root, OUT_DIR), { recursive: true });
  for (const name of ['ui', 'site', 'tests'] as const) {
    const config = projects[name];
    const compilerOptions = { ...config.compilerOptions };
    for (const key of ['rootDir', 'outDir', 'tsBuildInfoFile']) {
      if (typeof compilerOptions[key] === 'string') compilerOptions[key] = fromRoot(compilerOptions[key]);
    }
    const text = JSON.stringify(
      {
        extends: fromRoot('tsconfig.json'),
        compilerOptions,
        include: config.include?.map(fromRoot),
        exclude: config.exclude?.map(fromRoot),
        files: config.files?.map(fromRoot),
        references: config.references?.map((ref) => reference(ref.path)),
      },
      null,
      1,
    );
    writeIfChanged(path.join(root, OUT_DIR, `tsconfig.${name}.json`), text);
  }
  const solution = { files: [], references: BUILT.map((name) => reference(`./tsconfig.${name}.json`)) };
  writeIfChanged(path.join(root, OUT_DIR, 'tsconfig.json'), JSON.stringify(solution, null, 1));
  return { ui: projects.ui.files?.length ?? 0 };
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const { ui } = writeProjects(process.cwd());
  process.stdout.write(`wrote ${OUT_DIR} (${ui} files in ui, below the routes)\n`);
}
