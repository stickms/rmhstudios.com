/**
 * The affected-test selection a pull request runs (scripts/ci/select-tests.mjs, ci-checks.yml `test-scope:
 * affected`). It may run more tests than a change needs, never fewer: each case below is a way a test can depend on
 * a file, and the selection must include the test for it.
 */
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import YAML from 'yaml';
import {
  blankComments,
  extractReferences,
  GENERATED_FROM,
  isGlobalChange,
  listFiles,
  readsRepository,
  selectTests,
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
  'lib/proc.ts':
    "import { readFileSync } from 'node:fs';\nexport const rss = () => readFileSync('/proc/self/status', 'utf8');",
  'lib/repo-reader.ts':
    "import { readFileSync } from 'node:fs';\nexport const read = (f: string) => readFileSync(`${process.cwd()}/${f}`, 'utf8');",
  'lib/mocked.ts': 'export const real = true;',
  'lib/prose.ts': '/** Call import (name) to load; then `git mv` it. */\nexport const prose = 1;',
  // A `/*` inside a string or a line comment is not a comment's start, and a comment inside braces is still blanked.
  'lib/globby.ts': [
    "export const paths = ['/two-factor/*', '**/*.ts'];",
    '// `@opentelemetry/*` is not a dependency',
    "import { add } from './math';",
    'import {',
    '  total, // the sum',
    "} from './money';",
    "/* a closing */ export const re = /\\/*'/;",
    "import { twice } from './alias-user';",
    'export const all = [add, total, twice];',
  ].join('\n'),
  'lib/prepaint/theme.ts': 'export const theme = 1;',
  'lib/prepaint/entry.ts': "import { theme } from './theme';\nexport default theme;",
  'lib/prepaint/body-entry.ts': 'export default 2;',
  'lib/__tests__/prepaint-harness.ts':
    "import { PREPAINT_CODE } from '../prepaint/generated';\nexport const run = () => PREPAINT_CODE;",
  'lib/feature-loader.ts': 'export const load = (id: string) => import(`@features/${id}/feature`);',
  'lib/pages/fixtures/golden.txt': 'golden',
  'lib/pages/__tests__/golden.test.ts': "it('golden', () => {});",
  'lib/__tests__/math.test.ts': "import { add } from '../math';\nit('adds', () => expect(add(1, 2)).toBe(3));",
  'lib/__tests__/money.test.ts': "import { total } from '../esm';\nit('totals', () => expect(total([1])).toBe(1));",
  'lib/__tests__/alias.test.ts':
    "import { twice } from '@/lib/alias-user';\nit('twice', () => expect(twice(2)).toBe(4));",
  'lib/__tests__/pages.test.ts': "import { pages } from '../pages';\nit('pages', () => expect(pages).toBeTruthy());",
  'lib/__tests__/features.test.ts':
    "import { load } from '../features';\nit('loads', () => expect(load).toBeTruthy());",
  'lib/__tests__/computed.test.ts':
    "import { load } from '../computed';\nit('loads', () => expect(load).toBeTruthy());",
  'lib/__tests__/proc.test.ts': "import { rss } from '../proc';\nit('rss', () => expect(rss).toBeTruthy());",
  'lib/__tests__/uses-reader.test.ts':
    "import { read } from '../repo-reader';\nit('reads', () => expect(read).toBeTruthy());",
  // A reader names its data by a path from its own directory, by repository path, or by base name beside it.
  'lib/__tests__/reads-data.test.ts': [
    "import { readFileSync } from 'node:fs';",
    "import { join } from 'node:path';",
    "it('reads', () => expect(readFileSync('docs/x.md', 'utf8')).toBeTruthy());",
    "const BASELINE = join(import.meta.dirname, 'baseline.json');",
    "const FAR = readFileSync('lib/pages/fixtures/far.json', 'utf8');",
    "const UP = readFileSync(join(import.meta.dirname, '../pages/fixtures/up.json'), 'utf8');",
  ].join('\n'),
  'lib/__tests__/baseline.json': '{}',
  'lib/pages/fixtures/far.json': '{}',
  'lib/pages/fixtures/up.json': '{}',
  // Not a reader: a library loads the fixture by the name the test gives it.
  'lib/__tests__/loads-golden.test.ts':
    "import { fixture } from './helpers/load';\nit('loads', () => expect(fixture('lib/pages/fixtures/golden.txt')).toBeTruthy());",
  'lib/__tests__/helpers/load.ts': 'export const fixture = (name: string) => name;',
  'lib/__tests__/mock.test.ts': "vi.mock('../mocked', () => ({ real: false }));\nit('mocks', () => {});",
  'lib/__tests__/gone.test.ts': "import { gone } from '../gone';\nit('gone', () => expect(gone).toBe(1));",
  'lib/__tests__/prose.test.ts': "import { prose } from '../prose';\nit('prose', () => expect(prose).toBe(1));",
  'lib/__tests__/globby.test.ts': "import { all } from '../globby';\nit('globs', () => expect(all).toHaveLength(3));",
  'lib/__tests__/prepaint.test.ts':
    "import { run } from './prepaint-harness';\nit('runs', () => expect(run()).toBeTruthy());",
  'lib/__tests__/feature-loader.test.ts':
    "import { load } from '../feature-loader';\nit('loads', () => expect(load).toBeTruthy());",
  'lib/__tests__/__snapshots__/math.test.ts.snap': 'exports[`adds 1`] = `3`;',
  // A reader that names a file of the same base name elsewhere: it does not observe lib/pages/fixtures/golden.txt.
  'lib/__tests__/helpers/fixture.ts':
    "import { readdirSync } from 'node:fs';\nexport const list = () => readdirSync('lib');\nexport const other = 'golden.txt';",
  'lib/__tests__/uses-helper.test.ts':
    "import { list } from './helpers/fixture';\nit('lists', () => expect(list()).toBeTruthy());",
  'lib/other-suite/__tests__/engine.test.ts':
    "import { add } from '../../math';\nit('adds', () => expect(add(1, 1)).toBe(2));",
  // JSX text is not code: a `/*` or a lone backtick in it must not hide the imports after it.
  'components/upload.tsx': [
    "import { lazy } from 'react';",
    'export const Hint = () => <p>Accepts image/* files up to 10 MB</p>;',
    "export const Open = () => <button onClick={() => import('./heavy-editor')}>Edit</button>;",
    '/** Help text. Call import (name) to load one. */',
    'export const help = 1;',
  ].join('\n'),
  'components/heavy-editor.tsx': 'export default () => null;',
  'components/keys.tsx': [
    "import { lazy } from 'react';",
    'export const Key = () => <p>Press ` key</p>;',
    'const s = `a/*b`;',
    "export const C = lazy(() => import('./C'));",
    '/* end */',
  ].join('\n'),
  'components/C.tsx': 'export default () => null;',
  'components/__tests__/upload.test.tsx':
    "import { Open } from '../upload';\nit('opens', () => expect(Open).toBeTruthy());",
  'components/__tests__/keys.test.tsx': "import { C } from '../keys';\nit('loads', () => expect(C).toBeTruthy());",
  'scripts/vitest-global-gen.ts': "import { gen } from './gen-routes';\nexport default () => gen();",
  'scripts/gen-routes.ts': 'export const gen = () => {};',
  'docs/x.md': '# data',
  // Outside the unit tests' own workflow, .github/ is selected like any other file.
  '.github/scripts/hook.mjs': 'export const hook = () => 1;',
  'lib/__tests__/hook.test.ts':
    "import { hook } from '../../.github/scripts/hook.mjs';\nit('hooks', () => expect(hook()).toBe(1));",
  '.github/workflows/senior-review.yml': 'on: pull_request',
  '.github/actions/candidate-test/action.yml': 'runs: { using: composite }',
};
const files = new Set(Object.keys(repo));
const sources = new Map(Object.entries(repo).filter(([file]) => /\.(ts|tsx|mjs)$/.test(file)));
const aliases = { '@': root, '@features': resolve(root, 'features') };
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
      withAlways(
        'lib/__tests__/math.test.ts',
        'lib/__tests__/money.test.ts',
        'lib/__tests__/alias.test.ts',
        'lib/__tests__/globby.test.ts',
      ),
    );
  });

  it('expands import.meta.glob and template imports over the files on disk', () => {
    expect(select(['lib/pages/b.ts']).tests).toEqual(withAlways('lib/__tests__/pages.test.ts'));
    expect(select(['features/x/feature.ts']).tests).toEqual(
      withAlways('lib/__tests__/features.test.ts', 'lib/__tests__/feature-loader.test.ts'),
    );
  });

  it('matches a deleted file against the globs that matched it, a template one by its stem and through an alias', () => {
    expect(select(['lib/pages/deleted.ts']).tests).toEqual(withAlways('lib/__tests__/pages.test.ts'));
    expect(select(['features/gone/feature.tsx']).tests).toEqual(withAlways('lib/__tests__/feature-loader.test.ts'));
    expect(select(['features/gone/feature/index.ts']).tests).toEqual(
      withAlways('lib/__tests__/feature-loader.test.ts'),
    );
    expect(select(['features/gone/other.ts']).tests).toEqual(withAlways());
  });

  it('does not lose an import after a `/*` in a string, a regular expression or a line comment', () => {
    for (const changed of ['lib/math.ts', 'lib/money.ts', 'lib/alias-user.ts'])
      expect(select([changed]).tests).toContain('lib/__tests__/globby.test.ts');
    expect(select(['docs/x.md']).tests).not.toContain('lib/__tests__/globby.test.ts');
  });

  it('links a generated module to the sources it is built from, on disk or not', () => {
    const expected = withAlways('lib/__tests__/prepaint.test.ts');
    expect(select(['lib/prepaint/theme.ts']).tests).toEqual(expected);
    expect(select(['lib/prepaint/body-entry.ts']).tests).toEqual(expected);
    // Built: the bundle on disk imports nothing.
    const built = new Map([...sources, ['lib/prepaint/generated.ts', 'export const PREPAINT_CODE = "(()=>{})()";']]);
    const onDisk = new Set([...files, 'lib/prepaint/generated.ts']);
    expect(select(['lib/prepaint/theme.ts'], { sources: built, files: onDisk }).tests).toEqual(expected);
  });

  it('selects the test a snapshot belongs to, and the tests near a data file nothing imports', () => {
    // Only the owner: the tests beside a snapshot do not read it.
    expect(select(['lib/__tests__/__snapshots__/math.test.ts.snap']).tests).toEqual(
      withAlways('lib/__tests__/math.test.ts'),
    );
    // The tests near it, and a test that names it without reading it. A reader elsewhere that names another
    // golden.txt (helpers/fixture.ts) does not stop the widening.
    expect(select(['lib/pages/fixtures/golden.txt']).tests).toEqual(
      withAlways('lib/pages/__tests__/golden.test.ts', 'lib/__tests__/loads-golden.test.ts'),
    );
    expect(select(['lib/pages/fixtures/notes.md']).tests).toEqual(withAlways());
    expect(select(['public/pages/fixtures/golden.txt']).tests).toEqual(withAlways());
  });

  it('does not widen for a data file a reader that runs names: by base name beside it, by path, or relatively', () => {
    for (const data of ['lib/__tests__/baseline.json', 'lib/pages/fixtures/far.json', 'lib/pages/fixtures/up.json'])
      expect(select([data]).tests).toEqual(withAlways());
    // A reader no test reaches observes nothing: the widening stays.
    const unreached = new Map([...sources].filter(([file]) => file !== 'lib/__tests__/reads-data.test.ts'));
    unreached.set(
      'scripts/reads-far.ts',
      "import { readFileSync } from 'node:fs';\nconst root = process.cwd();\nexport const far = readFileSync('lib/pages/fixtures/far.json');",
    );
    expect(select(['lib/pages/fixtures/far.json'], { sources: unreached }).tests).toContain(
      'lib/pages/__tests__/golden.test.ts',
    );
  });

  it('reads the imports a `/*` or a lone backtick in JSX text would blank, without taking comment prose for code', () => {
    expect(select(['components/heavy-editor.tsx']).tests).toContain('components/__tests__/upload.test.tsx');
    expect(select(['components/C.tsx']).tests).toContain('components/__tests__/keys.test.tsx');
    expect(select(['docs/x.md']).tests).not.toContain('components/__tests__/upload.test.tsx');
  });

  it('counts a file whose text does not lex as reading the repository', () => {
    const broken = new Map([...sources, ['lib/math.ts', 'export const add = 1; /* never closed']]);
    expect(select(['docs/x.md'], { sources: broken }).tests).toContain('lib/__tests__/math.test.ts');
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

  it('selects a .github/ script by its importers, and a workflow the unit tests do not run under by its readers', () => {
    expect(select(['.github/scripts/hook.mjs'])).toMatchObject({
      mode: 'some',
      tests: withAlways('lib/__tests__/hook.test.ts'),
    });
    expect(select(['.github/workflows/senior-review.yml'])).toMatchObject({ mode: 'some', tests: withAlways() });
    expect(select(['.github/actions/candidate-test/action.yml'])).toMatchObject({ mode: 'some', tests: withAlways() });
    for (const changed of [
      '.github/workflows/ci-checks.yml',
      '.github/workflows/web-ci.yml',
      '.github/actions/setup-deps/action.yml',
    ])
      expect(select([changed]).mode, changed).toBe('all');
  });

  it('runs everything for a global input, the global setup’s imports, an empty diff or a huge selection', () => {
    for (const changed of [['package.json'], ['scripts/gen-routes.ts'], []]) expect(select(changed).mode).toBe('all');
    expect(select(['lib/math.ts'], { maxShare: 0.1 }).mode).toBe('all');
  });

  it('answers none when no test can observe the change', () => {
    const quiet = new Map([...sources].filter(([file]) => !ALWAYS.includes(file)));
    expect(selectTests({ changed: ['docs/x.md'], sources: quiet, files, aliases, root })).toMatchObject({
      mode: 'none',
      tests: [],
    });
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
    '.github/workflows/web-ci.yml',
    '.github/actions/setup-deps/action.yml',
    '.npmrc',
    'testing/router-register.ts',
  ])('%s is global', (file) => expect(isGlobalChange(file)).toBe(true));

  it.each([
    'lib/a.ts',
    'components/b.tsx',
    'docs/c.md',
    'testing/integration/a.test.ts',
    '.github/workflows/senior-review.yml',
    '.github/workflows/deploy.yml',
    '.github/scripts/release-webhook.mjs',
    '.github/actions/candidate-test/action.yml',
  ])('%s is not global', (file) => expect(isGlobalChange(file)).toBe(false));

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
    expect(refs.globs).toEqual(['./pages/*.ts']);
    expect(refs.templates).toEqual(['./locales/*.json']);
    expect(refs.computed).toBe(false);
    expect(extractReferences('const m = await import(name);').computed).toBe(true);
    expect(extractReferences('const m = await import(`${name}.js`);').computed).toBe(true);
  });

  it('reads a test helper’s file access as reading the repository, a server module’s only when anchored in the checkout', () => {
    expect(readsRepository('lib/__tests__/helpers/x.ts', "readFileSync('a')")).toBe(true);
    expect(readsRepository('lib/perf.ts', "readFileSync('/proc/self/status')")).toBe(false);
    expect(readsRepository('lib/routes.ts', 'readdirSync(path.join(process.cwd(), "lib"))')).toBe(true);
    expect(readsRepository('lib/x.ts', 'execSync(`git ls-files`)')).toBe(true);
  });

  it('blanks every comment and nothing else, keeping offsets and lines', () => {
    const blanked = (source: string) => {
      const { text, ok } = blankComments(source);
      expect(text).toHaveLength(source.length);
      expect(text.split('\n')).toHaveLength(source.split('\n').length);
      return { text, ok };
    };
    expect(blanked('/* import(x) */\n// git mv\nconst a = 1; // gone')).toEqual({
      text: `${' '.repeat(15)}\n${' '.repeat(9)}\nconst a = 1;${' '.repeat(8)}`,
      ok: true,
    });
    // Not comments: inside strings, templates (with nested substitutions) and regular expressions.
    for (const code of [
      'const g = \'/two-factor/*\'; const h = "**/*.ts";',
      'const t = `a/*${`b${c}//`}*/`;',
      "const r = /\\/*'/g; const s = x.split(/[/*]/);",
      'if (a) { return /\\/\\//.test(b); }',
      'const half = total / 2 / 3;',
      '<p>{a} / {b}</p>;',
    ])
      expect(blanked(code)).toEqual({ text: code, ok: true });
    expect(blanked('a = `x${ {b: 1} }y`; /* c */').text).toBe('a = `x${ {b: 1} }y`;        ');
    expect(blanked('a = 1 / 2; // c').text).toBe('a = 1 / 2;     ');
    expect(blanked('}\n/re/.test(x) // c').text).toBe('}\n/re/.test(x)     ');
    expect(blanked('import {\n  a, // the a\n} from "./a";').text).toBe('import {\n  a,         \n} from "./a";');
    expect(blankComments('a = 1; /* b */ c(); // d').comments).toEqual(['/* b */', '// d']);
    expect(blanked('a = 1; /* open').ok).toBe(false);
    expect(blanked('a = `open ${b}').ok).toBe(false);
  });
});

