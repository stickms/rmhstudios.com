// @vitest-environment node
import { spawn, type ChildProcess } from 'node:child_process';
import { chmodSync, mkdtempSync, writeFileSync, existsSync, readdirSync, rmSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';

/**
 * `server/web-cluster.mjs` is the web container's PID 1. Nitro's own node-cluster primary forked its workers once and
 * never replaced one, so on 2026-10-21 two worker deaths in a row left nothing listening, the primary exited, and the
 * site served Apache's 503 until the container restarted. These run the real primary against fixture workers and pin
 * the two things that took it down: a killed worker is replaced (and the death is logged with its signal), and a
 * SIGTERM reaches the workers and waits for them, so `docker stop` drains instead of cutting them off.
 */

const PRIMARY = resolve(__dirname, '../web-cluster.mjs');

const WORKER = `
import http from 'node:http';
import { writeFileSync } from 'node:fs';
const dir = process.env.FIXTURE_DIR;
const server = http.createServer((req, res) => {
  // \`/die?1,2\`: only one of these, so a request that reaches the replacement of the last one leaves it be.
  const doomed = req.url.startsWith('/die?') && req.url.slice(5).split(',').includes(String(process.pid));
  if (doomed) {
    res.setHeader('connection', 'close');
    res.end('bye');
    // What the kernel's OOM killer does: no exit code, no chance to clean up.
    setTimeout(() => process.kill(process.pid, 'SIGKILL'), 10);
    return;
  }
  res.end(String(process.pid));
});
process.on('SIGTERM', () => {
  writeFileSync(dir + '/drained-' + process.pid, process.env.WORKER_ID);
  server.close(() => process.exit(0));
});
// Ready = listening with its SIGTERM handler installed (the tests wait for every worker, not just the first).
server.listen(Number(process.env.PORT), () => writeFileSync(dir + '/ready-' + process.pid, ''));
`;

async function freePort(): Promise<number> {
  return new Promise((ok) => {
    const s = createServer().listen(0, () => {
      const port = (
        s.address() as {
          port: number;
        }
      ).port;
      s.close(() => ok(port));
    });
  });
}

async function get(port: number, path = '/'): Promise<string | null> {
  try {
    const res = await fetch(`http://127.0.0.1:${port}${path}`, {
      signal: AbortSignal.timeout(1000),
      headers: { connection: 'close' },
    });
    return await res.text();
  } catch {
    return null;
  }
}

/** The fixture workers that are up: listening, SIGTERM handler installed. */
const readyPids = () =>
  readdirSync(dir)
    .filter((f) => f.startsWith('ready-'))
    .map((f) => f.slice(6));

async function until<T>(fn: () => Promise<T | null | false>, ms = 15_000): Promise<T> {
  const end = Date.now() + ms;
  for (;;) {
    const v = await fn();
    if (v) return v as T;
    if (Date.now() > end) throw new Error('timed out');
    await new Promise((r) => setTimeout(r, 50));
  }
}

function gone(pid: string): boolean {
  try {
    process.kill(Number(pid), 0);
    return false;
  } catch {
    return true;
  }
}

let child: ChildProcess | null = null;
let dir = '';
afterEach(() => {
  child?.kill('SIGKILL');
  child = null;
  // The killed primary's workers can still be writing into `dir` for a moment (ENOTEMPTY on CI, 2026-11-03): retry.
  if (dir)
    rmSync(dir, {
      recursive: true,
      force: true,
      maxRetries: 10,
      retryDelay: 100,
    });
});

function start(
  files: Record<string, string>,
  port: number,
  { workers = 2, env = {} }: { workers?: number; env?: Record<string, string> } = {},
) {
  dir = mkdtempSync(join(tmpdir(), 'web-cluster-'));
  for (const [name, body] of Object.entries(files)) {
    writeFileSync(join(dir, name), body);
    if (body.startsWith('#!')) chmodSync(join(dir, name), 0o755);
  }
  let out = '';
  child = spawn(process.execPath, [PRIMARY], {
    env: {
      ...process.env,
      WEB_SERVER_DIR: dir,
      WEB_WORKER_STATE_FILE: join(dir, 'worker-state.json'),
      FIXTURE_DIR: dir,
      PORT: String(port),
      NITRO_CLUSTER_WORKERS: String(workers),
      WEB_RS_BIN: join(dir, 'rmh-web'),
      ...env,
    },
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  child.stdout!.on('data', (d) => (out += d));
  child.stderr!.on('data', (d) => (out += d));
  return {
    log: () => out,
  };
}

describe('the web cluster primary', () => {
  it('replaces workers the OOM killer takes, even all of them, and keeps serving', async () => {
    const port = await freePort();
    const { log } = start(
      {
        'worker.mjs': WORKER,
      },
      port,
    );
    const before = new Set(await until(async () => (readyPids().length === 2 ? readyPids() : null)));
    await until(() => get(port));

    // Kill every worker, one after the other: under Nitro's primary this is the outage. Which worker answers is the
    // runtime's business (Node takes turns, Bun leaves it to the kernel), so ask until both are gone.
    await until(async () => {
      await get(port, `/die?${[...before].join()}`);
      return [...before].every(gone);
    });

    const after = await until(async () => {
      const pid = await get(port);
      return pid && !before.has(pid) ? pid : null;
    });
    expect(before.has(after)).toBe(false);
    expect(child!.exitCode).toBeNull();
    expect(log()).toMatch(/exited with signal SIGKILL \(likely the OOM killer\)/);
  }, 40_000);

  it('forwards SIGTERM to every worker and exits once they have drained', async () => {
    const port = await freePort();
    start(
      {
        'worker.mjs': WORKER,
      },
      port,
    );
    await until(async () => readyPids().length === 2);
    const exited = new Promise<number | null>((ok) => child!.on('exit', (code) => ok(code)));
    child!.kill('SIGTERM');
    expect(await exited).toBe(0);
    const drained = readdirSync(dir).filter((f) => f.startsWith('drained-'));
    expect(drained).toHaveLength(2);
  }, 40_000);

  it('runs a single-process build (no worker.mjs) in place', async () => {
    const port = await freePort();
    start(
      {
        'index.mjs': `import http from 'node:http'; http.createServer((q, s) => s.end('single')).listen(${port});`,
      },
      port,
    );
    expect(await until(() => get(port))).toBe('single');
    expect(existsSync(join(dir, 'worker.mjs'))).toBe(false);
  }, 40_000);

  /** Stands in for the Rust server: `/app` is the workers' answer, anything else its own pid. */
  const FRONT = `#!${process.execPath}
const http = require('node:http');
const server = http.createServer(async (req, res) => {
  if (req.url === '/die') return process.kill(process.pid, 'SIGKILL');
  if (req.url !== '/app') return res.end('front ' + process.pid);
  const answer = await fetch('http://127.0.0.1:' + process.env.APP_PORT + '/').then((r) => r.text(), () => '');
  res.end('app ' + answer);
});
process.on('SIGTERM', () => {
  require('node:fs').writeFileSync(process.env.FIXTURE_DIR + '/drained-front', '');
  server.close(() => process.exit(0));
});
server.listen(Number(process.env.PORT));
`;
  const withFront = { 'worker.mjs': WORKER, 'rmh-web': FRONT, 'web-rs.json': '{}' };

  it('puts the Rust server in front of the workers, replaces it when it dies, and stops it with them', async () => {
    const port = await freePort();
    const { log } = start(withFront, port, { env: { WEB_APP_PORT: String(await freePort()) } });
    const first = await until(() => get(port));
    expect(first).toMatch(/^front \d+$/);
    await until(async () => readyPids().length === 2);
    expect(readyPids()).toContain((await until(() => get(port, '/app'))).slice(4));

    await get(port, '/die');
    const second = await until(() => get(port));
    expect(second).toMatch(/^front \d+$/);
    expect(second).not.toBe(first);
    expect(log()).toMatch(/the Rust server \(pid \d+\) exited with signal SIGKILL/);

    const exited = new Promise<number | null>((ok) => child!.on('exit', (code) => ok(code)));
    child!.kill('SIGTERM');
    expect(await exited).toBe(0);
    expect(readdirSync(dir).filter((f) => f.startsWith('drained-'))).toHaveLength(3);
  }, 40_000);

  it('leaves it out with WEB_RS=0', async () => {
    const port = await freePort();
    start(withFront, port, { env: { WEB_RS: '0' } });
    await until(async () => readyPids().length === 2);
    expect(readyPids()).toContain(await until(() => get(port)));
  }, 40_000);
});
