import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { spawn, spawnSync, type ChildProcessWithoutNullStreams } from 'node:child_process';
import { createHmac } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, dirname, join, resolve } from 'node:path';
import { once } from 'node:events';
import { recordRelease } from '../../deploy/release-state.mjs';
import { requestPrefetch } from '../../.github/scripts/release-webhook.mjs';

const secret = 'release-webhook-test-secret';
const sha = 'b'.repeat(40);
const web = `sha256:${'a'.repeat(64)}`;
let child: ChildProcessWithoutNullStreams;
let directory: string;
let url: string;
beforeAll(async () => {
  directory = mkdtempSync(join(tmpdir(), 'rmh-webhook-'));
  const script = join(directory, 'deploy.sh');
  writeFileSync(
    script,
    '#!/bin/bash\nprintf "%s|%s|%s\\n" "$DEPLOY_RELEASE_ID" "$2" "$RELEASE_EXPECT_WEB_DIGEST" >> "$(dirname "$0")/requests"\nprintf "%s" "$PATH" > "$(dirname "$0")/path"\n',
  );
  mkdirSync(join(directory, 'releases'));
  // The prefetch script, as the listener finds it in the checkout: records the references and run id it was given.
  mkdirSync(join(directory, 'deploy'));
  writeFileSync(
    join(directory, 'deploy/prefetch-images.sh'),
    '#!/bin/bash\nprintf "%s|%s\\n" "$PREFETCH_RUN_ID" "$*" >> "$(dirname "$0")/../prefetches"\n',
  );
  child = spawn(process.execPath, [resolve('webhook-server.cjs')], {
    env: {
      ...process.env,
      // The repositories a prefetch pulls come from here, never from the request.
      GHCR_IMAGE: 'registry.test/own/web',
      GHCR_IMAGE_FULL: 'registry.test/own/full',
      GHCR_IMAGE_EXCHANGE: 'registry.test/own/exchange',
      WEBHOOK_SECRET: secret,
      WEBHOOK_PORT: '0',
      DEPLOY_SCRIPT: script,
      DEPLOY_PROJECT_DIR: directory,
      WEBHOOK_LOG_FILE: join(directory, 'listener.log'),
      DEPLOY_STATE_DIR: join(directory, 'releases'),
      DEPLOY_SHELL: process.platform === 'win32' ? 'C:/Program Files/Git/bin/bash.exe' : 'bash',
    },
    stdio: 'pipe',
  });
  url = await new Promise<string>((done, reject) => {
    const timeout = setTimeout(() => reject(new Error('Listener did not start')), 5000);
    child.once('exit', (code) => {
      clearTimeout(timeout);
      reject(new Error(`Listener exited ${code}`));
    });
    child.stdout.on('data', (data) => {
      const match = String(data).match(/listening on 127\.0\.0\.1:(\d+)/);
      if (match) {
        clearTimeout(timeout);
        done(`http://127.0.0.1:${match[1]}/webhook`);
      }
    });
  });
});
afterAll(async () => {
  if (child && child.exitCode === null) {
    const exited = once(child, 'exit');
    child.kill();
    await exited;
  }
  if (directory)
    rmSync(directory, {
      recursive: true,
      force: true,
    });
});
async function post(payload: unknown, validSignature = true) {
  const body = JSON.stringify(payload);
  const signature = createHmac('sha256', validSignature ? secret : 'wrong')
    .update(body)
    .digest('hex');
  return fetch(url, {
    method: 'POST',
    body,
    headers: {
      'Content-Type': 'application/json',
      'X-Hub-Signature-256': `sha256=${signature}`,
    },
  });
}
function release(id: string) {
  return {
    release_id: id,
    ref: 'refs/heads/main',
    after: sha,
    images: {
      web,
      full: web,
    },
  };
}

