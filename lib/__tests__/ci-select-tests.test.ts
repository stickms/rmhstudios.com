/**
 * The affected-test selection a pull request runs (scripts/ci/select-tests.mjs, ci-checks.yml `test-scope:
 * affected`). It may run more tests than a change needs, never fewer: each case below is a way a test can depend on
 * a file, and the selection must include the test for it.
 */
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import YAML from 'yaml';
import {
  extractReferences,
  isGlobalChange,
  readsRepository,
  selectTests,
  stripComments,
} from '../../scripts/ci/select-tests.mjs';

const root = resolve(import.meta.dirname, '../..');

/** A small repository: path -> source. */
const repo: Record<string, string> = {
  'lib/math.ts': 'export const add = (a: number, b: number) => a + b;',
  'lib/money.ts': "import { add } from './math';\nexport const total = (xs: number[]) => xs.reduce(add, 0);",
  'lib/esm.ts': "export { total } from './money.js';",
  'lib/alias-user.ts': "import { add } from '@/lib/math';\nexport const twice = (n: number) => add(n, n);",
  'lib/pages/a.ts': 'export default 1;',
  'lib/pages/b.ts': 'export default 2;',
  'lib/pages/index.ts': "export const pages = import.meta.glob('./*.ts');",
  'features/x/feature.ts': 'export const id = "x";',
  'lib/features.ts': 'export const load = (id: string) => import(`../features/${id}/feature.ts`);',
  'lib/computed.ts': 'export const load = (name: string) => import(name);',
  'lib/proc.ts': "import { readFileSync } from 'node:fs';\nexport const rss = () => readFileSync('/proc/self/status', 'utf8');",
  'lib/repo-reader.ts': "import { readFileSync } from 'node:fs';\nexport const read = (f: string) => readFileSync(`${process.cwd()}/${f}`, 'utf8');",
  'lib/mocked.ts': 'export const real = true;',
  'lib/prose.ts': '/** Call import (name) to load; then `git mv` it. */\nexport const prose = 1;',
  'lib/__tests__/math.test.ts': "import { add } from '../math';\nit('adds', () => expect(add(1, 2)).toBe(3));",
  'lib/__tests__/money.test.ts': "import { total } from '../esm';\nit('totals', () => expect(total([1])).toBe(1));",
  'lib/__tests__/alias.test.ts': "import { twice } from '@/lib/alias-user';\nit('twice', () => expect(twice(2)).toBe(4));",
  'lib/__tests__/pages.test.ts': "import { pages } from '../pages';\nit('pages', () => expect(pages).toBeTruthy());",
  'lib/__tests__/features.test.ts': "import { load } from '../features';\nit('loads', () => expect(load).toBeTruthy());",
  'lib/__tests__/computed.test.ts': "import { load } from '../computed';\nit('loads', () => expect(load).toBeTruthy());",
  'lib/__tests__/proc.test.ts': "import { rss } from '../proc';\nit('rss', () => expect(rss).toBeTruthy());",
  'lib/__tests__/uses-reader.test.ts': "import { read } from '../repo-reader';\nit('reads', () => expect(read).toBeTruthy());",
  'lib/__tests__/reads-data.test.ts': "import { readFileSync } from 'node:fs';\nit('reads', () => expect(readFileSync('docs/x.md', 'utf8')).toBeTruthy());",
  'lib/__tests__/mock.test.ts': "vi.mock('../mocked', () => ({ real: false }));\nit('mocks', () => {});",
  'lib/__tests__/gone.test.ts': "import { gone } from '../gone';\nit('gone', () => expect(gone).toBe(1));",
  'lib/__tests__/prose.test.ts': "import { prose } from '../prose';\nit('prose', () => expect(prose).toBe(1));",
  'lib/__tests__/helpers/fixture.ts': "import { readdirSync } from 'node:fs';\nexport const list = () => readdirSync('lib');",
  'lib/__tests__/uses-helper.test.ts': "import { list } from './helpers/fixture';\nit('lists', () => expect(list()).toBeTruthy());",
  'lib/other-suite/__tests__/engine.test.ts': "import { add } from '../../math';\nit('adds', () => expect(add(1, 1)).toBe(2));",
  'scripts/vitest-global-gen.ts': "import { gen } from './gen-routes';\nexport default () => gen();",
  'scripts/gen-routes.ts': 'export const gen = () => {};',
  'docs/x.md': '# data',
};
const files = new Set(Object.keys(repo));
const sources = new Map(Object.entries(repo).filter(([file]) => /\.(ts|tsx|mjs)$/.test(file)));
const aliases = { '@': root };
const select = (changed: string[], extra: Record<string, unknown> = {}) =>
  selectTests({ changed, sources, files, aliases, exclude: ['lib/other-suite/**'], root, maxShare: 1, ...extra });
