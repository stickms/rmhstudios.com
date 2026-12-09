/**
 * Every paid AI image generation spends from the one site-wide daily budget (`tryConsumeImageBudget`,
 * `lib/rmhark-ai/image-budget.server.ts`). The xAI credit is small, and a path that skips the budget lets one member
 * spend it for everyone: once it is gone, every image feature fails. Library collection covers shipped that way.
 *
 * A source file that calls `images.generate(` without calling `tryConsumeImageBudget(` fails here. File-level on
 * purpose (cheap and easy to read): the call and the reservation belong in the same function, which review checks.
 */
import { globSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const GENERATE = /\bimages\.generate\s*\(/;
const BUDGET = /\btryConsumeImageBudget\s*\(/;

function scan(): { calls: string[]; unbudgeted: string[] } {
  const all = globSync('{app,components,lib,hooks,features,server,scripts}/**/*.{ts,tsx}', {
    exclude: (f) => /node_modules|__tests__|\.test\./.test(String(f)),
  }).map(String);
  const calls: string[] = [];
  const unbudgeted: string[] = [];
  for (const f of all) {
    // Comments that explain the rule are fine; strip them before matching.
    const code = readFileSync(f, 'utf8')
      .replace(/\/\*[\s\S]*?\*\//g, '')
      .replace(/^\s*\/\/.*$/gm, '');
    if (!GENERATE.test(code)) continue;
    calls.push(f);
    if (!BUDGET.test(code)) unbudgeted.push(f);
  }
  return { calls: calls.sort(), unbudgeted: unbudgeted.sort() };
}

describe('AI image budget ratchet', () => {
  const found = scan();

  it('still finds the image generators', () => {
    expect(found.calls.length).toBeGreaterThan(0);
  });

  it('every file that generates an image reserves from the daily budget', () => {
    expect(
      found.unbudgeted,
      `Call tryConsumeImageBudget() from '@/lib/rmhark-ai/image-budget.server' before images.generate():\n  ${found.unbudgeted.join('\n  ')}`,
    ).toEqual([]);
  });
});
