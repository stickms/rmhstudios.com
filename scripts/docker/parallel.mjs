#!/usr/bin/env node
/**
 * Runs shell commands side by side and fails unless every one of them succeeds.
 *
 * Why: a Dockerfile RUN chains its steps with `&&`, so two steps that do not depend on each other still run one after
 * the other. The image build has two such pairs: the pre-paint bundle beside the island build (vite-builder), and the
 * three checks of `build-gates` (bundle budget, entry composition, static-layer equality). A shell `a & b; wait` would
 * do it, but `wait` with several jobs is easy to get wrong (a plain `wait` returns 0 whatever the jobs did), and the
 * jobs' logs interleave line by line. This waits for every command, prints each one's output in one block when it
 * ends (so a failure's log reads as it would alone), and exits 1 if any command exited non-zero or was killed by a
 * signal. Nothing is killed early: a failing check still lets the others finish, so one build log shows every failure.
 *
 * Usage: node scripts/docker/parallel.mjs '<command>' '<command>' ...   (each is run with `sh -c`)
 */
import { spawn } from 'node:child_process';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

/**
 * Runs `commands` at once. `write` receives each command's report block as it ends. Resolves to one result per
 * command, in argument order: `{ command, code, signal, ok, seconds, output }`.
 *
 * @param {string[]} commands
 * @param {{ write?: (text: string) => unknown, shell?: string }} [options]
 */
export function runParallel(commands, { write = (text) => process.stdout.write(text), shell = 'sh' } = {}) {
  return Promise.all(
    commands.map(
      (command) =>
        new Promise((done) => {
          const started = Date.now();
          const chunks = [];
          const child = spawn(shell, ['-c', command], { stdio: ['ignore', 'pipe', 'pipe'] });
          child.stdout.on('data', (c) => chunks.push(c));
          child.stderr.on('data', (c) => chunks.push(c));
          let finished = false;
          const finish = (code, signal) => {
            if (finished) return; // 'error' can be followed by 'close'
            finished = true;
            const output = Buffer.concat(chunks).toString('utf8');
            const seconds = (Date.now() - started) / 1000;
            const ok = code === 0;
            const status = signal ? `killed by ${signal}` : `exit ${code}`;
            write(
              `[parallel] ── ${command}\n${output}${output && !output.endsWith('\n') ? '\n' : ''}` +
                `[parallel] ${ok ? 'ok' : 'FAILED'} (${status}, ${seconds.toFixed(1)} s): ${command}\n`,
            );
            done({ command, code, signal, ok, seconds, output });
          };
          child.on('error', (error) => {
            chunks.push(Buffer.from(`${error.message}\n`));
            finish(null, null);
          });
          child.on('close', finish);
        }),
    ),
  );
}

const invokedDirectly =
  process.argv[1] !== undefined && import.meta.url === pathToFileURL(resolve(process.argv[1])).href;
if (invokedDirectly) {
  const commands = process.argv.slice(2);
  if (commands.length === 0) {
    console.error("usage: parallel.mjs '<command>' ['<command>' ...]");
    process.exit(2);
  }
  const results = await runParallel(commands);
  const failed = results.filter((r) => !r.ok);
  if (failed.length > 0) {
    for (const r of failed) console.error(`[parallel] FAILED: ${r.command}`);
    process.exit(1);
  }
}