describe('signed release handoff', () => {
  it('rejects bad signatures, invalid object shapes and missing approved identities', async () => {
    expect((await post(release('release-unsigned'), false)).status).toBe(401);
    expect((await post(null)).status).toBe(400);
    expect(
      (
        await post({
          ...release('release-short'),
          after: sha.slice(0, 7),
        })
      ).status,
    ).toBe(400);
    expect(
      (
        await post({
          ...release('release-no-images'),
          images: {},
        })
      ).status,
    ).toBe(400);
  });
  it('launches the approved SHA and digests once for duplicate webhook requests', async () => {
    const body = release('release-once');
    expect((await post(body)).status).toBe(202);
    expect((await post(body)).status).toBe(202);
    expect(
      (
        await post({
          ...body,
          after: 'c'.repeat(40),
        })
      ).status,
    ).toBe(409);
    const file = join(directory, 'requests');
    for (let i = 0; i < 50 && !existsSync(file); i++) await new Promise((done) => setTimeout(done, 20));
    expect(readFileSync(file, 'utf8').trim().split('\n')).toEqual([`release-once|${sha}|${web}`]);
  });
  // deploy.sh shells out to `node` for the release journal. The listener used to
  // hand it a fixed PATH without node, so on a host with node outside /usr/bin
  // every release died at its first journal write ("node: command not found").
  it("runs the deployment with the listener's own node on PATH", async () => {
    expect((await post(release('release-path'))).status).toBe(202);
    const file = join(directory, 'path');
    for (let i = 0; i < 50 && !existsSync(file); i++) await new Promise((done) => setTimeout(done, 20));
    expect(readFileSync(file, 'utf8').split(delimiter)[0]).toBe(dirname(process.execPath));
  });
  it('reports durable host completion and does not replay a release after listener state was lost', async () => {
    recordRelease(join(directory, 'releases'), 'release-durable', sha, 'success');
    const response = await post({
      action: 'status',
      release_id: 'release-durable',
    });
    expect(response.status).toBe(200);
    expect((await response.json()).phase).toBe('success');
    expect((await post(release('release-durable'))).status).toBe(202);
    expect(
      (
        await post({
          ...release('release-durable'),
          after: 'c'.repeat(40),
        })
      ).status,
    ).toBe(409);
    expect(
      (
        await post({
          action: 'status',
          release_id: 'release-missing',
        })
      ).status,
    ).toBe(404);
  });

  describe('rollback after a failed post-deploy verification', () => {
    const prevSha = 'd'.repeat(40);
    const prevWeb = `sha256:${'1'.repeat(64)}`;
    const prevFull = `sha256:${'2'.repeat(64)}`;
    function journal(id: string, previous: unknown) {
      const dir = join(directory, 'releases');
      recordRelease(dir, id, sha, 'success');
      if (previous) {
        const file = join(dir, `${id}.json`);
        const state = JSON.parse(readFileSync(file, 'utf8'));
        writeFileSync(
          file,
          JSON.stringify({
            ...state,
            previous,
          }),
        );
      }
    }
    // The shared requests file already exists from earlier tests, so wait for
    // this test's own line rather than for the file.
    async function requests(needle: string) {
      const file = join(directory, 'requests');
      for (let i = 0; i < 100; i++) {
        const lines = existsSync(file) ? readFileSync(file, 'utf8').trim().split('\n') : [];
        if (lines.some((line) => line.includes(needle))) return lines;
        await new Promise((done) => setTimeout(done, 20));
      }
      return [];
    }
    it('rejects an unsigned or unknown rollback and one with nothing to restore', async () => {
      expect(
        (
          await post(
            {
              action: 'rollback',
              release_id: 'release-rb-x',
            },
            false,
          )
        ).status,
      ).toBe(401);
      expect(
        (
          await post({
            action: 'rollback',
            release_id: 'release-rb-unknown',
          })
        ).status,
      ).toBe(409);
      journal('release-rb-first', null);
      expect(
        (
          await post({
            action: 'rollback',
            release_id: 'release-rb-first',
          })
        ).status,
      ).toBe(409);
    });
    it('redeploys the journaled previous SHA and digests, once, fenced to the bad release', async () => {
      journal('release-rb-bad', {
        id: 'release-rb-prev',
        sha: prevSha,
        webDigest: `ghcr.io/x/app@${prevWeb}`,
        fullDigest: `ghcr.io/x/app-full@${prevFull}`,
      });
      const body = {
        action: 'rollback',
        release_id: 'release-rb-bad',
        reason: 'integration failed',
      };
      expect((await post(body)).status).toBe(202);
      expect((await post(body)).status).toBe(202);
      const lines = await requests(prevSha);
      expect(lines.filter((line) => line.includes(prevSha))).toEqual([`release-rollback-rb-bad|${prevSha}|${prevWeb}`]);
    });
  });
});

