// The web container's process 1: a cluster primary that keeps its workers alive.
//
// WHY THIS EXISTS (2026-10-21): production builds with NITRO_PRESET=node-cluster,
// whose generated `.output/server/index.mjs` forks NITRO_CLUSTER_WORKERS workers
// ONCE and never replaces one that dies. Apache's error log showed the result:
// a worker dies (every connection it held resets in the same millisecond,
// AH01102), the site limps on at half capacity, the second one dies, nothing is
// listening (AH00957 "Connection refused"), the primary has nothing left to run
// and exits, and Docker restarts the container — 503 "Service Unavailable" for
// everyone until it has booted again. Whatever kills a worker, one dead worker
// must not take the site down. This primary:
//
//   - replaces a worker that exits, with a backoff when they keep dying at boot
//     (a crash loop must not spin the CPU), and logs HOW it died: `signal
//     SIGKILL` with no exit code is the kernel's OOM killer, the evidence we did
//     not have.
//   - forwards SIGTERM / SIGINT to the workers and waits for them, bounded, so
//     `docker stop` reaches them. Only PID 1 receives Docker's signal; under
//     Nitro's primary the workers never saw it, so server/nitro/drain.ts never
//     drained a buffer on a deploy.
//
// It also runs the Rust web server (web-rs/, docs/web-rs.md) when the build has one, and keeps it alive the same way.
// That one then listens on PORT, draws the pages that have moved to Rust and hands everything else to the workers,
// which listen on a port of their own on the loopback. WEB_RS=0 leaves it out: the workers answer on PORT and React
// draws every page, which is also how a build without it (dev, `pnpm start`) runs.
//
// It runs the very same `.output/server/worker.mjs` Nitro's primary would, with
// the same WORKER_ID numbering. A build without the cluster preset has no
// worker.mjs; then this just runs the single-process server in place.
//
// Plain ESM, no dependencies: it is copied into the runtime image as-is.

import { spawn } from 'node:child_process';
import cluster from 'node:cluster';
import { existsSync, writeFileSync, renameSync } from 'node:fs';
import os from 'node:os';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const serverDir = resolve(process.env.WEB_SERVER_DIR || '.output/server');
const workerEntry = resolve(serverDir, 'worker.mjs');
/** The Rust web server, and what the Vite build left for it (scripts/web-rs/bridge.ts). */
const frontEntry = resolve(process.env.WEB_RS_BIN || 'web-rs/rmh-web');
const frontBuild = resolve(serverDir, 'web-rs.json');

/** A worker that dies sooner than this after starting counts as a failed boot. */
const EARLY_DEATH_MS = 10_000;
const BACKOFF_START_MS = 500;
const BACKOFF_MAX_MS = 30_000;
/** How long SIGTERM waits for the workers to drain before forcing the exit (Docker SIGKILLs at 10 s). */
const SHUTDOWN_GRACE_MS = 8_000;

const log = (msg) => console.log(`[web-cluster] ${msg}`);

