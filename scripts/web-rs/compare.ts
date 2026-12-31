/**
 * Holds logic that moved to Rust to the TypeScript it came from. `web-rs/crates/<crate>/compare/<area>.ts` exports
 * `cases(count)`: questions, each with the TypeScript's answer. A question is JSON and says all that is needed to answer
 * it. `tests/<area>.rs` answers them in Rust (`tests/common/mod.rs`), and answers are compared by a hash.
 *
 *   pnpm rs:compare <crate> <area>           # writes the questions the crate's tests keep, and asks them
 *   pnpm rs:compare <crate> <area> 5000      # that many, asked now and not kept
 *   pnpm rs:compare <crate> <area> 5000 --why 17   # both answers to one, side by side
 */
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { canonical, hash } from './trace-lines';

export type Case = { ask: unknown; got: unknown };
export type Cases = (count: number) => Iterable<Case> | AsyncIterable<Case>;

const ROOT = join(import.meta.dirname, '../..');
const args = process.argv.slice(2);
const whyAt = args.indexOf('--why');
const why = whyAt < 0 ? undefined : Number(args.splice(whyAt, 2)[1]);
const [crate, area, count] = args;
if (!crate || !area) throw new Error('pnpm rs:compare <crate> <area> [count] [--why n]');

const home = join(ROOT, 'web-rs/crates', crate);
const { cases, KEPT = 40 } = (await import(pathToFileURL(join(home, 'compare', `${area}.ts`)).href)) as {
  cases: Cases;
  KEPT?: number;
};
const work = mkdtempSync(join(tmpdir(), 'compare-'));
// Thousands of cases are gigabytes.
process.on('exit', () => rmSync(work, { recursive: true, force: true }));
const file = count ? join(work, 'cases.jsonl') : join(home, 'tests/cases', `${area}.jsonl`);
const lines: string[] = [];
let wanted: Case | undefined;
for await (const one of cases(count ? Number(count) : KEPT)) {
  if (lines.length === why) wanted = one;
  lines.push(`{"ask":${JSON.stringify(one.ask)},"got":${hash(canonical(one.got))}}`);
}
writeFileSync(file, `${lines.join('\n')}\n`);
const run = spawnSync('cargo', ['test', '--release', '--locked', '-p', crate, '--test', area, '--', '--nocapture'], {
  cwd: join(ROOT, 'web-rs'),
  stdio: ['ignore', 'inherit', 'inherit'],
  env: { ...process.env, CASES: file, ...(wanted ? { WHY: String(why), WHY_OUT: join(work, 'rust.json') } : {}) },
});
if (wanted) {
  const pretty = (text: string) => JSON.stringify(JSON.parse(text), null, 1);
  writeFileSync(join(work, 'rust.json'), pretty(readFileSync(join(work, 'rust.json'), 'utf8')));
  writeFileSync(join(work, 'typescript.json'), pretty(canonical(wanted.got)));
  console.log(JSON.stringify(wanted.ask).slice(0, 2000));
  spawnSync('diff', ['-U2', 'rust.json', 'typescript.json'], { cwd: work, stdio: 'inherit' });
}
process.exit(run.status ?? 1);