// CI asks the host to pull a release's images as soon as they are pushed (deploy/prefetch-images.sh). The request is
// signed like a release, but it may only name digests: which repositories are pulled is the listener's own config.
describe('image prefetch', () => {
  const full = `sha256:${'f'.repeat(64)}`;
  const exchange = `sha256:${'e'.repeat(64)}`;
  async function prefetches(needle: string) {
    const file = join(directory, 'prefetches');
    for (let i = 0; i < 100; i++) {
      const lines = existsSync(file) ? readFileSync(file, 'utf8').trim().split('\n') : [];
      if (lines.some((line) => line.includes(needle))) return lines;
      await new Promise((done) => setTimeout(done, 20));
    }
    return existsSync(file) ? readFileSync(file, 'utf8').trim().split('\n') : [];
  }
  const body = (id: string, extra: Record<string, unknown> = {}) => ({
    action: 'prefetch',
    release_id: id,
    web_digest: web,
    full_digest: full,
    ...extra,
  });

  it('rejects an unsigned request and any digest that is not exactly sha256:<64 hex>', async () => {
    expect((await post(body('release-prefetch-1-1'), false)).status).toBe(401);
    expect((await post(body('release-prefetch-2-1', { web_digest: 'latest' }))).status).toBe(400);
    expect((await post(body('release-prefetch-3-1', { full_digest: undefined }))).status).toBe(400);
    expect((await post(body('release-prefetch-4-1', { full_digest: `${full} ; rm -rf /` }))).status).toBe(400);
    expect((await post(body('release-prefetch-5-1', { exchange_digest: `sha256:${'E'.repeat(64)}` }))).status).toBe(
      400,
    );
    expect(await prefetches('never')).toEqual([]);
  });

  it("pulls the digests from the listener's own repositories, once per request, and journals nothing", async () => {
    const request = body('release-prefetch-4242-1', {
      exchange_digest: exchange,
      // Ignored: a request cannot choose what is pulled.
      images: { web: 'evil.example/x' },
      web_image: 'evil.example/x',
    });
    expect((await post(request)).status).toBe(202);
    expect((await post(request)).status).toBe(202);
    const lines = await prefetches('4242|');
    expect(lines.filter((line) => line.startsWith('4242|'))).toEqual([
      `4242|registry.test/own/web@${web} registry.test/own/full@${full} registry.test/own/exchange@${exchange}`,
    ]);
    expect(readdirSync(join(directory, 'releases')).filter((f) => f.includes('prefetch'))).toEqual([]);
  });

  it('works without the optional exchange digest', async () => {
    expect((await post(body('release-prefetch-77-2'))).status).toBe(202);
    const lines = await prefetches('77|');
    expect(lines.filter((line) => line.startsWith('77|'))).toEqual([
      `77|registry.test/own/web@${web} registry.test/own/full@${full}`,
    ]);
  });

  describe('the CI side (release-webhook.mjs prefetch)', () => {
    const env = (extra: Record<string, string> = {}) => ({
      DEPLOY_WEBHOOK_URL: url,
      WEBHOOK_SECRET: secret,
      WEB_DIGEST: web,
      FULL_DIGEST: full,
      GITHUB_RUN_ID: '9001',
      GITHUB_RUN_ATTEMPT: '1',
      ...extra,
    });
    const answer = (status: number, text: string) => async () => ({ status, text });

    it('is accepted by this listener', async () => {
      expect(await requestPrefetch(env(), undefined, () => {})).toBe('accepted');
      expect((await prefetches('9001|')).some((line) => line.startsWith('9001|'))).toBe(true);
    });

    it('tells the owner to restart a listener that predates the action, and never throws', async () => {
      const logs: string[] = [];
      const log = (line: string) => logs.push(line);
      // A listener from before `prefetch` treats the request as a push with no ref.
      expect(await requestPrefetch(env(), answer(200, 'Ignored'), log)).toBe('stale-listener');
      expect(await requestPrefetch(env(), answer(400, 'Bad'), log)).toBe('stale-listener');
      expect(await requestPrefetch(env(), answer(404, ''), log)).toBe('stale-listener');
      expect(await requestPrefetch(env(), answer(503, 'no'), log)).toBe('refused');
      const unreachable = async () => {
        throw new Error('connect ECONNREFUSED');
      };
      expect(await requestPrefetch(env(), unreachable, log)).toBe('error');
      expect(await requestPrefetch(env({ WEB_DIGEST: '' }), unreachable, log)).toBe('skipped');
      expect(await requestPrefetch(env({ DEPLOY_WEBHOOK_URL: '' }), unreachable, log)).toBe('skipped');
      expect(logs.filter((line) => line.includes('Restart it once'))).toHaveLength(3);
      expect(logs).toHaveLength(7);
      expect(logs.every((line) => line.startsWith('::warning::Image prefetch:'))).toBe(true);
    });

    it('exits 0 from the command line even when the host cannot be reached', () => {
      const result = spawnSync(process.execPath, [resolve('.github/scripts/release-webhook.mjs'), 'prefetch'], {
        env: { ...process.env, ...env({ DEPLOY_WEBHOOK_URL: 'http://127.0.0.1:9/webhook' }) },
        encoding: 'utf8',
        timeout: 20_000,
      });
      expect(result.status, result.stderr).toBe(0);
      expect(result.stdout).toContain('::warning::Image prefetch:');
    });
  });
});