if (!existsSync(workerEntry)) {
  // Not a node-cluster build: the server is single-process, nothing to supervise.
  await import(pathToFileURL(resolve(serverDir, 'index.mjs')).href);
} else if (cluster.isPrimary) {
  const count =
    Number.parseInt(process.env.NITRO_CLUSTER_WORKERS || '', 10) || Math.max(1, os.cpus().length);
  cluster.setupPrimary({ exec: workerEntry });

  const hasFront = process.env.WEB_RS !== '0' && existsSync(frontEntry) && existsSync(frontBuild);
  const port = Number.parseInt(process.env.PORT || '', 10) || 7005;
  const appPort = Number.parseInt(process.env.WEB_APP_PORT || '', 10) || port + 10_000;
  /** Behind the Rust server the workers are its alone to reach. */
  const workerEnv = hasFront
    ? { PORT: String(appPort), NITRO_PORT: String(appPort), HOST: '127.0.0.1', NITRO_HOST: '127.0.0.1' }
    : {};

  /** WORKER_ID → { startedAt, failures } */
  const slots = new Map();
  let shuttingDown = false;
  const listening = new Set();
  const stateFile = process.env.WEB_WORKER_STATE_FILE || resolve(os.tmpdir(), 'rmh-web-workers.json');
  const reportWorkers = () => {
    const temporary = `${stateFile}.${process.pid}.tmp`;
    writeFileSync(temporary, JSON.stringify({ expected: count, listening: listening.size }));
    renameSync(temporary, stateFile);
  };
  reportWorkers();

  const fork = (id) => {
    const worker = cluster.fork({ ...workerEnv, WORKER_ID: String(id) });
    const slot = slots.get(id) ?? { failures: 0, startedAt: 0, timer: null, listened: false };
    slot.startedAt = Date.now();
    slot.listened = false;
    slot.worker = worker;
    slots.set(id, slot);
    worker.on('listening', () => {
      slot.listened = true;
      listening.add(id);
      reportWorkers();
    });
    worker.on('exit', (code, signal) => {
      listening.delete(id);
      reportWorkers();
      replace(slot, `worker ${id} (pid ${worker.process.pid})`, code, signal, () => fork(id));
    });
  };

  /** Starts another of what has just exited, later each time if it keeps dying before it is up. */
  const replace = (slot, name, code, signal, start) => {
    if (shuttingDown) return;
    const lived = Date.now() - slot.startedAt;
    // One that died before it ever listened failed to boot, however
    // long it took to fail: keep backing off rather than resetting to an
    // immediate respawn just because a slow boot crossed EARLY_DEATH_MS.
    slot.failures = lived < EARLY_DEATH_MS || !slot.listened ? slot.failures + 1 : 0;
    const delay = slot.failures === 0 ? 0 : Math.min(BACKOFF_MAX_MS, BACKOFF_START_MS * 2 ** (slot.failures - 1));
    const how = signal
      ? `signal ${signal}${signal === 'SIGKILL' ? ' (likely the OOM killer)' : ''}`
      : `code ${code}`;
    log(
      `${name} exited with ${how} after ${Math.round(lived / 1000)}s — ` +
        `replacing it${delay ? ` in ${delay}ms (failed boot #${slot.failures})` : ''}`,
    );
    slot.timer = setTimeout(() => {
      slot.timer = null;
      if (!shuttingDown) start();
    }, delay);
  };

  // It listens within milliseconds or exits, so one that was up for EARLY_DEATH_MS had booted.
  const front = { failures: 0, startedAt: 0, timer: null, listened: true, process: null };
  const startFront = () => {
    front.startedAt = Date.now();
    front.process = spawn(frontEntry, {
      env: { ...process.env, PORT: String(port), APP_PORT: String(appPort), WEB_RS_BUILD: frontBuild },
      stdio: 'inherit',
    });
    // `error` when it could not be started at all (then there is no `exit`), `exit` when it stopped.
    const name = `the Rust server (pid ${front.process.pid})`;
    front.process.once('error', (error) => {
      if (front.process?.pid !== undefined) return;
      front.process = null;
      replace(front, `the Rust server (${error.message})`, 1, null, startFront);
    });
    front.process.once('exit', (code, signal) => {
      front.process = null;
      replace(front, name, code, signal, startFront);
      if (shuttingDown) exitWhenStopped();
    });
  };
  if (hasFront) startFront();

  for (let i = 1; i <= count; i++) fork(i);
  log(`primary ${process.pid} supervising ${count} worker(s) from ${workerEntry}${hasFront ? ` behind ${frontEntry}` : ''}`);

  const shutdown = (signal) => {
    if (shuttingDown) return;
    shuttingDown = true;
    log(`${signal}: stopping ${Object.keys(cluster.workers ?? {}).length} worker(s)`);
    for (const slot of [front, ...slots.values()]) if (slot.timer) clearTimeout(slot.timer);
    // Both at once: the Rust server stops taking connections and waits for the answers the workers are finishing.
    front.process?.kill(signal);
    for (const worker of Object.values(cluster.workers ?? {})) worker?.process.kill(signal);
    const force = setTimeout(() => {
      log(`workers still running after ${SHUTDOWN_GRACE_MS}ms — exiting anyway`);
      // Outside a container nothing else ends them, and they would keep their port.
      for (const child of [front.process, ...Object.values(cluster.workers ?? {}).map((w) => w?.process)]) child?.kill('SIGKILL');
      process.exit(0);
    }, SHUTDOWN_GRACE_MS);
    force.unref();
    cluster.on('exit', exitWhenStopped);
    exitWhenStopped();
  };
  const exitWhenStopped = () => {
    if (Object.keys(cluster.workers ?? {}).length === 0 && !front.process) process.exit(0);
  };
  process.on('SIGTERM', () => shutdown('SIGTERM'));
  process.on('SIGINT', () => shutdown('SIGINT'));
}
