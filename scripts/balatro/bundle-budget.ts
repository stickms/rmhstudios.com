/**
 * Balatro multiplayer bundle and pack budgets (PLAN §6.4), asserted in CI by
 * .github/workflows/balatro-mp-tests.yml ("Bundle budget"):
 *
 *   node_modules/.bin/tsx scripts/balatro/bundle-budget.ts            # check, exit 1 on a breach
 *   node_modules/.bin/tsx scripts/balatro/bundle-budget.ts --json     # the measurements as JSON
 *   node_modules/.bin/tsx scripts/balatro/bundle-budget.ts --record --ref <git ref>
 *       # re-measure the single-player baseline from a commit's tree (not the working
 *       # tree) and write scripts/balatro/bundle-budget.json — only when the baseline
 *       # itself is meant to move (say so in the commit message)
 *
 * What is measured:
 * 1. The single-player route chunk: an esbuild build of features/balatro/ui/BalatroPage.tsx
 *    (shell packages external — SHELL_EXTERNALS —, code splitting, minified, `@/` resolved, CSS ignored) — the
 *    entry chunk plus every chunk it imports statically, gzipped. Its delta vs the
 *    recorded baseline must be ≤ BUDGETS.spEntryDeltaGzip. No module under features/balatro/engine/mp/ or
 *    lib/shared/p2p/ may be in that static closure (type-only imports vanish).
 * 2. The MP JS chunk: every chunk reachable from the entry only through dynamic
 *    `import()` (the MP toolbar, the pack loader and everything behind them), gzipped
 *    per chunk and summed, without the modules every page has already loaded (shellInputs()):
 *    ≤ 76 KB; of which lib/shared/p2p ≤ 15 KB, and more than 0, or the MP session was not
 *    measured at all. Both shares are by each module's part of its chunk's bytes — an
 *    estimate, since gzip is per chunk.
 * 3. The test surface never ships: with VITE_BALATRO_MP_TEST unset, no output
 *    contains `__balatroMp` (features/balatro/engine/mp/test-hooks.ts must sit behind an
 *    `import.meta.env.VITE_BALATRO_MP_TEST === '1'` dynamic import).
 * 4. Packs (features/balatro/engine/game-pack.json + data/balatro-pack): core ≤ baseline
 *    4 930 572 B + BUDGETS.coreGrowth; mp ≤ BUDGETS.mpPackBytes compressed and ≤ 8 MiB
 *    extracted (from the zip's central directory). The manifest's byte counts must
 *    match the files.
 * KB = 1024 bytes throughout.
 */
import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { gzipSync } from 'node:zlib';
import { build, type BuildOptions, type Loader, type Metafile, type Plugin } from 'esbuild';
import { FRAMER_MOTION_INTERNALS } from '../../framer-motion-internals.mjs';
import { readZip } from '../../features/balatro/engine/zip';

export const ROOT = path.resolve(import.meta.dirname, '../..');
export const BASELINE_FILE = path.join(ROOT, 'scripts/balatro/bundle-budget.json');
export const ENTRY_REL = 'features/balatro/ui/BalatroPage.tsx';

/** The pack builder's budgets (build-game-pack.py reads the same file). */
const PACK_BUDGET = JSON.parse(
  readFileSync(path.join(ROOT, 'data/balatro-mp/pack-budget.json'), 'utf8'),
) as { coreBaselineBytes: number; coreGrowthMaxBytes: number };

