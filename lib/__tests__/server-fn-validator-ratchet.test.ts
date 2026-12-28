/**
 * No identity validator on a server function (security audit, 2026-12).
 *
 * A server function is its own HTTP endpoint, and a GET one takes its input as JSON the caller wrote. A validator such
 * as `.validator((id: string) => id)` checks nothing at run time (the type is erased), so an object like `{ "not": "" }`
 * reached a database `where` as a filter: the list page disclosed the members of private lists that way, and the
 * community invite page answered "valid" without a real code. Validate the input instead, with
 * `stringParam` / `stringParams` from `@/lib/route/server-fn-input` or a parser of your own.
 *
 * There is no allowlist: every server function in the site checks its input.
 */
import { globSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

// `.validator((x: T) => x)`: the parameter handed back unchanged under a type that claims a shape. `(x: unknown) => x`
// is not caught: the handler then sees `unknown` and TypeScript makes it check the value before using it.
const IDENTITY = /\.validator\(\s*\(\s*(\w+)\s*(?::(?!\s*unknown\s*\))[^)]*)?\)\s*=>\s*\1\s*\)/;

function offenders(): string[] {
  const files = globSync('{app,components,lib,hooks,stores,features}/**/*.{ts,tsx}', {
    exclude: (f) => /node_modules|__tests__|\.test\./.test(String(f)),
  });
  return files
    .map(String)
    .filter((f) => {
      const code = readFileSync(f, 'utf8')
        .replace(/\/\*[\s\S]*?\*\//g, '')
        .replace(/^\s*\/\/.*$/gm, '');
      return IDENTITY.test(code);
    })
    .sort();
}

describe('server function validator ratchet', () => {
  it('the pattern catches the identity validators it is for', () => {
    expect(IDENTITY.test('.validator((id: string) => id)')).toBe(true);
    expect(IDENTITY.test('.validator((input: { slug: string; code: string }) => input)')).toBe(true);
    expect(IDENTITY.test('.validator((x) => x)')).toBe(true);
    expect(IDENTITY.test('.validator(stringParam)')).toBe(false);
    expect(IDENTITY.test('.validator((input: unknown) => schema.parse(input))')).toBe(false);
    expect(IDENTITY.test('.validator((data: unknown) => data)')).toBe(false);
  });

  it('no server function hands its input through unchecked', () => {
    const found = offenders();
    expect(
      found,
      `Validate the input at run time (stringParam / stringParams from '@/lib/route/server-fn-input'):\n  ${found.join('\n  ')}`,
    ).toEqual([]);
  });
});
