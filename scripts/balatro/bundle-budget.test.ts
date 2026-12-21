import type { Metafile } from 'esbuild';
import { describe, expect, it } from 'vitest';
import {
  BUDGETS,
  classifyChunks,
  evaluate,
  expandGlobs,
  gzipShare,
  serverStub,
  sharedSocketIo,
  SOCKET_IO_INPUT,
  type Baseline,
  type BundleReport,
  type PackReport,
} from './bundle-budget';

const out = (
  imports: Metafile['outputs'][string]['imports'],
  entryPoint?: string,
): Metafile['outputs'][string] => ({
  bytes: 1,
  inputs: {},
  imports,
  exports: [],
  ...(entryPoint ? { entryPoint } : {}),
});

describe('classifyChunks', () => {
  it('splits the static closure from what only dynamic import() reaches', () => {
    const meta: Metafile = {
      inputs: {},
      outputs: {
        'o/Page.js': out(
          [
            { path: 'o/shared.js', kind: 'import-statement' },
            { path: 'o/mp.js', kind: 'dynamic-import' },
            { path: 'react', kind: 'import-statement', external: true },
          ],
          'features/balatro/ui/BalatroPage.tsx',
        ),
        'o/shared.js': out([{ path: 'o/deep.js', kind: 'import-statement' }]),
        'o/deep.js': out([]),
        'o/mp.js': out([
          { path: 'o/shared.js', kind: 'import-statement' },
          { path: 'o/mp-dep.js', kind: 'import-statement' },
          { path: 'o/mp-lazy.js', kind: 'dynamic-import' },
        ]),
        'o/mp-dep.js': out([]),
        'o/mp-lazy.js': out([]),
        'o/unrelated.js': out([]),
      },
    };
    const { entry, staticSet, dynamicSet } = classifyChunks(
      meta,
      'features/balatro/ui/BalatroPage.tsx',
    );
    expect(entry).toBe('o/Page.js');
    expect([...staticSet].sort()).toEqual(['o/Page.js', 'o/deep.js', 'o/shared.js']);
    expect([...dynamicSet].sort()).toEqual(['o/mp-dep.js', 'o/mp-lazy.js', 'o/mp.js']);
  });

  it('fails loudly when the entry is missing', () => {
    expect(() => classifyChunks({ inputs: {}, outputs: {} }, 'x.tsx')).toThrow(
      /no output for entry/,
    );
  });
});

describe('classifyChunks with input data', () => {
  it('follows only the dynamic imports a Balatro module makes', () => {
    const meta: Metafile = {
      inputs: {
        'features/balatro/ui/BalatroPage.tsx': { bytes: 1, imports: [
          { path: 'features/balatro/engine/mp/pack-loader.ts', kind: 'dynamic-import', original: '' },
          { path: 'lib/i18n/config.ts', kind: 'import-statement', original: '' },
        ] },
        'lib/i18n/config.ts': { bytes: 1, imports: [{ path: 'lib/i18n/resources.fr.ts', kind: 'dynamic-import', original: '' }] },
        'features/balatro/engine/mp/pack-loader.ts': { bytes: 1, imports: [] },
        'lib/i18n/resources.fr.ts': { bytes: 1, imports: [] },
      },
      outputs: {
        'o/Page.js': out(
          [
            { path: 'o/loader.js', kind: 'dynamic-import' },
            { path: 'o/fr.js', kind: 'dynamic-import' },
          ],
          'features/balatro/ui/BalatroPage.tsx',
        ),
        'o/loader.js': out([], 'features/balatro/engine/mp/pack-loader.ts'),
        'o/fr.js': out([], 'lib/i18n/resources.fr.ts'),
      },
    };
    const { dynamicSet } = classifyChunks(meta, 'features/balatro/ui/BalatroPage.tsx');
    expect([...dynamicSet]).toEqual(['o/loader.js']);
  });
});