// The host runs webhook-server.cjs from the home directory, OUTSIDE the repository checkout, so it must not import
// anything relative to itself. A relative import of deploy/release-state.mjs made every `status` and deploy request
// answer 503 there while this file's tests, which run it from the repo root, stayed green.
describe('the listener as a single file outside the checkout', () => {
  it('answers status and accepts a release with nothing beside it', async () => {
    const home = mkdtempSync(join(tmpdir(), 'rmh-webhook-solo-'));
    const lone = join(home, 'webhook-server.cjs');
    writeFileSync(lone, readFileSync(resolve('webhook-server.cjs')));
    mkdirSync(join(home, 'releases'));
    const deploy = join(home, 'deploy.sh');
    writeFileSync(deploy, '#!/bin/bash\nexit 0\n');
    const solo = spawn(process.execPath, [lone], {
      cwd: home,
      env: {
        ...process.env,
        WEBHOOK_SECRET: secret,
        WEBHOOK_PORT: '0',
        DEPLOY_SCRIPT: deploy,
        DEPLOY_PROJECT_DIR: home,
        WEBHOOK_LOG_FILE: join(home, 'listener.log'),
        DEPLOY_STATE_DIR: join(home, 'releases'),
        DEPLOY_SHELL: process.platform === 'win32' ? 'C:/Program Files/Git/bin/bash.exe' : 'bash',
      },
      stdio: 'pipe',
    });
    try {
      const soloUrl = await new Promise<string>((done, reject) => {
        const timeout = setTimeout(() => reject(new Error('Listener did not start')), 5000);
        solo.once('exit', (code) => reject(new Error(`Listener exited ${code}`)));
        solo.stdout.on('data', (data) => {
          const match = String(data).match(/listening on 127\.0\.0\.1:(\d+)/);
          if (match) {
            clearTimeout(timeout);
            done(`http://127.0.0.1:${match[1]}/webhook`);
          }
        });
      });
      const send = (payload: unknown) => {
        const body = JSON.stringify(payload);
        return fetch(soloUrl, {
          method: 'POST',
          body,
          headers: {
            'Content-Type': 'application/json',
            'X-Hub-Signature-256': `sha256=${createHmac('sha256', secret).update(body).digest('hex')}`,
          },
        });
      };
      recordRelease(join(home, 'releases'), 'release-solo', sha, 'success');
      const found = await send({ action: 'status', release_id: 'release-solo' });
      expect(found.status).toBe(200);
      expect((await found.json()).phase).toBe('success');
      expect((await send({ action: 'status', release_id: 'release-nope' })).status).toBe(404);
      expect((await send(release('release-solo-new'))).status).toBe(202);
    } finally {
      if (solo.exitCode === null) {
        const exited = once(solo, 'exit');
        solo.kill();
        await exited;
      }
      rmSync(home, { recursive: true, force: true });
    }
  });
});
