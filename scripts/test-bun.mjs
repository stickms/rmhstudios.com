/**
 * `pnpm test:bun [path…]`: the unit suite on Bun's test runner, for a faster loop while working. A pilot.
 *
 * Bun reads the same test files (it answers `import … from 'vitest'` with its own API) and runs the suite in
 * about 60% of the time. A few files lean on something only Vitest has (a snapshot's exact text, a Vite alias), so a file that fails
 * here is run again in Vitest and that second answer is the one reported. Vitest stays the suite of record: CI, the
 * commit gate and `pnpm test` all use it.
 *
 * Bun is not a dependency of the repo, so CI does not install it: the one on your PATH is used, or pnpm fetches the
 * pinned version once.
 */
import { spawnSync } from 'node:child_process';
import { globSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { availableParallelism, tmpdir } from 'node:os';
import path from 'node:path';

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
  if (onPath.status === 0) return ['bun'];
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
    env: { ...process.env, NODE_ENV: 'test', LOG_LEVEL: process.env.LOG_LEVEL ?? 'silent' },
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
console.log(`Asking Vitest about ${retry.length} that did not:\n${retry.map((f) => `  ${f}`).join('\n')}`);
process.exit(spawnSync('pnpm', ['exec', 'vitest', 'run', ...retry], { cwd: ROOT, stdio: 'inherit' }).status ?? 1);
