/**
 * The type annotations scripts/gen-route-tree.ts puts on the route tree. The generated file is `@ts-nocheck`, so a wrong
 * name in one would make every link and search param `any` with no error; these hold that the names are right.
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, expectTypeOf, it } from 'vitest';
import { annotateRouteTree, stripRouteTreeAnnotations } from '../../scripts/gen-route-tree';

const GENERATED = `const AboutRoute = AboutRouteImport.update({
  id: '/about',
  getParentRoute: () => rootRouteImport,
} as any)
const AVeryLongRoute =
  AVeryLongRouteImport.update({
    id: '/a/very/long',
  } as any)

const AboutRouteWithChildren = AboutRoute._addFileChildren(AboutRouteChildren)

const LongRouteWithChildren = LongRoute._addFileChildren(
  LongRouteChildren,
)
`;

describe('annotateRouteTree', () => {
  it('names the type of every route and of every route with children', () => {
    const annotated = annotateRouteTree(GENERATED);
    expect(annotated).toContain('const AboutRoute: typeof AboutRouteImport = AboutRouteImport.update({');
    expect(annotated).toContain('const AVeryLongRoute: typeof AVeryLongRouteImport =\n  AVeryLongRouteImport.update({');
    expect(annotated).toContain(
      'const AboutRouteWithChildren: ReturnType<typeof AboutRoute._addFileChildren<AboutRouteChildren>> = AboutRoute._addFileChildren(AboutRouteChildren)',
    );
    expect(annotated).toContain(
      'const LongRouteWithChildren: ReturnType<typeof LongRoute._addFileChildren<LongRouteChildren>> =',
    );
  });

  it('is undone exactly, and changes nothing the second time', () => {
    const annotated = annotateRouteTree(GENERATED);
    expect(stripRouteTreeAnnotations(annotated)).toBe(GENERATED);
    expect(annotateRouteTree(annotated)).toBe(annotated);
  });

  // The suite's global setup has just written it (scripts/vitest-global-gen.ts).
  it('covers the whole generated tree, with names the file declares', () => {
    const tree = readFileSync(path.resolve(import.meta.dirname, '../../app/routeTree.gen.ts'), 'utf8');
    // The generator changed its output if a route is left to be inferred: teach annotateRouteTree the new form.
    expect(tree.match(/^const \w+ =/gm)).toBeNull();
    const declared = new Set(
      [...tree.matchAll(/^(?:const|interface) (\w+)|import \{ Route as (\w+) \}/gm)].map((m) => m[1] ?? m[2]),
    );
    const named = [
      ...tree.matchAll(/^const \w+: (?:typeof (\w+)|ReturnType<typeof (\w+)\._addFileChildren<(\w+)>>) =/gm),
    ];
    expect(named.length).toBeGreaterThan(500);
    expect(named.flatMap((m) => m.slice(1).filter(Boolean)).filter((name) => !declared.has(name))).toEqual([]);
  });

  it('relies on update() returning the route it was called on', () => {
    // Checked by `pnpm typecheck`: if a router release returns another type, `typeof XRouteImport` is no longer exact.
    type AboutRoute = typeof import('@/app/routes/adaptive-intelligence').Route;
    expectTypeOf<ReturnType<AboutRoute['update']>>().toEqualTypeOf<AboutRoute>();
    expectTypeOf<AboutRoute>().not.toBeAny();
  });
});