const KB = 1024;
const MB = 1024 * KB;
export const BUDGETS = {
  // Room over a baseline re-recorded on 2026-12-21 (26.42 KB). It was 7.25 KB over 28.99 KB; most of that room paid for
  // icons of the site's own lazy chunks, which the build no longer pulls in (see sitePlugin). What the closure still
  // shares with the site (tailwind-merge, Tooltip, lib/utils) grows with the site, not with Balatro.
  spEntryDeltaGzip: 1 * KB,
  // 70 KB until 2026-12-21, while the MP session went unmeasured: the import.meta.glob filter still named lib/balatro and
  // components/balatro after the move to features/balatro. Measured again it is 74.8 KB: 67.7 KB of Balatro and P2P code
  // and 7 KB of the site's Dialog, which the invite popover uses.
  mpChunksGzip: 76 * KB,
  p2pGzip: 15 * KB,
  // Read from data/balatro-mp/pack-budget.json, the budget the pack builder enforces, so the
  // two cannot drift: #1474 raised that file by 2 000 B for the Options → QUIT Lua and this
  // hand-kept copy stayed at 58 422 B, so every balatro-mp-tests run since failed on a pack the
  // builder itself accepts. The history of the number lives in that file's $comment.
  coreGrowth: PACK_BUDGET.coreGrowthMaxBytes,
  mpPackBytes: 1_800_000,
  mpPackExtracted: 8 * MB,
  // EX-14: the optional Release pack (release_jokers.png at 1x + 2x, ~688 KB after lossless
  // oxipng), fetched only when a lobby picks the Release ruleset, so it has its own budget (the
  // MP pack has ~90 KB left). Matches data/balatro-mp/pack-budget.json releaseMax*.
  releasePackBytes: 750_000,
  releasePackExtracted: 750_000,
} as const;

export interface Baseline {
  /** The commit the single-player numbers were measured at. */
  ref: string;
  recordedAt: string;
  spEntryGzip: number;
  corePackBytes: number;
}

// ── esbuild measurement ──────────────────────────────────────────────────────

/**
 * Packages the site shell (app/routes/__root.tsx and the radial shell) already
 * loads on every page, so a route chunk never carries them: React, the TanStack
 * router/start/store family, i18next and framer-motion. Everything else —
 * zod, lucide icons, small helpers — is bundled and counted, because a route or
 * the lazy MP chunk really does pay for it.
 */
export const SHELL_EXTERNALS = [
  /^react(-dom)?(\/.*)?$/,
  /^@tanstack\//,
  /^(react-)?i18next(\/.*)?$/,
  /^framer-motion(\/.*)?$/,
];

const LOADERS: Record<string, Loader> = {
  '.ts': 'ts',
  '.tsx': 'tsx',
  '.js': 'js',
  '.jsx': 'jsx',
  '.mjs': 'js',
  '.cjs': 'js',
  '.json': 'json',
  '.css': 'empty',
};