/** Tests that run whatever changed: they read the repository, directly or through what they import. */
const ALWAYS = [
  'lib/__tests__/computed.test.ts',
  'lib/__tests__/reads-data.test.ts',
  'lib/__tests__/uses-helper.test.ts',
  'lib/__tests__/uses-reader.test.ts',
];
const withAlways = (...tests: string[]) => [...new Set([...tests, ...ALWAYS])].sort();

describe('what a change selects', () => {
  it('follows imports transitively, through re-exports, .js specifiers and the @/ alias', () => {
    expect(select(['lib/math.ts']).tests).toEqual(
      withAlways('lib/__tests__/math.test.ts', 'lib/__tests__/money.test.ts', 'lib/__tests__/alias.test.ts'),
    );
  });

  it('expands import.meta.glob and template imports over the files on disk', () => {
    expect(select(['lib/pages/b.ts']).tests).toEqual(withAlways('lib/__tests__/pages.test.ts'));
    expect(select(['features/x/feature.ts']).tests).toEqual(withAlways('lib/__tests__/features.test.ts'));
  });

  it('counts a mocked module as a dependency of the test that mocks it', () => {
    expect(select(['lib/mocked.ts']).tests).toEqual(withAlways('lib/__tests__/mock.test.ts'));
  });

  it('selects the importers of a deleted module', () => {
    expect(select(['lib/gone.ts']).tests).toEqual(withAlways('lib/__tests__/gone.test.ts'));
  });

  it('selects a changed test file itself, and never a test another suite owns', () => {
    expect(select(['lib/__tests__/proc.test.ts']).tests).toEqual(withAlways('lib/__tests__/proc.test.ts'));
    expect(select(['lib/math.ts']).tests).not.toContain('lib/other-suite/__tests__/engine.test.ts');
  });

  it('always runs tests that read the repository, a computed import, or a helper that reads it', () => {
    expect(select(['docs/x.md'])).toMatchObject({ mode: 'some', tests: withAlways() });
  });

  it('does not take reading /proc, or prose in a comment, for reading the repository', () => {
    expect(select(['docs/x.md']).tests).not.toContain('lib/__tests__/proc.test.ts');
    expect(select(['docs/x.md']).tests).not.toContain('lib/__tests__/prose.test.ts');
  });

  it('runs everything for a global input, the global setup’s imports, an empty diff or a huge selection', () => {
    for (const changed of [['package.json'], ['scripts/gen-routes.ts'], []]) expect(select(changed).mode).toBe('all');
    expect(select(['lib/math.ts'], { maxShare: 0.1 }).mode).toBe('all');
  });

  it('answers none when no test can observe the change', () => {
    const quiet = new Map([...sources].filter(([file]) => !ALWAYS.includes(file)));
    expect(selectTests({ changed: ['docs/x.md'], sources: quiet, files, aliases, root })).toMatchObject({ mode: 'none', tests: [] });
  });
});

