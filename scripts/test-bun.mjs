/**
 * `pnpm test:bun [path…]`: the unit suite on Bun's test runner, for a faster loop while working. A pilot.
 *
 * Bun reads the same test files (it answers `import … from 'vitest'` with its own API) and runs the suite in
 * about half the time. Every file passes on both runners, so a failure here is a failure: a file that fails is run again
 * in Vitest only to say whether the two disagree. `scripts/test-bun-setup.mjs` gives Bun the aliases Vitest has. Vitest stays
 * the suite of record: CI, the commit gate and `pnpm test` all use it.
 *
 * Bun is not a dependency of the repo, so CI does not install it: the one on your PATH is used when it is the pinned
 * version (an older one lacks much of `vi`), else pnpm fetches it once.
 */
import { spawnSync } from 'node:child_process';
import { globSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { availableParallelism, tmpdir } from 'node:os';
import path from 'node:path';
import { stripVTControlCharacters } from 'node:util';

const ROOT = path.resolve(import.meta.dirname, '..');
const BUN_VERSION = '1.5.0';

/** The files `pnpm test` would run, narrowed by the arguments the way Vitest narrows them. */
async function testFiles(filters) {
  const { EXCLUDE } = await import('../vitest.config.ts');
  const skipDirs = new Set(['node_modules', '.git', '.output', '.cache', '.claude', 'dist']);
  const wanted = filters.map((f) => path.relative(ROOT, path.resolve(f)).split(path.sep).join('/'));
  return globSync('**/*.test.{ts,tsx}', { cwd: ROOT, exclude: (name) => skipDirs.has(name) })
    .map((file) => file.split(path.sep).join('/'))
    .filter((file) => !EXCLUDE.some((pattern) => path.matchesGlob(file, pattern)))
    .filter((file) => wanted.length === 0 || wanted.some((w) => file.includes(w)))
    .sort();
}

function bunCommand() {
  const onPath = spawnSync('bun', ['--version'], { encoding: 'utf8' });
  if (onPath.status === 0 && onPath.stdout.trim() === BUN_VERSION) return ['bun'];
  return ['pnpm', '--allow-build=bun', `--package=bun@${BUN_VERSION}`, 'dlx', 'bun'];
}

/** The files a JUnit report says did not pass, plus those it never mentions (they did not load). */
function notPassed(report, files) {
  const suites = [...report.matchAll(/<testsuite [^>]*?file="([^"]+)"[^>]*>/g)];
  const failed = new Set();
  const seen = new Set();
  for (const [tag, file] of suites) {
    const rel = path.relative(ROOT, path.resolve(ROOT, file)).split(path.sep).join('/');
    seen.add(rel);
    if (Number(/failures="(\d+)"/.exec(tag)?.[1] ?? 0) + Number(/errors="(\d+)"/.exec(tag)?.[1] ?? 0) > 0)
      failed.add(rel);
  }
  return files.filter((file) => failed.has(file) || !seen.has(file));
}

const files = await testFiles(process.argv.slice(2));
if (files.length === 0) {
  console.error('No test files match.');
  process.exit(1);
}
const out = mkdtempSync(path.join(tmpdir(), 'test-bun-'));
const outfile = path.join(out, 'junit.xml');
const [command, ...prefix] = bunCommand();
const workers = Math.min(12, Math.max(2, Math.ceil(availableParallelism() * 1.5)));
const started = performance.now();
const run = spawnSync(
  command,
  [
    ...prefix,
    'test',
    '--preload=./scripts/test-bun-setup.mjs',
    `--parallel=${workers}`,
    '--only-failures',
    '--reporter=junit',
    `--reporter-outfile=${outfile}`,
    ...files.map((file) => `./${file}`),
  ],
  {
    cwd: ROOT,
    encoding: 'utf8',
    maxBuffer: 1 << 29,
    // CI: a snapshot that is missing is a failure, never a line added to the file Vitest wrote. The setup file takes
    // the value away again, so a test that asks whether this is CI hears the truth.
    env: { ...process.env, CI: process.env.CI || 'snapshots', NODE_ENV: 'test', LOG_LEVEL: process.env.LOG_LEVEL ?? 'silent' },
  },
);
const seconds = ((performance.now() - started) / 1000).toFixed(1);
let retry = files;
try {
  if (run.status === 0) retry = [];
  else retry = notPassed(readFileSync(outfile, 'utf8'), files);
} catch {
  console.error(run.error?.message ?? run.stderr.trim().split('\n').slice(-20).join('\n'));
  console.error('Bun left no report, so every file goes to Vitest.');
}
rmSync(out, { recursive: true, force: true });
console.log(`Bun: ${files.length - retry.length} of ${files.length} files passed in ${seconds} s.`);
// A failing run whose report blames no file is a runner fault, never a pass.
if (run.status !== 0 && retry.length === 0) retry = files;
if (retry.length === 0) process.exit(0);
console.log(stripVTControlCharacters(run.stderr).split('\n').slice(-120).join('\n'));
console.log(`These did not pass on Bun:\n${retry.map((f) => `  ${f}`).join('\n')}\nThe same files on Vitest:`);
const vitest = spawnSync('pnpm', ['exec', 'vitest', 'run', ...retry], { cwd: ROOT, stdio: 'inherit' });
if (vitest.status === 0) console.log('They pass on Vitest, so the runners disagree (a missing piece goes in scripts/test-bun-setup.mjs).');
process.exit(1);