function gitShow(ref: string, rel: string): string {
  return execFileSync('git', ['show', `${ref}:${rel}`], {
    cwd: ROOT,
    encoding: 'utf8',
    maxBuffer: 64 * MB,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
}

/** A `.server` module's client stub: each exported name (and default) as undefined, like vite.config.ts. */
export function serverStub(source: string): string {
  const names = new Set<string>();
  for (const m of source.matchAll(/export\s+(?:const|let|var|function\*?|class|async\s+function\*?)\s+(\w+)/g)) {
    names.add(m[1] as string);
  }
  for (const m of source.matchAll(/export\s*\{([^}]+)\}/g)) {
    for (const token of (m[1] as string).split(',')) {
      const alias = token.trim().split(/\s+as\s+/).pop()?.trim();
      if (alias && alias !== 'default' && /^\w+$/.test(alias)) names.add(alias);
    }
  }
  return [...[...names].map((n) => `export const ${n} = undefined;`), 'export default undefined;'].join('\n');
}

/**
 * `import.meta.glob<T>('./a.ts')` and `import.meta.glob<T>(['./a.ts', './b.ts'])` (literal
 * paths only, as the MP code uses) → `{ './a.ts': () => import('./a.ts'), … }`, the lazy
 * map Vite emits. A pattern with `*` is left alone (esbuild then measures nothing behind it).
 */
export function expandGlobs(source: string): string {
  const entry = (q: string, p: string) => `${q}${p}${q}: () => import(${q}${p}${q})`;
  return source
    .replace(
      /import\.meta\.glob(?:<[^>()]*>)?\(\s*(['"])([^'"*]+)\1\s*\)/g,
      (_m, q: string, p: string) => `{ ${entry(q, p)} }`,
    )
    .replace(
      /import\.meta\.glob(?:<[^>()]*>)?\(\s*\[((?:\s*(['"])[^'"*]+\2\s*,?)+)\]\s*\)/g,
      (m, list: string) => {
        const items = [...list.matchAll(/(['"])([^'"*]+)\1/g)].map((x) =>
          entry(x[1] as string, x[2] as string),
        );
        return items.length ? `{ ${items.join(', ')} }` : m;
      },
    );
}

/**
 * socket.io-client (with engine.io and its parsers) is not Multiplayer's to pay for: the
 * site shell loads it for every signed-in viewer — components/call/CallMount.tsx imports
 * lib/call/store (createRealtimeClient → socket.io-client) as soon as a session exists, on
 * every route, and /balatro is signed-in only. So it is one of shellInputs(). The claim is
 * re-checked from the source on every run: if the shell stops loading it, socket.io
 * counts against the MP budget again (sharedSocketIo() → false).
 */
export const SOCKET_IO_INPUT =
  /node_modules\/(?:\.pnpm\/[^/]+\/node_modules\/)?(?:socket\.io-client|socket\.io-parser|engine\.io-client|engine\.io-parser|@socket\.io\/component-emitter)\//;

export function sharedSocketIo(
  read: (rel: string) => string = (rel) => readFileSync(path.join(ROOT, rel), 'utf8'),
): boolean {
  try {
    const mount = read('components/call/CallMount.tsx');
    const store = read('lib/call/store.ts');
    const providers = read('components/Providers.tsx');
    // The shell mounts CallMount either directly or through the idle-time
    // ShellMounts bundle (components/site/ShellMounts.tsx), which every page loads.
    let shellMounts = '';
    try {
      shellMounts = read('components/site/ShellMounts.tsx');
    } catch {
      /* no such file: only a direct mount counts */
    }
    const mounted =
      /<CallMount\s*\/>/.test(providers) ||
      (/<CallMount\s*\/>/.test(shellMounts) && /<ShellMounts\s*\/>/.test(providers));
    return (
      /import\(\s*['"]@\/lib\/call\/store['"]\s*\)/.test(mount) &&
      /@\/lib\/shared\/realtime\/client/.test(store) &&
      mounted
    );
  } catch {
    return false;
  }
}

/** Resolves `@/…`, stubs `.server` modules, loads `?raw` as text, and (with a ref) reads repo files from git. */
function sitePlugin(ref: string | null): Plugin {
  const inRepo = (p: string) =>
    p.startsWith(ROOT + path.sep) && !p.includes(`${path.sep}node_modules${path.sep}`);
  const read = (file: string) =>
    ref
      ? gitShow(ref, path.relative(ROOT, file).split(path.sep).join('/'))
      : readFileSync(file, 'utf8');
  return {
    name: 'balatro-budget-site',
    setup(b) {
      // A lazy import() made by a module that is not Balatro's is the site's own chunk (classifyChunks never follows
      // it), so it stays out of the build. Bundling it still changed the numbers: esbuild splits per file, and through
      // lucide-react's barrel every icon those chunks use landed in this page's shared chunk (about 90 icons, of which
      // the page draws 7). It also made the build fail on imports only Vite resolves, such as MJify's `.wasm?url`.
      b.onResolve({ filter: /.*/ }, (a) =>
        a.kind === 'dynamic-import' && !isBalatroSource(path.relative(ROOT, a.importer).split(path.sep).join('/'))
          ? { path: a.path, external: true }
          : undefined,
      );
      b.onResolve({ filter: /^[^./]/ }, (a) =>
        SHELL_EXTERNALS.some((re) => re.test(a.path))
          ? { path: a.path, external: true }
          : undefined,
      );
      b.onResolve({ filter: /^@\// }, async (a) => {
        const r = await b.resolve(`./${a.path.slice(2)}`, {
          resolveDir: ROOT,
          kind: a.kind,
          importer: a.importer,
        });
        return r.errors.length
          ? { errors: r.errors }
          : { path: r.path, sideEffects: r.sideEffects };
      });
      b.onResolve({ filter: /\?raw$/ }, (a) => ({
        path: path.resolve(a.resolveDir, a.path.replace(/\?raw$/, '')),
        namespace: 'raw',
      }));
      b.onLoad({ filter: /.*/, namespace: 'raw' }, (a) => ({
        contents: read(a.path),
        loader: 'text',
      }));
      // Same contract as vite.config.ts stubServerFiles(): never in a client bundle, but every
      // name it exports still resolves (to undefined), so a client module importing one builds.
      b.onLoad({ filter: /\.server\.[jt]sx?$/ }, (a) => ({
        contents: serverStub(read(a.path)),
        loader: 'js',
      }));
      // Vite's import.meta.glob (the MP session behind pack-loader, WS12's queue extension) as
      // the lazy import() map Vite emits, so esbuild splits and measures those chunks too.
      b.onLoad({ filter: /[\\/]features[\\/]balatro[\\/].*\.tsx?$/ }, (a) => {
        if (!inRepo(a.path)) return undefined;
        const src = read(a.path);
        if (!src.includes('import.meta.glob')) return undefined;
        return {
          contents: expandGlobs(src),
          loader: a.path.endsWith('x') ? 'tsx' : 'ts',
          resolveDir: path.dirname(a.path),
        };
      });
      if (ref) {
        b.onLoad({ filter: /\.(tsx?|jsx?|mjs|cjs|json|css)$/ }, (a) => {
          if (!inRepo(a.path)) return undefined;
          const loader = LOADERS[path.extname(a.path)] ?? 'text';
          return {
            contents: loader === 'empty' ? '' : read(a.path),
            loader,
            resolveDir: path.dirname(a.path),
          };
        });
      }
    },
  };
}

export interface ChunkReport {
  file: string;
  bytes: number;
  gzip: number;
  inputs: string[];
  /** The largest modules by minified bytes in this chunk (for --verbose). */
  top: Array<[string, number]>;
  p2pShareGzip: number;
  /** The part of `gzip` that is modules the site shell loads on every page (shellInputs()), by the same estimate. */
  shellShareGzip: number;
}

export interface BundleReport {
  entry: ChunkReport;
  /** Entry + its static import closure. */
  staticChunks: ChunkReport[];
  staticGzip: number;
  /** Chunks reached only through dynamic import(). */
  dynamicChunks: ChunkReport[];
  /** Their gzip without the shell's share. */
  dynamicGzip: number;
  /** The shell's share of those chunks: already on every page, so not Multiplayer's to pay for. */
  shellGzip?: number;
  /** socket.io-client's share of the lazy chunks; `shared` = the site shell provably loads it (sharedSocketIo()). */
  socketIo?: { shared: boolean; gzip: number };
  p2pGzip: number;
  forbiddenInStatic: string[];
  testSurfaceLeaks: string[];
}

const isP2p = (input: string) => input.startsWith('lib/shared/p2p/');
const isMp = (input: string) => input.startsWith('features/balatro/engine/mp/');
const isBalatroSource = (input: string) =>
  input.startsWith('features/balatro/engine/') || input.startsWith('features/balatro/ui/') || isP2p(input);

/** Splits a metafile into the entry's static closure and the dynamically reached rest (pure). */
export function classifyChunks(
  meta: Metafile,
  entryRel: string,
): { entry: string; staticSet: Set<string>; dynamicSet: Set<string> } {
  const outputs = meta.outputs;
  const entry = Object.keys(outputs).find((o) => outputs[o].entryPoint === entryRel);
  if (!entry) throw new Error(`no output for entry ${entryRel}`);
  const staticSet = new Set<string>();
  const visitStatic = (o: string) => {
    if (staticSet.has(o) || !outputs[o]) return;
    staticSet.add(o);
    for (const imp of outputs[o].imports)
      if (imp.kind === 'import-statement' && !imp.external) visitStatic(imp.path);
  };
  visitStatic(entry);
  // Only the page's own lazy code is the MP budget: a dynamic import() edge is followed when a
  // Balatro module (features/balatro/engine/, features/balatro/ui/, lib/shared/p2p/) makes it. The site
  // shell's lazy chunks (the per-locale i18n catalogs, …) are not Multiplayer code. A metafile
  // without input data (unit fixtures) follows every edge.
  const ownTargets = new Set<string>();
  const inputs = meta.inputs ?? {};
  for (const [file, info] of Object.entries(inputs)) {
    if (!isBalatroSource(file)) continue;
    for (const imp of info.imports) if (imp.kind === 'dynamic-import' && !imp.external) ownTargets.add(imp.path);
  }
  const follow = (imp: Metafile['outputs'][string]['imports'][number]) => {
    if (imp.kind !== 'dynamic-import' || Object.keys(inputs).length === 0) return true;
    const ep = outputs[imp.path]?.entryPoint;
    return ep !== undefined && ownTargets.has(ep);
  };
  const dynamicSet = new Set<string>();
  const visitAny = (o: string) => {
    if (!outputs[o]) return;
    for (const imp of outputs[o].imports) {
      if (imp.external || !outputs[imp.path] || !follow(imp)) continue;
      if (!staticSet.has(imp.path) && !dynamicSet.has(imp.path)) {
        dynamicSet.add(imp.path);
        visitAny(imp.path);
      }
    }
  };
  for (const o of staticSet) visitAny(o);
  return { entry, staticSet, dynamicSet };
}

/** The esbuild options every measurement shares. */
const buildOptions = (outdir: string, ref: string | null, testFlag: boolean) =>
  ({
    absWorkingDir: ROOT,
    bundle: true,
    splitting: true,
    format: 'esm',
    platform: 'browser',
    target: 'es2022',
    minify: true,
    jsx: 'automatic',
    outdir,
    metafile: true,
    logLevel: 'silent',
    define: {
      'import.meta.env.VITE_BALATRO_MP_TEST': testFlag ? '"1"' : '""',
      'import.meta.env.DEV': 'false',
      'import.meta.env.PROD': 'true',
      'import.meta.env.SSR': 'false',
      'import.meta.env.MODE': '"production"',
      'process.env.NODE_ENV': '"production"',
    },
    loader: {
      '.png': 'empty',
      '.svg': 'empty',
      '.jpg': 'empty',
      '.webp': 'empty',
      '.woff2': 'empty',
      '.css': 'empty',
    },
    // The two framer-motion internals LazyMotionProvider imports by fixed specifier. vite.shared.ts has the same alias
    // for the real build; without it the closure of the site entry cannot be resolved at all.
    alias: FRAMER_MOTION_INTERNALS,
    plugins: [sitePlugin(ref)],
  }) satisfies BuildOptions;

/**
 * The modules the site shell has loaded before anyone opens Multiplayer: what components/Providers.tsx (rendered by
 * app/routes/__root.tsx on every page) and the ShellMounts chunk it loads when idle import statically, plus
 * lib/call/store.ts, with socket.io-client behind it, while sharedSocketIo() holds. Vite puts them in the shell's chunks; esbuild, given only the Balatro entry, inlines
 * them into the MP chunks, so measureBundle takes their share off.
 */
async function shellInputs(): Promise<Set<string>> {
  const result = await build({
    ...buildOptions(path.join(tmpdir(), 'balatro-budget-shell'), null, false),
    entryPoints: ['components/Providers.tsx', 'components/site/ShellMounts.tsx', ...(sharedSocketIo() ? ['lib/call/store.ts'] : [])],
    write: false,
  });
  // Only modules with bytes in the output: a tree-shaken one is not loaded.
  const inputs = new Set<string>();
  for (const out of Object.values(result.metafile.outputs))
    for (const [file, info] of Object.entries(out.inputs)) if (info.bytesInOutput > 0) inputs.add(file);
  return inputs;
}

/** The share of a chunk's gzip that the matching modules make up, by minified bytes (an estimate: gzip is per chunk). */
export function gzipShare(
  out: Pick<Metafile['outputs'][string], 'bytes' | 'inputs'>,
  gzip: number,
  match: (input: string) => boolean,
): number {
  if (!out.bytes) return 0;
  const bytes = Object.entries(out.inputs).reduce((n, [i, info]) => n + (match(i) ? info.bytesInOutput : 0), 0);
  return Math.round((gzip * bytes) / out.bytes);
}

export async function measureBundle(
  opts: { ref?: string | null; testFlag?: boolean } = {},
): Promise<BundleReport> {
  const outdir = mkdtempSync(path.join(tmpdir(), 'balatro-budget-'));
  try {
    const [result, shell] = await Promise.all([
      build({
        ...buildOptions(outdir, opts.ref ?? null, opts.testFlag ?? false),
        entryPoints: [ENTRY_REL],
        write: true,
      }),
      // At a ref only the single-player numbers are used (--record).
      opts.ref ? new Set<string>() : shellInputs(),
    ]);
    const meta = result.metafile!;
    const { entry, staticSet, dynamicSet } = classifyChunks(meta, ENTRY_REL);
    const report = (o: string): ChunkReport => {
      const out = meta.outputs[o];
      const body = readFileSync(path.join(ROOT, o));
      const gzip = gzipSync(body, { level: 9 }).length;
      const inputs = Object.keys(out.inputs);
      const top = inputs
        .map((i): [string, number] => [
          i.replace(/^.*node_modules\//, ''),
          out.inputs[i].bytesInOutput,
        ])
        .sort((x, y) => y[1] - x[1])
        .slice(0, 8);
      return {
        file: o,
        bytes: out.bytes,
        gzip,
        inputs,
        top,
        p2pShareGzip: gzipShare(out, gzip, isP2p),
        shellShareGzip: gzipShare(out, gzip, (i) => shell.has(i) && !isBalatroSource(i)),
      };
    };
    const staticChunks = [...staticSet].map(report);
    const dynamicChunks = [...dynamicSet].map(report);
    const testSurfaceLeaks = Object.keys(meta.outputs).filter((o) =>
      readFileSync(path.join(ROOT, o), 'utf8').includes('__balatroMp'),
    );
    return {
      entry: staticChunks.find((c) => c.file === entry)!,
      staticChunks,
      staticGzip: staticChunks.reduce((n, c) => n + c.gzip, 0),
      dynamicChunks,
      dynamicGzip: dynamicChunks.reduce((n, c) => n + c.gzip - c.shellShareGzip, 0),
      shellGzip: dynamicChunks.reduce((n, c) => n + c.shellShareGzip, 0),
      socketIo: {
        shared: sharedSocketIo(),
        gzip: dynamicChunks.reduce(
          (n, c) => n + gzipShare(meta.outputs[c.file]!, c.gzip, (i) => SOCKET_IO_INPUT.test(i)),
          0,
        ),
      },
      p2pGzip: dynamicChunks.reduce((n, c) => n + c.p2pShareGzip, 0),
      forbiddenInStatic: [
        ...new Set(staticChunks.flatMap((c) => c.inputs.filter((i) => isMp(i) || isP2p(i)))),
      ],
      testSurfaceLeaks: testSurfaceLeaks.map((o) => path.basename(o)),
    };
  } finally {
    rmSync(outdir, { recursive: true, force: true });
  }
}

// ── packs ────────────────────────────────────────────────────────────────────

export interface PackInfo {
  file: string;
  bytes: number;
  sha256?: string;
}

type ZipPackReport = { bytes: number; fileBytes: number | null; extracted: number | null };

export interface PackReport {
  core: { bytes: number; fileBytes: number | null };
  mp: ZipPackReport | null;
  /** EX-14: the optional Release pack. */
  release: ZipPackReport | null;
}

export function measurePacks(
  manifest: Record<string, unknown>,
  packDir = path.join(ROOT, 'data/balatro-pack'),
): PackReport {
  const fileBytes = (info: PackInfo) => {
    const p = path.join(packDir, info.file);
    return existsSync(p) ? readFileSync(p).length : null;
  };
  const core = manifest.core as PackInfo;
  const zipReport = (info: PackInfo | undefined): ZipPackReport | null => {
    if (!info) return null;
    const p = path.join(packDir, info.file);
    const extracted = existsSync(p)
      ? readZip(new Uint8Array(readFileSync(p))).entries.reduce((n, e) => n + e.size, 0)
      : null;
    return { bytes: info.bytes, fileBytes: fileBytes(info), extracted };
  };
  return {
    core: { bytes: core.bytes, fileBytes: fileBytes(core) },
    mp: zipReport(manifest.mp as PackInfo | undefined),
    release: zipReport(manifest.release as PackInfo | undefined),
  };
}

// ── verdict ──────────────────────────────────────────────────────────────────

export interface Check {
  name: string;
  ok: boolean;
  detail: string;
}

const kb = (n: number) => `${(n / KB).toFixed(2)} KB`;

/** Turns measurements into pass/fail lines (pure; unit-tested). */
export function evaluate(
  bundle: BundleReport | null,
  packs: PackReport,
  baseline: Baseline,
): Check[] {
  const checks: Check[] = [];
  if (bundle) {
    const delta = bundle.staticGzip - baseline.spEntryGzip;
    checks.push({
      name: 'single-player route chunk delta',
      ok: delta <= BUDGETS.spEntryDeltaGzip,
      detail: `${kb(bundle.staticGzip)} gzip vs baseline ${kb(baseline.spEntryGzip)} @${baseline.ref.slice(0, 10)}: ${delta >= 0 ? '+' : ''}${kb(delta)} (budget +${kb(BUDGETS.spEntryDeltaGzip)})`,
    });
    checks.push({
      name: 'no MP/P2P module in the single-player chunk',
      ok: bundle.forbiddenInStatic.length === 0,
      detail: bundle.forbiddenInStatic.length ? bundle.forbiddenInStatic.join(', ') : 'none',
    });
    checks.push({
      name: 'MP JS chunks',
      ok: bundle.dynamicGzip <= BUDGETS.mpChunksGzip,
      detail:
        `${kb(bundle.dynamicGzip)} gzip over ${bundle.dynamicChunks.length} chunk(s) (budget ${kb(BUDGETS.mpChunksGzip)})` +
        (bundle.shellGzip ? `; ≈${kb(bundle.shellGzip)} the site shell already loaded is not counted` : ''),
    });
    if (bundle.socketIo && bundle.socketIo.gzip > 0) {
      const io = bundle.socketIo;
      checks.push({
        name: 'socket.io-client accounting',
        ok: true,
        detail: io.shared
          ? `≈${kb(io.gzip)} gzip (CallMount loads it for every signed-in viewer): not counted`
          : `≈${kb(io.gzip)} gzip: the site shell no longer loads it, so it is counted in the MP total`,
      });
    }
    checks.push({
      name: 'P2P share of the MP chunks',
      ok: bundle.p2pGzip > 0 && bundle.p2pGzip <= BUDGETS.p2pGzip,
      detail:
        bundle.p2pGzip > 0
          ? `≈${kb(bundle.p2pGzip)} gzip (budget ${kb(BUDGETS.p2pGzip)})`
          : 'none found: the MP session was not measured (is the import.meta.glob filter in sitePlugin stale?)',
    });
    checks.push({
      name: 'test surface absent without VITE_BALATRO_MP_TEST',
      ok: bundle.testSurfaceLeaks.length === 0,
      detail: bundle.testSurfaceLeaks.length
        ? `__balatroMp in ${bundle.testSurfaceLeaks.join(', ')}`
        : 'absent',
    });
  }
  checks.push({
    name: 'core pack size',
    ok: packs.core.bytes <= baseline.corePackBytes + BUDGETS.coreGrowth,
    detail: `${packs.core.bytes} B vs baseline ${baseline.corePackBytes} B (budget +${BUDGETS.coreGrowth} B)`,
  });
  checks.push({
    name: 'core pack manifest matches its file',
    ok: packs.core.fileBytes === packs.core.bytes,
    detail: packs.core.fileBytes === null ? 'file missing' : `${packs.core.fileBytes} B on disk`,
  });
  if (!packs.mp) {
    checks.push({ name: 'MP pack', ok: true, detail: 'not in the manifest yet (WS2)' });
  } else {
    checks.push({
      name: 'MP pack compressed',
      ok: packs.mp.bytes <= BUDGETS.mpPackBytes,
      detail: `${packs.mp.bytes} B (budget ${BUDGETS.mpPackBytes} B)`,
    });
    checks.push({
      name: 'MP pack manifest matches its file',
      ok: packs.mp.fileBytes === packs.mp.bytes,
      detail: packs.mp.fileBytes === null ? 'file missing' : `${packs.mp.fileBytes} B on disk`,
    });
    checks.push({
      name: 'MP pack extracted',
      ok: packs.mp.extracted !== null && packs.mp.extracted <= BUDGETS.mpPackExtracted,
      detail:
        packs.mp.extracted === null
          ? 'file missing'
          : `${packs.mp.extracted} B (budget ${BUDGETS.mpPackExtracted} B)`,
    });
  }
  // EX-14: the Release pack is required once the MP pack names it (the builder always makes it).
  if (!packs.release) {
    checks.push({ name: 'Release pack', ok: !packs.mp, detail: 'missing from the manifest (rebuild the packs)' });
  } else {
    const r = packs.release;
    checks.push({
      name: 'Release pack compressed',
      ok: r.bytes <= BUDGETS.releasePackBytes,
      detail: `${r.bytes} B (budget ${BUDGETS.releasePackBytes} B)`,
    });
    checks.push({
      name: 'Release pack manifest matches its file',
      ok: r.fileBytes === r.bytes,
      detail: r.fileBytes === null ? 'file missing' : `${r.fileBytes} B on disk`,
    });
    checks.push({
      name: 'Release pack extracted',
      ok: r.extracted !== null && r.extracted <= BUDGETS.releasePackExtracted,
      detail: r.extracted === null ? 'file missing' : `${r.extracted} B (budget ${BUDGETS.releasePackExtracted} B)`,
    });
  }
  return checks;
}

// ── CLI ──────────────────────────────────────────────────────────────────────

async function main(): Promise<number> {
  const argv = process.argv.slice(2);
  const refAt = argv.indexOf('--ref');
  const manifest = JSON.parse(
    readFileSync(path.join(ROOT, 'features/balatro/engine/game-pack.json'), 'utf8'),
  ) as Record<string, unknown>;

  if (argv.includes('--record')) {
    const ref = refAt >= 0 ? argv[refAt + 1] : 'HEAD';
    const sha = execFileSync('git', ['rev-parse', ref], { cwd: ROOT, encoding: 'utf8' }).trim();
    const atRef = await measureBundle({ ref: sha });
    const refManifest = JSON.parse(gitShow(sha, 'features/balatro/engine/game-pack.json')) as {
      core: PackInfo;
    };
    const baseline: Baseline = {
      ref: sha,
      recordedAt: new Date().toISOString().slice(0, 10),
      spEntryGzip: atRef.staticGzip,
      corePackBytes: refManifest.core.bytes,
    };
    writeFileSync(BASELINE_FILE, `${JSON.stringify(baseline, null, 2)}\n`);
    process.stdout.write(
      `recorded ${path.relative(ROOT, BASELINE_FILE)}: ${JSON.stringify(baseline)}\n`,
    );
    return 0;
  }

  const baseline = JSON.parse(readFileSync(BASELINE_FILE, 'utf8')) as Baseline;
  const bundle = await measureBundle({ ref: refAt >= 0 ? argv[refAt + 1] : null });
  const packs = measurePacks(manifest);
  const checks = evaluate(bundle, packs, baseline);
  if (argv.includes('--json')) {
    process.stdout.write(`${JSON.stringify({ baseline, bundle, packs, checks }, null, 2)}\n`);
  } else {
    for (const c of checks)
      process.stdout.write(`${c.ok ? 'ok  ' : 'FAIL'} ${c.name}: ${c.detail}\n`);
    if (argv.includes('--verbose')) {
      for (const c of [...bundle.staticChunks, ...bundle.dynamicChunks]) {
        process.stdout.write(
          `  ${path.basename(c.file)} ${kb(c.gzip)} gzip, ${c.inputs.length} modules\n`,
        );
        for (const [name, bytes] of c.top)
          process.stdout.write(`      ${kb(bytes)} min  ${name}\n`);
      }
    }
  }
  return checks.every((c) => c.ok) ? 0 : 1;
}

if (process.argv[1] && path.resolve(process.argv[1]) === path.resolve(import.meta.filename)) {
  main().then(
    (code) => process.exit(code),
    (e) => {
      process.stderr.write(`bundle-budget: ${e instanceof Error ? e.stack : String(e)}\n`);
      process.exit(1);
    },
  );
}