describe('in the workflows', () => {
  const ci = YAML.parse(readFileSync(resolve(root, '.github/workflows/ci-checks.yml'), 'utf8')) as {
    on: { workflow_call: { inputs: Record<string, { default?: unknown }> } };
    jobs: Record<
      string,
      { steps: Array<{ id?: string; name?: string; if?: string; run?: string; env?: Record<string, string> }> }
    >;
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
    expect(test.run).toContain('pnpm test --shard=${{ matrix.shard }}/6 --passWithNoTests "${files[@]}"');
    expect(test.run).toMatch(/none\) echo/);
    expect(test.run).toMatch(/\*\)\s+pnpm test --shard=\$\{\{ matrix\.shard \}\}\/6 ;;/);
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

describe('in the real repository', () => {
  const out = join(mkdtempSync(join(tmpdir(), 'select-tests-')), 'selected.txt');
  afterAll(() => rmSync(dirname(out), { recursive: true, force: true }));
  /** The script itself, over the checkout, for a diff given as CHANGED_FILES: its own process, so one case uses it. */
  const runScript = (...changed: string[]) => {
    const result = spawnSync(process.execPath, ['scripts/ci/select-tests.mjs', '--out', out], {
      cwd: root,
      env: { PATH: process.env.PATH ?? '', CHANGED_FILES: changed.join(',') },
      encoding: 'utf8',
      timeout: 60_000,
    });
    expect(result.status).toBe(0);
    expect(result.stdout).toMatch(/select-tests: some/);
    return readFileSync(out, 'utf8').split('\n').filter(Boolean);
  };

  /** The checkout read in-process, so a case can take a file off the disk (a deletion, an ungenerated module). */
  let checkout: { files: string[]; sources: Map<string, string>; aliases: Record<string, string> } | undefined;
  const selectWithout = async (gone: string[], changed: string[], exclude: string[] = []) => {
    if (!checkout) {
      const all = listFiles(root);
      const sources = new Map<string, string>();
      for (const file of all)
        if (/\.(ts|tsx|mts|cts|js|jsx|mjs|cjs)$/.test(file) && !file.startsWith('public/'))
          sources.set(file, readFileSync(join(root, file), 'utf8'));
      const { uiTestAliases } = (await import('../../vitest.aliases.mjs')) as { uiTestAliases: Record<string, string> };
      checkout = { files: all, sources, aliases: uiTestAliases };
    }
    const files = new Set(checkout.files.filter((file) => !gone.includes(file)));
    const sources = new Map([...checkout.sources].filter(([file]) => files.has(file)));
    // No EXCLUDE by default: the cases that take a file away only ask that a main-suite test is in the answer.
    return selectTests({ changed, sources, files, aliases: checkout.aliases, exclude, root });
  };
  /** The script's answer for a diff, from the checkout already read and lexed. */
  const run = async (...changed: string[]) => {
    const { EXCLUDE } = await import('../../vitest.config');
    const result = await selectWithout([], changed, EXCLUDE);
    expect(result.mode).toBe('some');
    return result.tests;
  };

  it('answers in-process what the script writes', async () => {
    const changed = ['lib/__tests__/ui-handrolled-baseline.json', 'server/nitro/otel.ts'];
    expect(await run(...changed)).toEqual(runScript(...changed));
  }, 60_000);

  it('reads past a `/*` in a string or comment: the security headers and otel reach the perf-headers test', async () => {
    expect(await run('server/nitro/security-headers.ts')).toContain('lib/__tests__/perf-headers.test.ts');
    expect(await run('server/nitro/otel.ts')).toContain('lib/__tests__/perf-headers.test.ts');
  }, 60_000);

  const PREPAINT_TESTS = [
    'lib/__tests__/appearance-jelly-motion.test.ts',
    'lib/delight/__tests__/delight.test.ts',
    'lib/prepaint/__tests__/steps.test.ts',
    'lib/rmhvibe/__tests__/frame-loader.test.ts',
  ];

  it('reaches the tests that run the generated pre-paint script from its sources, built or not', async () => {
    expect(await run('lib/prepaint/theme.ts')).toEqual(expect.arrayContaining(PREPAINT_TESTS));
    const unbuilt = await selectWithout(['lib/prepaint/generated.ts'], ['lib/prepaint/theme.ts']);
    expect(unbuilt.tests).toEqual(expect.arrayContaining(PREPAINT_TESTS));
  }, 60_000);

  it('selects the importers of a deleted catalog through the glob that matched it', async () => {
    const gone = 'locales/en/achievement-compare.json';
    expect((await selectWithout([gone], [gone])).tests).toContain('components/feed/__tests__/HomeComposer.test.tsx');
  }, 60_000);

  it('runs a ratchet baseline’s reader and a snapshot’s owner, not every test beside them', async () => {
    const beside = readdirSync(join(root, 'lib/__tests__')).filter((file) => /\.test\.tsx?$/.test(file));
    const besideIn = (selected: string[]) => selected.filter((file) => /^lib\/__tests__\/[^/]+$/.test(file)).length;
    const baseline = await run('lib/__tests__/ui-handrolled-baseline.json');
    expect(baseline).toContain('lib/__tests__/ui-handrolled-ratchet.test.ts');
    expect(besideIn(baseline)).toBeLessThan(beside.length * 0.8);
    const snapshot = await run('lib/__tests__/__snapshots__/catalog-contract.test.ts.snap');
    expect(snapshot).toContain('lib/__tests__/catalog-contract.test.ts');
    expect(besideIn(snapshot)).toBeLessThan(beside.length * 0.8);
  }, 60_000);

  it('selects the test each snapshot belongs to', async () => {
    const snapshots = listFiles(root).filter((file: string) => /(^|\/)__snapshots__\/[^/]+\.snap$/.test(file));
    const owners = snapshots
      .map((snapshot: string) => snapshot.replace('__snapshots__/', '').replace(/\.snap$/, ''))
      .filter((owner: string) => existsSync(join(root, owner)));
    expect(owners.length).toBeGreaterThan(0);
    expect(await run(...snapshots)).toEqual(expect.arrayContaining(owners));
  }, 60_000);

  it('knows every generator the suite runs, and what each is built from', () => {
    const pkg = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8')) as { scripts: Record<string, string> };
    const scriptsOf = (command: string): string[] =>
      command.split('&&').flatMap((part) => {
        const named = /pnpm run ([\w:-]+)/.exec(part);
        if (named) return scriptsOf(pkg.scripts[named[1]!]!);
        return [...part.matchAll(/(scripts\/[\w./-]+\.(?:ts|mjs))/g)].map((m) => m[1]!);
      });
    const setup = readFileSync(join(root, 'scripts/vitest-global-gen.ts'), 'utf8');
    const setupGenerators = [...setup.matchAll(/from '\.\/([\w-]+)'/g)].map((m) => `scripts/${m[1]}.ts`);
    // A new generator here needs its output and inputs in GENERATED_FROM (or a reason it is linked by imports).
    expect(new Set([...scriptsOf(pkg.scripts['gen:code']!), ...setupGenerators])).toEqual(
      new Set(['scripts/gen-route-tree.ts', 'scripts/build-prepaint.ts']),
    );

    const prepaint = readFileSync(join(root, 'scripts/build-prepaint.ts'), 'utf8');
    expect(prepaint).toContain("const OUT = join(ROOT, 'lib', 'prepaint', 'generated.ts');");
    expect(prepaint).toContain("entryPoints: [join(ROOT, 'lib', 'prepaint', entry)]");
    const entries = [...prepaint.matchAll(/\bbundle\(\s*'([^']+)'\s*\)/g)].map((m) => `lib/prepaint/${m[1]}`);
    expect(entries.length).toBeGreaterThan(0);
    expect([...GENERATED_FROM['lib/prepaint/generated.ts']].sort()).toEqual(entries.sort());

    const routes = readFileSync(join(root, 'scripts/gen-route-tree.ts'), 'utf8');
    expect(routes).toContain("routesDirectory: join(root, 'app', 'routes')");
    expect(routes).toContain("generatedRouteTree: join(root, 'app', 'routeTree.gen.ts')");
    expect(GENERATED_FROM['app/routeTree.gen.ts']).toEqual(['app/routes/**']);
  });
});
