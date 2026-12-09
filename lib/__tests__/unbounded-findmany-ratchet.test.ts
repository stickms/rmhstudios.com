/**
 * Unbounded `findMany` sites only go DOWN.
 *
 * `prisma.x.findMany({ where })` with no `take` (and no `cursor`) returns every matching row. That is fine for a
 * 12-row reference table and a memory and latency cliff for anything a user can grow (posts, notifications, messages,
 * ledger rows). A page of the site is only as fast as its biggest unbounded read.
 *
 * Give the call a `take` (page it, or cap it with a number you can defend), or, when the set is bounded by
 * construction, say so on the line above the call:
 *
 *   // bounded: one row per game in the catalog (about 40)
 *   const rows = await prisma.gameMeta.findMany({ where: { active: true } });
 *
 * One-directional ratchet, like the others in this folder:
 *  - a NEW unbounded, unannotated `findMany` fails (count above BASELINE);
 *  - fixing or annotating some fails too until BASELINE is lowered to the new count.
 *
 * Counted: a `.findMany(` call whose argument is absent or an object literal with no `take` / `cursor` property and no
 * spread. A `where: { id: { in: [...] } }` lookup is bounded by its list and not counted. A call built from a variable or a spread is not counted (the shape is not visible here). Tests are skipped.
 * The count reads each file's syntax tree, so a comment or a string is not a call.
 */
import { globSync, readFileSync } from 'node:fs';
import * as ts from './ts-ast';
import { describe, expect, it } from 'vitest';

/** Lower this when you fix or annotate sites. Never raise it. */
const BASELINE = 730;

const BOUNDED_NOTE = /\/\/\s*bounded:\s*\S/;

/** `where: { id: { in: [...] } }`: a primary-key lookup is bounded by the list the caller already holds. */
function isPrimaryKeyIn(arg: ts.ObjectLiteralExpression): boolean {
  const where = arg.properties.find((p) => propName(p) === 'where');
  if (!where || !ts.isPropertyAssignment(where) || !ts.isObjectLiteralExpression(where.initializer)) return false;
  const id = where.initializer.properties.find((p) => propName(p) === 'id');
  if (!id || !ts.isPropertyAssignment(id) || !ts.isObjectLiteralExpression(id.initializer)) return false;
  return id.initializer.properties.some((p) => propName(p) === 'in');
}

function propName(p: ts.ObjectLiteralElementLike): string | undefined {
  if (ts.isSpreadAssignment(p)) return '...';
  const n = p.name;
  if (n && (ts.isIdentifier(n) || ts.isStringLiteral(n))) return n.text;
  return undefined;
}

export function countUnboundedFindMany(source: string, fileName = 'file.ts'): number {
  const file = ts.createSourceFile(fileName, source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
  const lines = source.split('\n');
  let n = 0;
  const visit = (node: ts.Node): void => {
    if (
      ts.isCallExpression(node) &&
      ts.isPropertyAccessExpression(node.expression) &&
      node.expression.name.text === 'findMany'
    ) {
      const arg = node.arguments[0];
      let unbounded = false;
      if (arg === undefined) unbounded = true;
      else if (ts.isObjectLiteralExpression(arg)) {
        const names = arg.properties.map(propName);
        unbounded =
          !names.includes('take') && !names.includes('cursor') && !names.includes('...') && !isPrimaryKeyIn(arg);
      }
      if (unbounded) {
        const line = file.getLineAndCharacterOfPosition(node.expression.name.getStart(file)).line;
        // `// bounded: why` on the call's own line, or on either of the two lines above it.
        const noted = [line, line - 1, line - 2].some((i) => BOUNDED_NOTE.test(lines[i] ?? ''));
        if (!noted) n += 1;
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return n;
}

function scan(): { total: number; top: [string, number][] } {
  const files = globSync('{app,components,features,hooks,lib,server}/**/*.{ts,tsx}', {
    exclude: (f) => /node_modules|__tests__|\.test\.|routeTree\.gen|\.gen\./.test(String(f)),
  });
  let total = 0;
  const per: [string, number][] = [];
  for (const f of files) {
    const path = String(f);
    const n = countUnboundedFindMany(readFileSync(path, 'utf8'), path);
    if (n) {
      total += n;
      per.push([path, n]);
    }
  }
  per.sort((a, b) => b[1] - a[1]);
  return { total, top: per.slice(0, 10) };
}

describe('unbounded findMany ratchet', () => {
  it('counts unbounded calls, honours the bounded note, ignores comments and strings', () => {
    const source = [
      '// db.x.findMany({ where }) in a comment',
      "const s = 'db.x.findMany({})';",
      'await db.a.findMany({ where: { id } });',
      'await db.b.findMany();',
      'await db.c.findMany({ where, take: 20 });',
      'await db.d.findMany({ where, cursor: { id }, skip: 1 });',
      'await db.e.findMany({ ...args });',
      'await db.f.findMany(args);',
      'await db.i.findMany({ where: { id: { in: ids } } });',
      '// bounded: one row per catalog game',
      'await db.g.findMany({ where });',
      'await db.h.findMany({ where }); // bounded: fixed enum table',
    ].join('\n');
    expect(countUnboundedFindMany(source)).toBe(2);
  });

  it('does not grow and is lowered as it shrinks', { timeout: 60_000 }, () => {
    const { total, top } = scan();
    const hint = `\nLargest: ${top.map(([f, n]) => `${f} (${n})`).join(', ')}`;
    expect(
      total,
      `unbounded findMany sites grew: add take/cursor, or a "// bounded: why" note.${hint}`,
    ).toBeLessThanOrEqual(BASELINE);
    expect(
      total,
      `unbounded findMany sites fell to ${total}: lower BASELINE to ${total}.${hint}`,
    ).toBeGreaterThanOrEqual(BASELINE);
  });
});
