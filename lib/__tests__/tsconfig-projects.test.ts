/**
 * The TypeScript projects partition the source (third-pass audit AR1 steps 1 to 3, AR4).
 *
 * The repository is six projects (tsconfig.json), each importing only those before it:
 *
 *   core     lib/core, lib/contract, lib/shared and four files
 *   engine   the Source-engine port
 *   lib      the shared logic: lib/, stores/, each feature's engine, net code, contracts and schemas
 *   backend  the Node servers, every endpoint and the route table, each feature's server, the tools and root configs
 *   site     the React app: the routes, components/, hooks/ and each feature's UI
 *   tests    every test outside the engine's, and testing/
 *
 * A change in one rechecks that project and, when its declarations changed, the projects above it; no
 * project compiles another's source, so no single program holds the whole repository (a 16 GB CI runner
 * could no longer fit it). `pnpm typecheck` builds seven: scripts/typecheck-projects.ts splits the site's files that
 * never reach the router into `ui`, below it, from the imports on disk. The rules hold for both lists. They are:
 *
 *  1. every source file belongs to exactly one project. A file in none is not typechecked at all and
 *     no editor finds a project for it; a file in two is checked twice under two sets of inputs.
 *  2. each project imports only itself and the projects below it. `tsc` fails on this too (TS6307),
 *     but it is not in the fast gate, and this failure names the import.
 *  3. the main vitest suite runs none of the engine project's tests (AR4's done-when), and the engine
 *     suite runs all of them.
 *
 * Globs cannot say "this directory except these files", so a project excludes what another owns and
 * that one names it in `files`. Check 1 is what keeps those lists honest: its failure names the file.
 */
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { EXCLUDE as mainExclude } from '../../vitest.config';
import engineSuite from '../../vitest.tf2.config';
import { engineProjectTests } from '../../vitest.engine-tests.mjs';
import {
  BUILT,
  COMMITTED,
  builtProjects,
  inProject,
  matches,
  readConfig,
  resolveImport,
  routerFree,
  sourceFiles,
  type Tsconfig,
} from '../../scripts/typecheck-projects';

const root = path.resolve(import.meta.dirname, '..', '..');

const solution = readConfig(root, 'tsconfig.json');
const files = sourceFiles(root);

type ProjectName = (typeof BUILT)[number];
/** A build: its projects in order, each of which may import itself and the ones before it, and who owns each file. */
function build(names: readonly ProjectName[], projects: Partial<Record<ProjectName, Tsconfig>>) {
  const owners = new Map(files.map((file) => [file, names.filter((name) => inProject(projects[name]!, file))]));
  return { names, projects, owners, filesOf: (name: ProjectName) => files.filter((file) => owners.get(file)?.[0] === name) };
}
type Build = ReturnType<typeof build>;

/** What tsconfig.json lists: what editors, Vite and oxlint read. */
const committed = build(
  COMMITTED,
  Object.fromEntries(COMMITTED.map((name) => [name, readConfig(root, `tsconfig.${name}.json`)])),
);
/** What `pnpm typecheck` builds. */
const built = build(BUILT, builtProjects(root));
const builds = [
  ['tsconfig.json', committed],
  ['pnpm typecheck', built],
] as const;

