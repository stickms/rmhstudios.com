/**
 * Swallowed `.catch(() => null)` sites only go DOWN.
 *
 * `promise.catch(() => null)` (also `undefined`, `{}`, `[]` or an empty block) turns an expected "not found" and a
 * real outage into the same value, so the page renders its empty state and the 500 is never seen. Use
 * `orFallback(promise, fallback, { source })` from `lib/errors/settle.ts`: same fallback, but an unexpected failure is
 * reported once, tagged with where it happened.
 *
 * One-directional ratchet, like the others in this folder:
 *  - a NEW swallowing catch fails (count above BASELINE): use `orFallback`;
 *  - converting some fails too until BASELINE is lowered to the new count, so the freed space cannot refill.
 *
 * Not counted: `request.json().catch(() => null)` and any `.json()` receiver (a body that is not JSON is the caller's
 * 400, not an outage), and tests. The count reads each file's syntax tree, so a comment or a string is not a call.
 */
import { globSync, readFileSync } from 'node:fs';
import * as ts from './ts-ast';
import { describe, expect, it } from 'vitest';

/** Lower this when you convert call sites. Never raise it. */
const BASELINE = 627;

function isEmptyValue(body: ts.ConciseBody): boolean {
  if (ts.isBlock(body)) return body.statements.length === 0;
  if (ts.isParenthesizedExpression(body)) return isEmptyValue(body.expression);
  if (body.kind === ts.SyntaxKind.NullKeyword) return true;
  if (ts.isIdentifier(body) && body.text === 'undefined') return true;
  if (ts.isObjectLiteralExpression(body)) return body.properties.length === 0;
  if (ts.isArrayLiteralExpression(body)) return body.elements.length === 0;
  return false;
}

function receiverIsJson(expr: ts.Expression): boolean {
  return (
    ts.isCallExpression(expr) && ts.isPropertyAccessExpression(expr.expression) && expr.expression.name.text === 'json'
  );
}

export function countSwallowedCatches(source: string, fileName = 'file.tsx'): number {
  const file = ts.createSourceFile(fileName, source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
  let n = 0;
  const visit = (node: ts.Node): void => {
    if (
      ts.isCallExpression(node) &&
      ts.isPropertyAccessExpression(node.expression) &&
      node.expression.name.text === 'catch' &&
      node.arguments.length === 1
    ) {
      const arg = node.arguments[0];
      if (
        arg &&
        (ts.isArrowFunction(arg) || ts.isFunctionExpression(arg)) &&
        arg.parameters.length === 0 &&
        isEmptyValue(arg.body) &&
        !receiverIsJson(node.expression.expression)
      ) {
        n += 1;
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return n;
}

function scan(): { total: number; top: [string, number][] } {
  const files = globSync('{app,components,features,hooks,stores,lib,server}/**/*.{ts,tsx}', {
    exclude: (f) => /node_modules|__tests__|\.test\.|routeTree\.gen|\.gen\./.test(String(f)),
  });
  let total = 0;
  const per: [string, number][] = [];
  for (const f of files) {
    const path = String(f);
    const n = countSwallowedCatches(readFileSync(path, 'utf8'), path);
    if (n) {
      total += n;
      per.push([path, n]);
    }
  }
  per.sort((a, b) => b[1] - a[1]);
  return { total, top: per.slice(0, 10) };
}

describe('swallowed .catch ratchet', () => {
  it('counts the empty-fallback forms, not comments, strings or .json()', () => {
    const source = [
      '// p.catch(() => null) in a comment',
      "const s = 'p.catch(() => null)';",
      'a.catch(() => null);',
      'b.catch(() => undefined);',
      'c.catch(() => {});',
      'd.catch(() => ({}));',
      'e.catch(() => []);',
      'request.json().catch(() => null);',
      'f.catch((e) => null);',
      'g.catch(() => fallback);',
      'h.catch(() => { log(); });',
    ].join('\n');
    expect(countSwallowedCatches(source)).toBe(5);
  });

  it('does not grow and is lowered as it shrinks', { timeout: 60_000 }, () => {
    const { total, top } = scan();
    const hint = `\nLargest: ${top.map(([f, n]) => `${f} (${n})`).join(', ')}`;
    expect(total, `swallowed .catch sites grew: use orFallback() from lib/errors/settle.${hint}`).toBeLessThanOrEqual(
      BASELINE,
    );
    expect(total, `swallowed .catch sites fell to ${total}: lower BASELINE to ${total}.${hint}`).toBeGreaterThanOrEqual(
      BASELINE,
    );
  });
});
