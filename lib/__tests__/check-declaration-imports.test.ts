import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { declarationImports, packageOf, unresolvedImports } from '../../.github/scripts/check-declaration-imports.mjs';

describe('check-declaration-imports', () => {
  it('reads the specifiers a declaration file imports, not the prose in its comments', () => {
    const text = [
      "/** Throws when the key is absent: the caller reads it from 'nothing'. */",
      'import type { A } from "pkg-a";',
      'import {',
      '  B,',
      '} from "pkg-b/sub";',
      'export * from "./local";',
      'import "side-effect";',
      'export declare const c: import("@scope/pkg-c/deep").C;',
      '// import("in-a-comment")',
    ].join('\n');
    expect(declarationImports(text).sort()).toEqual([
      './local',
      '@scope/pkg-c/deep',
      'pkg-a',
      'pkg-b/sub',
      'side-effect',
    ]);
  });

  it('names the package of a specifier', () => {
    expect(packageOf('@tanstack/router-core/dist/x')).toBe('@tanstack/router-core');
    expect(packageOf('react/jsx-runtime')).toBe('react');
  });

  const root = mkdtempSync(path.join(tmpdir(), 'decl-imports-'));
  afterAll(() => rmSync(root, { recursive: true, force: true }));

  it('reports a package that is not linked at the root, and nothing that resolves', () => {
    mkdirSync(path.join(root, 'node_modules/@tanstack/react-router'), { recursive: true });
    mkdirSync(path.join(root, 'types'), { recursive: true });
    writeFileSync(
      path.join(root, 'types/ambient.d.ts'),
      "declare module 'virtual-mod' {\n  export const v: number;\n}\n",
    );
    const out = path.join(root, '.cache/tsc/site/app');
    mkdirSync(out, { recursive: true });
    mkdirSync(path.join(root, 'app'), { recursive: true });
    writeFileSync(path.join(root, 'app/router.tsx'), '');
    // Left over from a source that is gone: tsc keeps what it emitted, and nothing imports it any more.
    writeFileSync(path.join(out, 'deleted.d.ts'), 'import type { Y } from "removed-package";');
    writeFileSync(
      path.join(out, 'router.d.ts'),
      [
        'import type { Register } from "@tanstack/react-router";',
        'import { readFileSync } from "node:fs";',
        'import type { v } from "virtual-mod";',
        'import type { X } from "@/lib/x";',
        'export declare const r: import("@tanstack/router-core").Route<Register>;',
      ].join('\n'),
    );
    expect([...unresolvedImports(path.join(root, '.cache/tsc'), root)]).toEqual([
      ['@tanstack/router-core', '.cache/tsc/site/app/router.d.ts'],
    ]);
  });
});