/** Every module specifier the compiler follows: imports, re-exports, `import()` and `typeof import()`. */
function specifiers(source: string): string[] {
  const code = source.replace(/\/\*[\s\S]*?\*\//g, '').replace(/(^|[^:'"`])\/\/.*$/gm, '$1');
  const found: string[] = [];
  const patterns = [
    /\b(?:import|export)\s+(?:type\s+)?(?:[^'"`;]*?\s+from\s+)?['"]([^'"]+)['"]/g,
    /\bimport\(\s*['"]([^'"]+)['"]/g,
  ];
  for (const re of patterns) for (const m of code.matchAll(re)) found.push(m[1]!);
  return found;
}

/**
 * `file -> import` for every import of `name`'s files that lands outside the `allowed` projects. The tests may import
 * a file no project owns (a script under `scripts/`): their program is not composite, so it checks what it pulls in.
 */
function leaks({ owners, filesOf }: Build, name: ProjectName, allowed: readonly ProjectName[]): string[] {
  const out: string[] = [];
  for (const file of filesOf(name)) {
    for (const spec of specifiers(readFileSync(path.join(root, file), 'utf8'))) {
      const to = resolveImport(root, file, spec);
      if (!to) continue;
      const owner = owners.get(to)?.[0];
      if (!owner && name === 'tests') continue;
      if (!owner || !allowed.includes(owner)) out.push(`${file} -> ${spec} (${owner ?? 'no project'})`);
    }
  }
  return out;
}

describe('the TypeScript projects', () => {
  it('finds the source', () => {
    expect(files.length).toBeGreaterThan(5000);
    expect(committed.filesOf('core').length).toBeGreaterThan(20);
    expect(committed.filesOf('engine').length).toBeGreaterThan(500);
    expect(committed.filesOf('lib').length).toBeGreaterThan(3000);
    expect(committed.filesOf('backend').length).toBeGreaterThan(1000);
    expect(committed.filesOf('site').length).toBeGreaterThan(3000);
    expect(committed.filesOf('tests').length).toBeGreaterThan(2000);
  });

  it.each(builds)('puts every source file in exactly one project (%s)', (_, { owners }) => {
    const orphans = files.filter((file) => owners.get(file)!.length === 0);
    // An ambient declaration file (`declare module 'x'`) types an import only in a program that loads it, so each
    // project whose files or whose dependencies' declarations import the module lists it.
    const shared = files
      .filter((file) => owners.get(file)!.length > 1 && !file.endsWith('.d.ts'))
      .map((file) => `${file} (${owners.get(file)!.join(', ')})`);
    // An orphan is in no project's `include`, or excluded by the one whose `include` it matches: add it to the
    // `files` of the project its imports put it in. A shared file is listed in one project and still included by
    // another: exclude it there.
    expect({ orphans, shared }).toEqual({ orphans: [], shared: [] });
  });

  it('lists only files that exist', () => {
    const missing = COMMITTED.flatMap((name) =>
      (committed.projects[name]!.files ?? []).filter((file) => !existsSync(path.join(root, file))),
    );
    expect(missing).toEqual([]);
  });

  it.each(builds)('builds each after the ones it imports (%s)', (_, { names, projects }) => {
    for (const [index, name] of names.entries()) {
      const below = names.slice(0, index).map((lower) => `./tsconfig.${lower}.json`);
      const refs = projects[name]!.references?.map((ref) => ref.path) ?? [];
      // The engine needs only core; every project above it references all the projects below.
      expect(refs, name).toEqual(name === 'engine' ? ['./tsconfig.core.json'] : below);
      // Every project but the tests is a dependency of another, so it must emit declarations.
      if (name !== 'tests') expect(projects[name]!.compilerOptions?.composite, name).toBe(true);
    }
  });

  it('lists the committed projects at the root, in build order', () => {
    expect(solution.files).toEqual([]);
    expect(solution.include).toBeUndefined();
    expect(solution.references?.map((ref) => ref.path)).toEqual(COMMITTED.map((name) => `./tsconfig.${name}.json`));
  });

  it.each(builds)('keeps each project free of the ones above it (%s)', (_, target) => {
    const { names } = target;
    // The tests are the top of the graph; the engine imports only itself and core, which are the two lowest.
    const found = Object.fromEntries(names.map((name, index) => [name, leaks(target, name, names.slice(0, index + 1))]));
    // A leak is an import of a project this one builds before. Move the imported module down, or register it from
    // above (lib/route/route-query.ts is registered by app/router.tsx), rather than move this file up. The split of
    // the site cannot cause one by itself: a leak from `ui` alone is a bug in scripts/typecheck-projects.ts.
    expect(found).toEqual(Object.fromEntries(names.map((name) => [name, []])));
    // It reads and parses every source file (~10k) synchronously: 0.8 s alone, but past vitest's 5 s default in a CI
    // shard whose other workers share the runner's disk and CPU (main's ci-after-promotion 48735224380, 48726842105).
  }, 60_000);

  it('splits the site, and changes no other project', () => {
    const ui = built.filesOf('ui');
    const code = (file: string): boolean => !file.endsWith('.d.ts');
    expect([...ui, ...built.filesOf('site')].filter(code).sort()).toEqual(committed.filesOf('site').filter(code).sort());
    // The split is what keeps the site's cold check well inside a 16 GB runner. If ui shrinks to nothing, a module
    // most components import has started to import the router: move the router's part of it out.
    expect(ui.length).toBeGreaterThan(1000);
    expect(ui.filter((file) => file.startsWith('app/'))).toEqual([]);
    for (const name of ['core', 'engine', 'lib', 'backend', 'tests'] as const) {
      expect(built.filesOf(name), name).toEqual(committed.filesOf(name));
    }
  });

  it('gives the tests the route tree the app registers', () => {
    // The site's declarations carry app/router.tsx's `Register` only into a program that loads app/router; without
    // it every link, navigation and search param in a test would be typed against no routes, with no error.
    expect(committed.projects.tests!.include?.some((pattern) => matches('testing/router-register.ts', pattern))).toBe(true);
    expect(readFileSync(path.join(root, 'testing/router-register.ts'), 'utf8')).toContain("from '@/app/router'");
  });
});

/** A ui file is typed without the route tree, so one that needs it must never be there: it would be `any`, silently. */
describe('the files below the router', () => {
  const split = (sources: Record<string, string>): string[] =>
    routerFree(
      Object.keys(sources).filter((file) => !file.startsWith('lib/')),
      (file) => sources[file]!,
      (_, spec) => ['.ts', '.tsx'].map((end) => spec.replace('@/', '') + end).find((file) => file in sources) ?? null,
    );

  it('keeps out a file that names the router, and everything that imports it', () => {
    const sources = {
      'components/Page.tsx': "import { Row } from '@/components/Row';",
      'components/Row.tsx': "import { Nav } from '@/components/Nav';",
      'components/Nav.tsx': "import { Link } from '@tanstack/react-router';",
      'components/Icon.tsx': "import { useMemo } from 'react';",
    };
    expect(split(sources)).toEqual(['components/Icon.tsx']);
    expect(split({ ...sources, 'components/Nav.tsx': '' })).toEqual(Object.keys(sources).sort());
  });

  it('follows type imports, re-exports, dynamic imports and modules of other projects', () => {
    expect(
      split({
        'components/a.ts': "import type { To } from '@/lib/links';",
        'components/b.ts': "export * from '@/lib/links';",
        'components/c.ts': "export const c = () => import('@/lib/links');",
        'components/d.ts': "export type D = typeof import('@/lib/links');",
        'components/e.ts': "import { plain } from '@/lib/plain';",
        'lib/links.ts': "import type { LinkProps } from '@tanstack/router-core';",
        'lib/plain.ts': 'export const plain = 1;',
      }),
    ).toEqual(['components/e.ts']);
  });

  it('keeps out Start, a cycle through the router, and all of app/', () => {
    expect(
      split({
        'app/helper.ts': 'export const x = 1;',
        'components/start.ts': "import { createServerFn } from '@tanstack/react-start';",
        'components/one.ts': "import '@/components/two';",
        'components/two.ts': "import '@/components/one'; import '@/components/start';",
        'components/query.ts': "import { useQuery } from '@tanstack/react-query';",
      }),
    ).toEqual(['components/query.ts']);
  });
});

/**
 * The root tsconfig.json has no files, so `tsc --noEmit` there checks nothing and exits 0. Nothing that
 * people or CI follow may say to run it: scripts and workflows call `pnpm typecheck` (or name a project
 * with `-p` / `-b`), and so do the documents a contributor reads first.
 */
describe('nothing runs a bare tsc', () => {
  const read = (file: string): string => readFileSync(path.join(root, file), 'utf8');
  const workflows = readdirSync(path.join(root, '.github/workflows')).map((name) => `.github/workflows/${name}`);
  const shell = readdirSync(path.join(root, 'scripts')).filter((name) => name.endsWith('.sh')).map((name) => `scripts/${name}`);
  const guides = [
    'CLAUDE.md',
    'CONTRIBUTING.md',
    'README.md',
    '.github/pull_request_template.md',
    'docs/architecture.md',
    'docs/codebase-overview.md',
    'docs/page-consistency.md',
    'docs/testing.md',
    'lib/CLAUDE.md',
    'features/CLAUDE.md',
    'app/CLAUDE.md',
    'components/CLAUDE.md',
    'server/CLAUDE.md',
  ];
  /** A `tsc` invocation: through a runner, or as the command of a script line. Prose that names the flag is not one. */
  const INVOCATION = /(?:pnpm exec|pnpm dlx|npx|node [^\s]*\/bin\/)\s*tsc\b[^\n`"]*/g;
  const namesAProject = (command: string): boolean => /\s(?:-p|--project|-b|--build|--version|--help)\b/.test(command);

  it('in package.json, the workflows, the shell scripts or the guides', () => {
    const scripts = Object.entries((JSON.parse(read('package.json')) as { scripts: Record<string, string> }).scripts)
      .filter(([, command]) => /(?:^|[\s&;])(?:node [^\s]*\/bin\/)?tsc\b/.test(command) && !namesAProject(command))
      .map(([name]) => `package.json: ${name}`);
    const prose = [...workflows, ...shell, ...guides].flatMap((file) =>
      [...read(file).matchAll(INVOCATION)].filter((m) => !namesAProject(m[0])).map((m) => `${file}: ${m[0].trim()}`),
    );
    expect([...scripts, ...prose]).toEqual([]);
  });
});

describe('the engine project and the test suites', () => {
  const engineTests = committed.filesOf('engine').filter((file) => /\.test\.tsx?$/.test(file));
  const engineInclude = engineSuite.test?.include ?? [];

  it('agrees with vitest.engine-tests.mjs on which tests are the engine project\'s', () => {
    const dirs = ['lib/tf2-game', 'lib/sp-game', 'lib/csgo-game', 'lib/tf2-hud', 'lib/tf2-loadout'];
    expect(engineProjectTests(dirs)).toEqual([...engineTests].sort());
    expect(engineTests.length).toBeGreaterThan(100);
  });

  it('runs none of them in the main suite', () => {
    expect(engineTests.filter((file) => !mainExclude.some((pattern) => path.matchesGlob(file, pattern)))).toEqual([]);
  });

  it('runs all of them in the engine suite', () => {
    expect(engineTests.filter((file) => !engineInclude.some((pattern) => path.matchesGlob(file, pattern)))).toEqual([]);
  });
});
