/**
 * Generate `app/routeTree.gen.ts` without starting Vite.
 *
 * The file is not tracked (`.gitignore`): it is a function of `app/routes/`, and when it
 * was committed every PR that added a page edited the same import and `FileRoutesBy*`
 * blocks, so two PRs that each added a route conflicted. Vite's TanStack Start plugin
 * writes it on `vite dev` and `vite build`; this script writes the same file for the
 * tools that never start Vite (tsc, eslint, vitest, the docs generator), with a type
 * annotation on each route (`annotateRouteTree`). The two run the same code.
 *
 * Same generator version as Start (`@tanstack/router-generator`, pinned to the one
 * `@tanstack/start-plugin-core` depends on) and the same options Start derives from
 * `vite.config.ts`: srcDirectory `app`, routes in `app/routes`.
 *
 *     pnpm gen:routes
 */
import { chmod, chown, readFile, rename, stat, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Generator, getConfig } from '@tanstack/router-generator';

const ROUTE = /^const (\w+) =(\s+)(\w+)\.update\(\{/gm;
const PARENT = /^const (\w+) =(\s+)(\w+)\._addFileChildren\((\s*)(\w+)(,?\s*)\)/gm;
const ANNOTATION = /^(const \w+): (?:typeof \w+|ReturnType<typeof \w+\._addFileChildren<\w+>>) =/gm;

/**
 * Names each route's type instead of leaving it to be inferred.
 *
 * The site project emits declarations, and TypeScript spells an inferred route type out in full: its options, and its
 * parent's type inside it, twice, at every level. The tree's declarations were 7.6 MB, one leaf endpoint was 985 KB, and
 * emitting them took longer (118 s) than checking the site (67 s). Written as a name they are 0.6 MB and 16 s.
 *
 * The names are the same types, not looser ones: `update()` returns `this`, and `_addFileChildren` is named by its own
 * return type for these children. lib/__tests__/gen-route-tree.test.ts holds the router to the first; the generated file
 * is `@ts-nocheck`, so a wrong name there would be `any` with no error, and the same test checks every name exists.
 */
export function annotateRouteTree(source: string): string {
  return source
    .replace(ROUTE, 'const $1: typeof $3 =$2$3.update({')
    .replace(PARENT, 'const $1: ReturnType<typeof $3._addFileChildren<$5>> =$2$3._addFileChildren($4$5$6)');
}

/** The file as the generator wrote it, for its own comparison with what it would write now. */
export function stripRouteTreeAnnotations(source: string): string {
  return source.replace(ANNOTATION, '$1 =');
}

/**
 * The generator's file system, hiding the annotations when it reads the route tree: it compares the file with what it
 * would write, so a current tree is left alone instead of being written twice on every run.
 */
function plainFileSystem(routeTree: string): NonNullable<ConstructorParameters<typeof Generator>[0]['fs']> {
  const isRouteTree = (file: string): boolean => resolve(file) === routeTree;
  return {
    stat: async (file) => {
      const { mtimeMs, mode, uid, gid } = await stat(file, { bigint: true });
      return { mtimeMs, mode: Number(mode), uid: Number(uid), gid: Number(gid) };
    },
    rename,
    chmod,
    chown,
    writeFile: (file, content) => writeFile(file, content),
    readFile: async (file) => {
      try {
        const [content, { mtimeMs }] = await Promise.all([readFile(file, 'utf8'), stat(file, { bigint: true })]);
        return { stat: { mtimeMs }, fileContent: isRouteTree(file) ? stripRouteTreeAnnotations(content) : content };
      } catch (error) {
        if ((error as NodeJS.ErrnoException).code === 'ENOENT') return 'file-not-existing';
        throw error;
      }
    },
  };
}

/** Writes `app/routeTree.gen.ts` (the generator leaves the file alone when nothing changed). */
export async function generateRouteTree(root: string = process.cwd()): Promise<void> {
  const config = getConfig(
    {
      target: 'react',
      routesDirectory: join(root, 'app', 'routes'),
      generatedRouteTree: join(root, 'app', 'routeTree.gen.ts'),
      // The footer Start's plugin appends (start-plugin-core `route-tree-footer`): it
      // registers this app's router type with Start. app/ has no start.ts, so no `config` line.
      routeTreeFileFooter: [
        "import type { getRouter } from './router.tsx'\nimport type { createStart } from '@tanstack/react-start'\ndeclare module '@tanstack/react-start' {\n  interface Register {\n    ssr: true\n    router: Awaited<ReturnType<typeof getRouter>>\n  }\n}",
      ],
    },
    root,
  );
  const routeTree = resolve(config.generatedRouteTree);
  await new Generator({ config, root, fs: plainFileSystem(routeTree) }).run();
  // After the run, not as it writes: a tree Vite wrote is current to the generator, which then writes nothing.
  const written = await readFile(routeTree, 'utf8');
  const annotated = annotateRouteTree(written);
  if (annotated !== written) await writeFile(routeTree, annotated);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  await generateRouteTree();
  process.stdout.write('wrote app/routeTree.gen.ts\n');
}