describe('build shims', () => {
  it('stubs every export of a .server module', () => {
    const stub = serverStub(
      'export const a = 1;\nexport async function b() {}\nexport class C {}\nconst d = 2, e = 3;\nexport { d, e as f };\nexport default 1;',
    );
    for (const n of ['a', 'b', 'C', 'd', 'f']) expect(stub).toContain(`export const ${n} = undefined;`);
    expect(stub).toContain('export default undefined;');
    expect(stub).not.toContain('export const e ');
  });

  it("expands Vite's single-path import.meta.glob into a lazy import map", () => {
    expect(expandGlobs("const m = import.meta.glob<Mod>('./index.ts');")).toBe(
      "const m = { './index.ts': () => import('./index.ts') };",
    );
    expect(expandGlobs("import.meta.glob('./x/*.ts')")).toBe("import.meta.glob('./x/*.ts')");
  });

  it('expands the array form features/balatro/engine/mp/index.ts uses for its extensions', () => {
    expect(
      expandGlobs("const x = import.meta.glob<Ext>(['./queue/attach.ts', './replay/attach.ts']);"),
    ).toBe(
      "const x = { './queue/attach.ts': () => import('./queue/attach.ts'), './replay/attach.ts': () => import('./replay/attach.ts') };",
    );
    expect(expandGlobs("import.meta.glob(['./a/*.ts'])")).toBe("import.meta.glob(['./a/*.ts'])");
  });
});

describe('gzipShare', () => {
  it("apportions a chunk's gzip by the matching modules' bytes", () => {
    const o = { bytes: 200, inputs: { 'lib/a.ts': { bytesInOutput: 50 }, 'lib/b.ts': { bytesInOutput: 150 } } };
    expect(gzipShare(o, 80, (i) => i === 'lib/a.ts')).toBe(20);
    expect(gzipShare(o, 80, () => false)).toBe(0);
    expect(gzipShare({ bytes: 0, inputs: {} }, 80, () => true)).toBe(0);
  });
});

describe('socket.io accounting', () => {
  const files =
    (
      mount: string,
      store = "import { createRealtimeClient } from '@/lib/shared/realtime/client';",
      providers = '<CallMount />',
    ) =>
    (rel: string) =>
      (
        ({
          'components/call/CallMount.tsx': mount,
          'lib/call/store.ts': store,
          'components/Providers.tsx': providers,
        }) as Record<string, string>
      )[rel] ?? '';

  it('is site-shared only while the shell loads it for every signed-in viewer', () => {
    expect(sharedSocketIo(files("void import('@/lib/call/store').then(init)"))).toBe(true);
    expect(sharedSocketIo(files('nothing here'))).toBe(false);
    expect(sharedSocketIo(files("import('@/lib/call/store')", 'no socket'))).toBe(false);
    expect(sharedSocketIo(files("import('@/lib/call/store')", undefined, 'no mount'))).toBe(false);
    // Mounted through the idle-time ShellMounts bundle instead of directly.
    const viaShellMounts = (rel: string) =>
      rel === 'components/site/ShellMounts.tsx'
        ? '<CallMount />'
        : files("import('@/lib/call/store')", undefined, '<ShellMounts />')(rel);
    expect(sharedSocketIo(viaShellMounts)).toBe(true);
    expect(
      sharedSocketIo(() => {
        throw new Error('ENOENT');
      }),
    ).toBe(false);
  });

  it('recognises the socket.io stack in metafile inputs', () => {
    expect(
      SOCKET_IO_INPUT.test(
        '../../node_modules/.pnpm/socket.io-client@4.8.1/node_modules/socket.io-client/build/esm/index.js',
      ),
    ).toBe(true);
    expect(SOCKET_IO_INPUT.test('node_modules/engine.io-parser/build/esm/index.js')).toBe(true);
    expect(SOCKET_IO_INPUT.test('lib/shared/realtime/client.ts')).toBe(false);
  });

  it('the real shell loads it today', () => {
    expect(sharedSocketIo()).toBe(true);
  });
});

const baseline: Baseline = {
  ref: 'abc',
  recordedAt: '2026-10-30',
  spEntryGzip: 10_000,
  corePackBytes: 4_930_572,
};
const chunk = { file: 'x', bytes: 1, gzip: 0, inputs: [], top: [], p2pShareGzip: 0, shellShareGzip: 0 };
const bundle = (o: Partial<BundleReport>): BundleReport => ({
  entry: chunk,
  staticChunks: [],
  staticGzip: 10_000,
  dynamicChunks: [],
  dynamicGzip: 1,
  p2pGzip: 1,
  forbiddenInStatic: [],
  testSurfaceLeaks: [],
  ...o,
});
const packs = (o: Partial<PackReport> = {}): PackReport => ({
  core: { bytes: 4_930_572, fileBytes: 4_930_572 },
  mp: null,
  release: null,
  ...o,
});
const failing = (checks: ReturnType<typeof evaluate>) =>
  checks.filter((c) => !c.ok).map((c) => c.name);

