import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { spawn, spawnSync, type ChildProcessWithoutNullStreams } from 'node:child_process';
import { createHmac } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, dirname, join, resolve } from 'node:path';
import { once } from 'node:events';
import { createServer, type IncomingMessage, type ServerResponse } from 'node:http';
import YAML from 'yaml';
import { recordRelease } from '../../deploy/release-state.mjs';
import { requestPrefetch, requestPrefetchDrop, triggerDelivery } from '../../.github/scripts/release-webhook.mjs';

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
  // The prefetch script, as the listener finds it in the checkout: records the references and run id it was given,
  // and the pull request a pre-merge prefetch names.
  mkdirSync(join(directory, 'deploy'));
  writeFileSync(
    join(directory, 'deploy/prefetch-images.sh'),
    '#!/bin/bash\nprintf "%s|%s%s\\n" "$PREFETCH_RUN_ID" "$*" "${PREFETCH_PR:+|pr=$PREFETCH_PR}" >> "$(dirname "$0")/../prefetches"\n',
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
  /**
   * What the deployment wrote, once there is something: the shell empties the file before it writes. Read only once,
   * since the next release empties it again.
   */
  async function written(name: string): Promise<string> {
    const file = join(directory, name);
    const read = () => (existsSync(file) ? readFileSync(file, 'utf8') : '');
    let text = read();
    for (let i = 0; i < 250 && !text; i++) {
      await new Promise((done) => setTimeout(done, 20));
      text = read();
    }
    return text;
  }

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
    const text = await written('requests');
    expect(text.trim().split('\n')).toEqual([`release-once|${sha}|${web}`]);
  });
  // deploy.sh shells out to `node` for the release journal. The listener used to
  // hand it a fixed PATH without node, so on a host with node outside /usr/bin
  // every release died at its first journal write ("node: command not found").
  it("runs the deployment with the listener's own node on PATH", async () => {
    expect((await post(release('release-path'))).status).toBe(202);
    const text = await written('path');
    expect(text.split(delimiter)[0]).toBe(dirname(process.execPath));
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

  it('tags a pull request’s prefetch in its own namespace, by the pull request the release id names', async () => {
    // A pull request's prefetch is its own action, so a listener from before it ignores it; the two never mix.
    expect((await post(body('release-prefetch-pr12-554-1', { exchange_digest: exchange }))).status).toBe(400);
    expect((await post(body('release-prefetch-556-1', { action: 'prefetch-pr' }))).status).toBe(400);
    expect(
      (await post(body('release-prefetch-pr12-555-1', { action: 'prefetch-pr', exchange_digest: exchange }))).status,
    ).toBe(202);
    const lines = await prefetches('555|');
    expect(lines.filter((line) => line.startsWith('555|'))).toEqual([
      `555|registry.test/own/web@${web} registry.test/own/full@${full} registry.test/own/exchange@${exchange}|pr=12`,
    ]);
    // A merge's prefetch names no pull request.
    expect(
      lines
        .filter((line) => line.startsWith('77|') || line.startsWith('4242|'))
        .every((line) => !line.includes('|pr=')),
    ).toBe(true);
  });

  it('drops a pull request’s prefetch only on a drop request, which pulls nothing', async () => {
    const drop = (id: string, extra: Record<string, unknown> = {}) => ({
      action: 'prefetch-pr',
      drop: true,
      release_id: id,
      ...extra,
    });
    // A drop must name a pull request in the drop form, and only a drop may use that form.
    expect((await post(drop('release-prefetch-600-1'))).status).toBe(400);
    expect((await post(drop('release-prefetch-pr13-601-1'))).status).toBe(400);
    expect((await post(body('release-prefetch-pr13-drop-602-1', { action: 'prefetch-pr' }))).status).toBe(400);
    expect((await post(drop('release-prefetch-pr13-drop-606-1', { action: 'prefetch' }))).status).toBe(400);
    expect((await post(drop('release-prefetch-pr13-drop-603-1', { drop: 'yes' }))).status).toBe(400);
    expect((await post(drop('release-prefetch-pr13-drop-604-1'), false)).status).toBe(401);
    // Digests in a drop are ignored: it never pulls.
    const request = drop('release-prefetch-pr13-drop-605-1', { web_digest: web, full_digest: full });
    expect((await post(request)).status).toBe(202);
    expect((await post(request)).status).toBe(202);
    const lines = await prefetches('--drop-pr 13');
    expect(lines.filter((line) => line.includes('13'))).toEqual(['|--drop-pr 13']);
  });

  /**
   * The pre-merge prefetch (candidate-image.yml's final job) and the drop on close (candidate-prefetch-drop.yml) are
   * inline scripts with node builtins only. They run here as the workflows run them, against this listener and a fake
   * GitHub API for the pull request's state.
   */
  describe('from the pull request’s workflows', () => {
    type WorkflowStep = {
      name?: string;
      run?: string;
      if?: string;
      env?: Record<string, string>;
      uses?: string;
      'continue-on-error'?: boolean;
    };
    type WorkflowFile = {
      on: unknown;
      permissions?: unknown;
      jobs: Record<string, { if?: string; permissions?: unknown; steps?: WorkflowStep[] }>;
    };
    const workflowFile = (file: string) => YAML.parse(readFileSync(resolve(file), 'utf8')) as WorkflowFile;
    const readStep = (file: string, job: string, name: string) =>
      workflowFile(file).jobs[job]!.steps!.find((s) => s.name === name)!;
    const prefetchStep = readStep(
      '.github/workflows/candidate-image.yml',
      'candidate-image',
      'Ask the VPS to prefetch the tested images',
    );
    const dropStep = readStep(
      '.github/workflows/candidate-prefetch-drop.yml',
      'drop',
      "Ask the VPS to drop this pull request's prefetched images",
    );
    const headSha = 'c'.repeat(40);

    /** A GitHub API that answers for pull request 21 and records every request. */
    async function github(pull: Record<string, unknown>, reviews: unknown[] = [], status = 200) {
      const requests: string[] = [];
      const server = createServer((req: IncomingMessage, res: ServerResponse) => {
        requests.push(`${req.method} ${req.url} ${req.headers.authorization ?? ''}`);
        const answer =
          req.url === '/repos/own/repo/pulls/21'
            ? pull
            : req.url === '/repos/own/repo/pulls/21/reviews?per_page=100'
              ? reviews
              : null;
        res.writeHead(answer === null ? 404 : status, { 'Content-Type': 'application/json' });
        res.end(JSON.stringify(answer ?? {}));
      });
      server.listen(0, '127.0.0.1');
      await once(server, 'listening');
      const { port } = server.address() as { port: number };
      return { api: `http://127.0.0.1:${port}`, requests, close: () => new Promise((done) => server.close(done)) };
    }
    /** Runs a step's script as the runner would, with the step's environment filled in. */
    function runStep(step: WorkflowStep, env: Record<string, string>) {
      return new Promise<{ status: number | null; stdout: string }>((done) => {
        const proc = spawn('/bin/bash', ['-c', step.run!], {
          env: { PATH: process.env.PATH ?? '', GITHUB_REPOSITORY: 'own/repo', GITHUB_RUN_ATTEMPT: '1', ...env },
        });
        let stdout = '';
        proc.stdout.on('data', (data) => (stdout += String(data)));
        proc.on('close', (status) => done({ status, stdout }));
      });
    }
    const open = (extra: Record<string, unknown> = {}) => ({
      state: 'open',
      head: { sha: headSha },
      auto_merge: null,
      ...extra,
    });
    const candidateEnv = (api: string, run: string, extra: Record<string, string> = {}) => ({
      DEPLOY_WEBHOOK_URL: url,
      WEBHOOK_SECRET: secret,
      GH_TOKEN: 'read-token',
      GITHUB_API_URL: api,
      GITHUB_RUN_ID: run,
      PR_NUMBER: '21',
      HEAD_SHA: headSha,
      WEB: web,
      FULL: full,
      EXCHANGE: exchange,
      ...extra,
    });

    it('is the only step there that holds the webhook secrets, after the statuses, and never fails the check', () => {
      const wf = workflowFile('.github/workflows/candidate-image.yml');
      const holders = Object.entries(wf.jobs).flatMap(([id, job]) =>
        (job.steps ?? [])
          .filter((s) => /secrets\.(WEBHOOK_SECRET|DEPLOY_WEBHOOK_URL)/.test(JSON.stringify(s)))
          .map((s) => `${id}: ${s.name}`),
      );
      expect(holders).toEqual(['candidate-image: Ask the VPS to prefetch the tested images']);
      const steps = wf.jobs['candidate-image']!.steps!;
      const index = steps.findIndex((s) => s.name === 'Ask the VPS to prefetch the tested images');
      expect(index).toBe(steps.length - 1);
      expect(steps[index - 1]!.name).toBe('Post the tested digests on the head commit');
      expect(steps[index]!['continue-on-error']).toBe(true);
      expect(prefetchStep.if).toBe("needs.build.outputs.candidate == 'true' && needs.build.outputs.push == 'true'");
      for (const script of [prefetchStep.run!, dropStep.run!]) {
        expect(script).not.toContain('${{');
        expect(script).not.toMatch(/require\('(?!node:)/);
        expect(script.match(/action: '[a-z-]+'/g)).toEqual(["action: 'prefetch-pr'"]);
      }
    });

    it('prefetches an approved pull request’s tested digests in its own namespace', async () => {
      const gh = await github(open(), [
        { user: { login: 'a' }, state: 'CHANGES_REQUESTED' },
        { user: { login: 'b' }, state: 'APPROVED' },
        { user: { login: 'b' }, state: 'COMMENTED' },
      ]);
      const result = await runStep(prefetchStep, candidateEnv(gh.api, '7001'));
      await gh.close();
      expect(result.status).toBe(0);
      expect(result.stdout).toContain('Pre-merge prefetch: HTTP 202');
      expect(gh.requests.length).toBeGreaterThan(0);
      expect(gh.requests.every((r) => r.endsWith('Bearer read-token'))).toBe(true);
      const lines = await prefetches('7001|');
      expect(lines.filter((line) => line.startsWith('7001|'))).toEqual([
        `7001|registry.test/own/web@${web} registry.test/own/full@${full} registry.test/own/exchange@${exchange}|pr=21`,
      ]);
    });

    it('prefetches a pull request set to merge without reading its reviews', async () => {
      const gh = await github(open({ auto_merge: { merge_method: 'squash' } }));
      const result = await runStep(prefetchStep, candidateEnv(gh.api, '7002'));
      await gh.close();
      expect(result.status).toBe(0);
      expect(gh.requests.map((r) => r.split(' ')[1])).toEqual(['/repos/own/repo/pulls/21']);
      expect((await prefetches('7002|')).some((line) => line.startsWith('7002|') && line.endsWith('|pr=21'))).toBe(
        true,
      );
    });

    it.each([
      ['no approval and no auto-merge', '7101', open(), [{ user: { login: 'b' }, state: 'COMMENTED' }], 200],
      [
        'an approval its author later withdrew',
        '7102',
        open(),
        [
          { user: { login: 'b' }, state: 'APPROVED' },
          { user: { login: 'b' }, state: 'CHANGES_REQUESTED' },
        ],
        200,
      ],
      ['a newer head', '7103', open({ head: { sha: 'd'.repeat(40) }, auto_merge: {} }), [], 200],
      ['a closed pull request', '7104', open({ state: 'closed', auto_merge: {} }), [], 200],
      ['a GitHub API that fails', '7105', open({ auto_merge: {} }), [], 500],
    ])('sends nothing for %s, and exits 0', async (_label, run, pull, reviews, status) => {
      const gh = await github(pull, reviews, status);
      const result = await runStep(prefetchStep, candidateEnv(gh.api, run));
      await gh.close();
      expect(result.status).toBe(0);
      expect(result.stdout).toMatch(/Pre-merge prefetch: .*skipped/);
      expect((await prefetches(`never-${run}`)).filter((line) => line.startsWith(`${run}|`))).toEqual([]);
    });

    it('is a silent no-op without the secrets or with unexpected inputs, before any request', async () => {
      const gh = await github(open({ auto_merge: {} }));
      const unusable: Record<string, string>[] = [
        { WEBHOOK_SECRET: '' },
        { DEPLOY_WEBHOOK_URL: '' },
        { WEB: 'latest' },
        { PR_NUMBER: '21; rm -rf /' },
        { HEAD_SHA: 'main' },
      ];
      for (const extra of unusable) {
        const result = await runStep(prefetchStep, candidateEnv(gh.api, '7199', extra));
        expect(result.status).toBe(0);
        expect(result.stdout).toContain('skipped');
      }
      await gh.close();
      expect(gh.requests).toEqual([]);
    });

    it('signs exactly the prefetch fields and nothing else', async () => {
      const bodies: { body: string; signature: string }[] = [];
      const capture = createServer((req, res) => {
        let text = '';
        req.on('data', (chunk) => (text += String(chunk)));
        req.on('end', () => {
          bodies.push({ body: text, signature: String(req.headers['x-hub-signature-256']) });
          res.writeHead(202);
          res.end('Prefetching');
        });
      });
      capture.listen(0, '127.0.0.1');
      await once(capture, 'listening');
      const target = `http://127.0.0.1:${(capture.address() as { port: number }).port}/webhook`;
      const gh = await github(open({ auto_merge: {} }));
      await runStep(
        prefetchStep,
        candidateEnv(gh.api, '7300', { DEPLOY_WEBHOOK_URL: target, GITHUB_RUN_ATTEMPT: '2' }),
      );
      await runStep(dropStep, {
        DEPLOY_WEBHOOK_URL: target,
        WEBHOOK_SECRET: secret,
        PR_NUMBER: '21',
        GITHUB_RUN_ID: '7301',
      });
      await gh.close();
      await new Promise((done) => capture.close(done));
      expect(bodies.map(({ body: text }) => JSON.parse(text))).toEqual([
        {
          action: 'prefetch-pr',
          release_id: 'release-prefetch-pr21-7300-2',
          web_digest: web,
          full_digest: full,
          exchange_digest: exchange,
        },
        { action: 'prefetch-pr', drop: true, release_id: 'release-prefetch-pr21-drop-7301-1' },
      ]);
      for (const { body: text, signature } of bodies)
        expect(signature).toBe(`sha256=${createHmac('sha256', secret).update(text).digest('hex')}`);
    });

    it('drops a pull request closed unmerged, and is a silent no-op without the secrets', async () => {
      const result = await runStep(dropStep, {
        DEPLOY_WEBHOOK_URL: url,
        WEBHOOK_SECRET: secret,
        PR_NUMBER: '22',
        GITHUB_RUN_ID: '7400',
      });
      expect(result.status).toBe(0);
      expect(result.stdout).toContain('Prefetch drop: HTTP 202');
      expect((await prefetches('--drop-pr 22')).filter((line) => line.includes('--drop-pr 22'))).toEqual([
        '|--drop-pr 22',
      ]);
      const skipped = await runStep(dropStep, {
        DEPLOY_WEBHOOK_URL: '',
        WEBHOOK_SECRET: '',
        PR_NUMBER: '23',
        GITHUB_RUN_ID: '7401',
      });
      expect(skipped.status).toBe(0);
      expect(skipped.stdout).toContain('skipped');
      const unreachable = await runStep(dropStep, {
        DEPLOY_WEBHOOK_URL: 'http://127.0.0.1:9/webhook',
        WEBHOOK_SECRET: secret,
        PR_NUMBER: '24',
        GITHUB_RUN_ID: '7402',
      });
      expect(unreachable.status).toBe(0);
    });

    it('runs the drop only for a same-repository pull request closed unmerged, with no permissions', () => {
      const wf = workflowFile('.github/workflows/candidate-prefetch-drop.yml');
      expect(wf.on).toEqual({ pull_request: { types: ['closed'] } });
      expect(wf.permissions).toEqual({});
      expect(Object.keys(wf.jobs)).toEqual(['drop']);
      expect(wf.jobs.drop!.permissions).toEqual({});
      expect(wf.jobs.drop!.if).toBe(
        'github.event.pull_request.merged == false && github.event.pull_request.head.repo.full_name == github.repository',
      );
      expect(wf.jobs.drop!.steps!.filter((s) => s.uses)).toEqual([]);
    });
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

  // After the release ran (deploy.yml release-completion): the merged pull request's set goes, even when main rebuilt.
  describe('dropping the merged pull request’s prefetch (release-webhook.mjs drop-prefetch)', () => {
    const env = (extra: Record<string, string> = {}) => ({
      DEPLOY_WEBHOOK_URL: url,
      WEBHOOK_SECRET: secret,
      PR_NUMBER: '88',
      GITHUB_RUN_ID: '9100',
      GITHUB_RUN_ATTEMPT: '2',
      ...extra,
    });

    it('asks this listener to drop that pull request’s tags, and only that', async () => {
      expect(await requestPrefetchDrop(env(), undefined, () => {})).toBe('accepted');
      expect((await prefetches('--drop-pr 88')).filter((line) => line.includes('--drop-pr 88'))).toHaveLength(1);
      const sent: unknown[] = [];
      await requestPrefetchDrop(
        env(),
        async (payload: unknown) => (sent.push(payload), { status: 202, text: 'Dropping' }),
        () => {},
      );
      expect(sent).toEqual([{ action: 'prefetch-pr', drop: true, release_id: 'release-prefetch-pr88-drop-9100-2' }]);
    });

    it('is a quiet no-op without a pull request or the secrets, and never throws', async () => {
      const never = async () => {
        throw new Error('must not be called');
      };
      const logs: string[] = [];
      expect(await requestPrefetchDrop(env({ PR_NUMBER: '' }), never, (l: string) => logs.push(l))).toBe('skipped');
      expect(await requestPrefetchDrop(env({ PR_NUMBER: '8; rm' }), never, (l: string) => logs.push(l))).toBe(
        'skipped',
      );
      expect(await requestPrefetchDrop(env({ WEBHOOK_SECRET: '' }), never, (l: string) => logs.push(l))).toBe(
        'skipped',
      );
      const unreachable = async () => {
        throw new Error('connect ECONNREFUSED');
      };
      expect(await requestPrefetchDrop(env(), unreachable, (l: string) => logs.push(l))).toBe('error');
      expect(
        await requestPrefetchDrop(
          env(),
          async () => ({ status: 503, text: 'no' }),
          (l: string) => logs.push(l),
        ),
      ).toBe('refused');
      expect(logs.every((line) => line.startsWith('Prefetch drop:'))).toBe(true);
    });
  });

  // deploy.yml counts `unknown` as shipped (release-completion reads the journal) and `refused` as not.
  describe('what a failed trigger means (triggerDelivery)', () => {
    it.each([
      [{ status: 202, text: 'Release accepted' }, 'accepted'],
      [{ status: 400, text: 'An exact commit SHA is required' }, 'refused'],
      [{ status: 401, text: 'Unauthorized' }, 'refused'],
      [{ status: 403, text: 'Cloudflare: blocked' }, 'refused'],
      [{ status: 404, text: '' }, 'refused'],
      [{ status: 409, text: 'Release already accepted' }, 'refused'],
      [{ status: 503, text: 'Release process failed to start' }, 'refused'],
      [{ status: 503, text: 'Release journal unavailable' }, 'refused'],
      [{ status: 502, text: 'Bad gateway' }, 'unknown'],
      [{ status: 503, text: '<html>Service Unavailable</html>' }, 'unknown'],
      [{ status: 524, text: 'A timeout occurred' }, 'unknown'],
    ])('%o -> %s', (result, delivery) => {
      expect(triggerDelivery(result)).toBe(delivery);
    });

    it('calls a timeout unknown and a connection never made refused', () => {
      expect(triggerDelivery(null, Object.assign(new Error('timeout'), { name: 'TimeoutError' }))).toBe('unknown');
      expect(triggerDelivery(null, new TypeError('fetch failed', { cause: { code: 'UND_ERR_SOCKET' } }))).toBe(
        'unknown',
      );
      expect(triggerDelivery(null, new TypeError('fetch failed', { cause: { code: 'ECONNREFUSED' } }))).toBe('refused');
      expect(triggerDelivery(null, new TypeError('fetch failed', { cause: { code: 'ENOTFOUND' } }))).toBe('refused');
    });

    /** The trigger from the command line against a server that answers `status` and `text`. */
    async function trigger(answer: { status: number; text: string }) {
      const server = createServer((_req: IncomingMessage, res: ServerResponse) => {
        res.writeHead(answer.status);
        res.end(answer.text);
      });
      server.listen(0, '127.0.0.1');
      await once(server, 'listening');
      const port = (server.address() as { port: number }).port;
      const output = join(directory, `trigger-out-${Math.random()}`);
      writeFileSync(output, '');
      const child = spawn(process.execPath, [resolve('.github/scripts/release-webhook.mjs'), 'trigger'], {
        env: {
          PATH: process.env.PATH,
          DEPLOY_WEBHOOK_URL: `http://127.0.0.1:${port}/webhook`,
          WEBHOOK_SECRET: secret,
          GITHUB_RUN_ID: '1',
          GITHUB_RUN_ATTEMPT: '1',
          GITHUB_OUTPUT: output,
          COMMIT_REF: 'refs/heads/main',
          COMMIT_SHA: sha,
          WEB_DIGEST: web,
          FULL_DIGEST: web,
        },
      });
      const [code] = (await once(child, 'exit')) as [number];
      server.closeAllConnections();
      server.close();
      return { code, output: readFileSync(output, 'utf8') };
    }

    it('writes the delivery as a step output, and fails on anything but an accepted release', async () => {
      expect(await trigger({ status: 202, text: 'ok' })).toEqual({ code: 0, output: 'delivery=accepted\n' });
      expect(await trigger({ status: 409, text: 'Release already accepted' })).toEqual({
        code: 1,
        output: 'delivery=refused\n',
      });
      expect(await trigger({ status: 404, text: '' })).toEqual({ code: 1, output: 'delivery=refused\n' });
      expect(await trigger({ status: 502, text: 'Bad gateway' })).toEqual({ code: 1, output: 'delivery=unknown\n' });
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
