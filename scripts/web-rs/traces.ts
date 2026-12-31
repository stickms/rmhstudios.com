/**
 * Proves a game's engine in Rust equal to its TypeScript one (docs/rust-games.md). `web-rs/games/<id>/trace.ts` plays
 * games here; each line written is one of them: the state it began with, every act with a hash of the state after it
 * (0 for an act that was refused), and the last state. `kit::trace` repeats them in Rust. A game whose states are too
 * large for that exports `line` instead (Altair).
 *
 *   pnpm games:traces <id>             # the 12 games the crate's tests keep
 *   pnpm games:traces <id> 4000        # that many, played and compared now, on every core
 */
import { execFileSync, spawn } from 'node:child_process';
import { createWriteStream, mkdtempSync, rmSync } from 'node:fs';
import { availableParallelism, tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { finished } from 'node:stream/promises';
import { KEPT, line, type Trace } from './trace-lines';

const ROOT = join(import.meta.dirname, '../..');
const [id, count = String(KEPT), from] = process.argv.slice(2);
if (!id) throw new Error('which game? pnpm games:traces <id> [count]');

async function write(to: NodeJS.WritableStream, first: number, step: number, last: number) {
  const game = (await import(pathToFileURL(join(ROOT, 'web-rs/games', id!, 'trace.ts')).href)) as {
    trace?: Trace;
    /** A format of the game's own, one run a line, with its own `tests/traces.rs`. */
    line?: (seed: number) => string;
  };
  for (let seed = first; seed <= last; seed += step) to.write(game.line ? game.line(seed) : await line(game.trace!, seed));
}

const cargo = (env: Record<string, string>) =>
  execFileSync('cargo', ['test', '--release', '--locked', '-p', id, '--test', 'traces', '--', '--nocapture'], {
    cwd: join(ROOT, 'web-rs'),
    stdio: 'inherit',
    env: { ...process.env, ...env },
  });

const kept = join(ROOT, 'web-rs/games', id, 'tests/traces.jsonl');
if (from) {
  // One of the processes below.
  await write(process.stdout, Number(from), availableParallelism(), Number(count));
} else if (Number(count) <= KEPT) {
  const file = createWriteStream(kept);
  await write(file, 1, 1, Number(count));
  file.end();
  await finished(file);
  cargo({});
} else {
  const folder = mkdtempSync(join(tmpdir(), 'traces-'));
  try {
    const files = Array.from({ length: availableParallelism() }, (_, i) => join(folder, `${i}.jsonl`));
    await Promise.all(
      files.map((file, i) => {
        const args = [...process.execArgv, process.argv[1]!, id, count, String(i + 1)];
        const child = spawn(process.execPath, args, {
          stdio: ['ignore', 'pipe', 'inherit'],
        });
        const out = createWriteStream(file);
        child.stdout.pipe(out);
        const ended = new Promise<void>((done, failed) =>
          child.on('exit', (code) => (code ? failed(new Error(`exit ${code}`)) : done())),
        );
        return Promise.all([finished(out), ended]);
      }),
    );
    cargo({ TRACES: files.join(':') });
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}