describe('evaluate', () => {
  it('passes at the baseline, with the MP pack still pending', () => {
    const checks = evaluate(bundle({}), packs(), baseline);
    expect(failing(checks)).toEqual([]);
    expect(checks.find((c) => c.name === 'MP pack')?.detail).toMatch(/WS2/);
  });

  it('holds every budget at its boundary and fails one byte over', () => {
    const atLimit = bundle({
      staticGzip: baseline.spEntryGzip + BUDGETS.spEntryDeltaGzip,
      dynamicGzip: BUDGETS.mpChunksGzip,
      p2pGzip: BUDGETS.p2pGzip,
    });
    const mpAt = {
      bytes: BUDGETS.mpPackBytes,
      fileBytes: BUDGETS.mpPackBytes,
      extracted: BUDGETS.mpPackExtracted,
    };
    const coreAt = {
      bytes: baseline.corePackBytes + BUDGETS.coreGrowth,
      fileBytes: baseline.corePackBytes + BUDGETS.coreGrowth,
    };
    const releaseAt = {
      bytes: BUDGETS.releasePackBytes,
      fileBytes: BUDGETS.releasePackBytes,
      extracted: BUDGETS.releasePackExtracted,
    };
    expect(
      failing(evaluate(atLimit, packs({ core: coreAt, mp: mpAt, release: releaseAt }), baseline)),
    ).toEqual([]);

    const over = bundle({
      staticGzip: baseline.spEntryGzip + BUDGETS.spEntryDeltaGzip + 1,
      dynamicGzip: BUDGETS.mpChunksGzip + 1,
      p2pGzip: BUDGETS.p2pGzip + 1,
      forbiddenInStatic: ['lib/shared/p2p/wire.ts'],
      testSurfaceLeaks: ['chunk-1.js'],
    });
    const mpOver = {
      bytes: BUDGETS.mpPackBytes + 1,
      fileBytes: 1,
      extracted: BUDGETS.mpPackExtracted + 1,
    };
    const coreOver = { bytes: baseline.corePackBytes + BUDGETS.coreGrowth + 1, fileBytes: null };
    const releaseOver = {
      bytes: BUDGETS.releasePackBytes + 1,
      fileBytes: null,
      extracted: BUDGETS.releasePackExtracted + 1,
    };
    expect(
      failing(evaluate(over, packs({ core: coreOver, mp: mpOver, release: releaseOver }), baseline)),
    ).toEqual([
      'single-player route chunk delta',
      'no MP/P2P module in the single-player chunk',
      'MP JS chunks',
      'P2P share of the MP chunks',
      'test surface absent without VITE_BALATRO_MP_TEST',
      'core pack size',
      'core pack manifest matches its file',
      'MP pack compressed',
      'MP pack manifest matches its file',
      'MP pack extracted',
      'Release pack compressed',
      'Release pack manifest matches its file',
      'Release pack extracted',
    ]);
  });

  it('EX-14: once the MP pack exists the Release pack must too (the builder makes both)', () => {
    const mp = { bytes: 10, fileBytes: 10, extracted: 10 };
    expect(failing(evaluate(null, packs({ mp }), baseline))).toEqual(['Release pack']);
    const release = { bytes: 5, fileBytes: 5, extracted: 5 };
    expect(failing(evaluate(null, packs({ mp, release }), baseline))).toEqual([]);
  });

  it('treats a missing MP pack file as a failure, not a pass', () => {
    const checks = evaluate(
      null,
      packs({ mp: { bytes: 10, fileBytes: null, extracted: null } }),
      baseline,
    );
    expect(failing(checks)).toEqual([
      'MP pack manifest matches its file',
      'MP pack extracted',
      'Release pack',
    ]);
  });

  it('fails when no P2P code was found: the MP session went unmeasured', () => {
    const checks = evaluate(bundle({ p2pGzip: 0 }), packs(), baseline);
    expect(failing(checks)).toEqual(['P2P share of the MP chunks']);
  });

  it('a shrinking chunk is fine', () => {
    expect(failing(evaluate(bundle({ staticGzip: 1 }), packs(), baseline))).toEqual([]);
  });
});