describe('the pieces', () => {
  it.each([
    'package.json',
    'rmhcode/package.json',
    'pnpm-lock.yaml',
    'patches/a.patch',
    'vitest.config.ts',
    'vitest.isolated-files.json',
    'vite.config.ts',
    'tsconfig.site.json',
    '.github/workflows/ci-checks.yml',
    '.npmrc',
    'prisma/schema/user.prisma',
    'testing/router-register.ts',
  ])('%s is global', (file) => expect(isGlobalChange(file)).toBe(true));

  it.each(['lib/a.ts', 'components/b.tsx', 'docs/c.md', 'testing/integration/a.test.ts'])('%s is not global', (file) =>
    expect(isGlobalChange(file)).toBe(false),
  );

  it('reads every kind of reference', () => {
    const refs = extractReferences(`
      import a from './a';
      import type { B } from "./b";
      import {
        c,
      } from './c';
      // Kept on one line with the export: css-relative-imports reads a line-start CSS import as a real one.
      export * from './d'; import './e.css';
      const f = await import('./f');
      const g = require('./g');
      vi.mock('./h', () => ({}));
      const w = new URL('./worker.ts', import.meta.url);
      const all = import.meta.glob(['./pages/*.ts', '!./pages/skip.ts']);
      const t = import(\`./locales/\${lng}.json\`);
    `);
    expect(refs.specifiers).toEqual(['./a', './b', './c', './d', './e.css', './f', './g', './h', './worker.ts']);
    expect(refs.globs).toEqual(['./locales/*.json', './pages/*.ts']);
    expect(refs.computed).toBe(false);
    expect(extractReferences('const m = await import(name);').computed).toBe(true);
    expect(extractReferences('const m = await import(`${name}.js`);').computed).toBe(true);
  });

  it('reads a test helper’s file access as reading the repository, a server module’s only when anchored in the checkout', () => {
    expect(readsRepository('lib/__tests__/helpers/x.ts', "readFileSync('a')")).toBe(true);
    expect(readsRepository('lib/perf.ts', "readFileSync('/proc/self/status')")).toBe(false);
    expect(readsRepository('lib/routes.ts', 'readdirSync(path.join(process.cwd(), "lib"))')).toBe(true);
    expect(readsRepository('lib/x.ts', 'execSync(`git ls-files`)')).toBe(true);
    expect(stripComments('/* import(x) */\n// git mv\nconst a = 1; // kept')).toBe(' \n\nconst a = 1; // kept');
  });
});

describe('in the workflows', () => {
  const ci = YAML.parse(readFileSync(resolve(root, '.github/workflows/ci-checks.yml'), 'utf8')) as {
    on: { workflow_call: { inputs: Record<string, { default?: unknown }> } };
    jobs: Record<string, { steps: Array<{ id?: string; name?: string; if?: string; run?: string; env?: Record<string, string> }> }>;
  };

  it('defaults to the whole suite, and only web-ci on a pull request asks for less', () => {
    expect(ci.on.workflow_call.inputs['test-scope']?.default).toBe('all');
    const web = readFileSync(resolve(root, '.github/workflows/web-ci.yml'), 'utf8');
    expect(web).toContain("test-scope: ${{ github.event_name == 'pull_request' && 'affected' || 'all' }}");
    const deploy = YAML.parse(readFileSync(resolve(root, '.github/workflows/deploy.yml'), 'utf8')) as {
      jobs: Record<string, { uses?: string; with?: Record<string, unknown> }>;
    };
    for (const job of Object.values(deploy.jobs).filter((j) => j.uses === './.github/workflows/ci-checks.yml'))
      expect(job.with).not.toHaveProperty('test-scope');
  });

  it('splits the selection across the shards, and passes an empty shard or an empty selection', () => {
    const steps = ci.jobs.test!.steps;
    const selectStep = steps.find((s) => s.id === 'select')!;
    expect(selectStep.if).toBe("inputs.test-scope == 'affected'");
    expect(selectStep.run).toContain('git fetch --no-tags --depth=1 --filter=blob:none origin "$BASE_SHA"');
    const test = steps.find((s) => s.name === 'Test')!;
    expect(test.env?.MODE).toBe("${{ steps.select.outputs.mode || 'all' }}");
    expect(test.run).toContain('pnpm test --shard=${{ matrix.shard }}/3 --passWithNoTests "${files[@]}"');
    expect(test.run).toMatch(/none\) echo/);
    expect(test.run).toMatch(/\*\)\s+pnpm test --shard=\$\{\{ matrix\.shard \}\}\/3 ;;/);
  });

  it('selects from the real repository: a deploy module reaches its lifecycle test, a config runs everything', () => {
    const out = join(mkdtempSync(join(tmpdir(), 'select-tests-')), 'selected.txt');
    const run = (changed: string) =>
      spawnSync(process.execPath, ['scripts/ci/select-tests.mjs', '--out', out], {
        cwd: root,
        env: { PATH: process.env.PATH ?? '', CHANGED_FILES: changed },
        encoding: 'utf8',
        timeout: 60_000,
      });
    const some = run('deploy/release-state.mjs');
    expect(some.status).toBe(0);
    expect(some.stdout).toMatch(/select-tests: some/);
    expect(readFileSync(out, 'utf8').split('\n')).toContain('lib/__tests__/release-lifecycle.test.ts');
    expect(run('tsconfig.lib.json').stdout).toContain('select-tests: all (tsconfig.lib.json changes every test)');
    rmSync(dirname(out), { recursive: true, force: true });
  }, 60_000);
});
