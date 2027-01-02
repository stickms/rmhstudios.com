/**
 * Promotion: a push to main ships the images its pull request built and tested (candidate-image.yml) instead of
 * building them again, only when every piece of evidence names the tree that landed (.github/scripts/promotion.mjs).
 * The decision is pure and tested here case by case; the workflow wiring around it is pinned below, because a
 * promotion that skips the checks on main is only sound while the pull-request side keeps producing the evidence
 * in that order, and only the jobs that run no dependency code can write it.
 */
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { posix, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import YAML from 'yaml';
import { JOB_TIMEOUT_GRACE_SECONDS } from '../../scripts/ci/await-run-artifact.mjs';
import {
  CANDIDATE_CONTEXTS,
  candidateDigests,
  chromiumRefresh,
  decidePromotion,
  decideSafely,
  expectedConfigHash,
  gatherAndDecide,
  layerCompression,
  outputLines,
  readImage,
  readTag,
  REPORT_PREFIX,
  reportLines,
  STATUS_CONTEXT,
  STATUS_CREATOR,
  DEFAULT_WAIT_SECONDS,
  MAX_WAIT_SECONDS,
  POLL_SECONDS,
  waitSeconds,
} from '../../.github/scripts/promotion.mjs';
import { changedPaths, goAnswer, goRelevant } from '../../.github/scripts/go-changes.mjs';

const root = resolve(import.meta.dirname, '../..');
const read = (file: string) => readFileSync(resolve(root, file), 'utf8');
type Step = {
  name?: string;
  id?: string;
  if?: string;
  run?: string;
  uses?: string;
  env?: Record<string, string>;
  with?: Record<string, unknown>;
};
type Job = {
  name?: string;
  if?: string;
  needs?: string | string[];
  permissions?: Record<string, string> | string;
  strategy?: unknown;
  steps?: Step[];
  with?: Record<string, unknown>;
  outputs?: Record<string, string>;
  uses?: string;
  'timeout-minutes'?: number;
};
type Workflow = {
  on: unknown;
  permissions?: Record<string, string> | string;
  concurrency?: { group?: string; 'cancel-in-progress'?: boolean };
  jobs: Record<string, Job>;
};
const workflow = (file: string) => YAML.parse(read(file)) as Workflow;

/**
 * A stand-in for the CI runner: a step's own script runs in a temporary directory, with `commands` (bash bodies) first
 * on PATH. Each call to one is recorded as "<name> <arguments>" before its body runs. `node` prints nothing unless
 * given a body, and `sleep` returns at once.
 */
function runner(commands: Record<string, string>) {
  const dir = mkdtempSync(resolve(tmpdir(), 'rmh-runner-'));
  mkdirSync(resolve(dir, 'bin'));
  const file = (name: string) => resolve(dir, name);
  const contents = (name: string) => (existsSync(file(name)) ? readFileSync(file(name), 'utf8') : '');
  const add = (name: string, text: string) => {
    mkdirSync(posix.dirname(file(name)), { recursive: true });
    writeFileSync(file(name), text);
  };
  for (const [name, body] of Object.entries({ node: '', sleep: '', ...commands }))
    writeFileSync(
      resolve(dir, 'bin', name),
      `#!/bin/bash\n[ ${name} = sleep ] || printf '%s\\n' "${name} $*" >> "${dir}/calls"\n${body}\n`,
      { mode: 0o755 },
    );
  const run = (script: string, env: Record<string, string> = {}) => {
    for (const name of ['calls', 'output', 'summary']) writeFileSync(file(name), '');
    const result = spawnSync('/bin/bash', ['-c', script], {
      cwd: dir,
      env: {
        PATH: `${dir}/bin:/usr/bin:/bin`,
        RUNNER_TEMP: dir,
        GITHUB_OUTPUT: file('output'),
        GITHUB_STEP_SUMMARY: file('summary'),
        IMAGE_WEB: 'ghcr.io/o/app',
        IMAGE_FULL: 'ghcr.io/o/app-full',
        IMAGE_EXCHANGE: 'ghcr.io/o/exchange',
        ...env,
      },
      encoding: 'utf8',
    });
    return {
      status: result.status,
      stdout: result.stdout,
      stderr: result.stderr,
      calls: contents('calls').split('\n').filter(Boolean),
      output: contents('output').split('\n').filter(Boolean),
      summary: contents('summary'),
    };
  };
  return { file, contents, add, run };
}
/** Keeps the login where docker does, in $DOCKER_CONFIG, and reads the token from stdin. */
const FAKE_LOGIN = 'if [ "$1" = login ]; then cat > "$DOCKER_CONFIG/config.json"; exit 0; fi';

const sha = 'a'.repeat(40);
const tree = 'b'.repeat(40);
const head = 'c'.repeat(40);
const catalogs = 'd'.repeat(40);
const digest = (c: string) => `sha256:${c.repeat(64)}`;
const repository = 'owner/repo';
const bot = { login: STATUS_CREATOR };
const runUrl = (run: number, attempt = 1) => `https://github.com/${repository}/actions/runs/${run}/attempts/${attempt}`;
const candidateStatus = (name: 'web' | 'full' | 'exchange', d: string, overrides: Record<string, unknown> = {}) => ({
  context: CANDIDATE_CONTEXTS[name],
  state: 'success',
  description: `tree ${tree} ${d}`,
  target_url: runUrl(1),
  creator: bot,
  ...overrides,
});
const statuses = () => [
  { context: STATUS_CONTEXT, state: 'success', description: `tree ${tree}`, creator: bot },
  candidateStatus('web', digest('1')),
  candidateStatus('full', digest('2')),
  candidateStatus('exchange', digest('3')),
];

function evidence(overrides: Record<string, unknown> = {}) {
  return {
    eventName: 'push',
    ref: 'refs/heads/main',
    sha,
    tree,
    repository,
    pulls: [
      {
        number: 7,
        merged_at: '2026-12-08T00:00:00Z',
        merge_commit_sha: sha,
        base: { ref: 'main' },
        head: { sha: head, repo: { full_name: repository } },
      },
    ],
    statuses: statuses(),
    images: {
      web: { digest: digest('1'), catalogs, configHash: 'hash', compression: 'zstd' },
      full: { digest: digest('2'), catalogs, compression: 'zstd' },
      exchange: { digest: digest('3'), compression: 'zstd' },
    },
    catalogsHead: catalogs,
    expectedConfigHash: 'hash',
    expectedCompression: 'zstd',
    ...overrides,
  };
}

describe('the promotion decision', () => {
  it('promotes when every piece of evidence names this tree, and hands over the digests the statuses name', () => {
    expect(decidePromotion(evidence())).toEqual({
      promoted: true,
      certain: true,
      code: 'promoted',
      reason: `#7 tested tree ${tree}`,
      pull: 7,
      digests: { web: digest('1'), full: digest('2'), exchange: digest('3') },
    });
  });

  const CERTAIN_NOS = new Set([
    'a manual run',
    'another branch',
    'an unreadable tree',
    'a direct push',
    'a fork',
    'an open pull request that contains the commit',
    'a pull request merged as another commit',
  ]);
  const replaceStatus = (index: number, value: unknown) => statuses().map((s, i) => (i === index ? value : s));
  it.each([
    ['a manual run', { eventName: 'workflow_dispatch' }, 'workflow_dispatch run builds its own images'],
    ['another branch', { ref: 'refs/heads/next' }, 'is not main'],
    ['an unreadable tree', { tree: '' }, 'tree is unknown'],
    ['a direct push', { pulls: [] }, 'no same-repository pull request'],
    [
      'a fork',
      { pulls: [{ ...evidence().pulls[0], head: { sha: head, repo: { full_name: 'someone/fork' } } }] },
      'no same-repository pull request',
    ],
    [
      'an open pull request that contains the commit',
      { pulls: [{ ...evidence().pulls[0], merged_at: null }] },
      'no same-repository',
    ],
    [
      'a pull request merged as another commit',
      { pulls: [{ ...evidence().pulls[0], merge_commit_sha: 'e'.repeat(40) }] },
      'no same-repository',
    ],
    ['no web-ci status', { statuses: statuses().slice(1) }, 'has no ci/verified-tree success'],
    [
      'a web-ci status for another tree',
      { statuses: replaceStatus(0, { ...statuses()[0], description: `tree ${'f'.repeat(40)}` }) },
      'has no ci/verified-tree',
    ],
    [
      'a failed web-ci status',
      { statuses: replaceStatus(0, { ...statuses()[0], state: 'failure' }) },
      'has no ci/verified-tree',
    ],
    [
      'a web-ci status someone else posted',
      { statuses: replaceStatus(0, { ...statuses()[0], creator: { login: 'mallory' } }) },
      'has no ci/verified-tree',
    ],
    [
      'a missing candidate status',
      { statuses: statuses().filter((s) => s.context !== CANDIDATE_CONTEXTS.full) },
      'no ci/candidate-full status',
    ],
    [
      'a newest set that mixes two runs',
      { statuses: [{ ...candidateStatus('exchange', digest('9'), { target_url: runUrl(2) }), id: 9 }, ...statuses()] },
      'the newest candidate statuses come from different runs',
    ],
    [
      'a newest set that mixes two attempts of one run',
      { statuses: [candidateStatus('web', digest('9'), { target_url: runUrl(1, 2) }), ...statuses()] },
      'come from different runs',
    ],
    [
      'a candidate status that names no run',
      { statuses: replaceStatus(2, candidateStatus('full', digest('2'), { target_url: null })) },
      'ci/candidate-full names no run',
    ],
    [
      'a malformed newest status beside a good older one',
      {
        statuses: [
          { ...candidateStatus('web', 'sha256:short'), id: 20 },
          ...statuses().map((st, i) => ({ ...st, id: i + 1 })),
        ],
      },
      'ci/candidate-web has a malformed description',
    ],
    [
      'a malformed candidate status',
      { statuses: replaceStatus(1, candidateStatus('web', 'sha256:short')) },
      'ci/candidate-web has a malformed description',
    ],
    [
      'a candidate status with no description',
      { statuses: replaceStatus(1, candidateStatus('web', '', { description: null })) },
      'malformed',
    ],
    [
      'a candidate status with trailing text',
      { statuses: replaceStatus(1, candidateStatus('web', `${digest('1')} extra`)) },
      'malformed',
    ],
    [
      'a candidate status from another login',
      { statuses: replaceStatus(2, candidateStatus('full', digest('2'), { creator: { login: 'mallory' } })) },
      'posted by mallory',
    ],
    [
      'a forged candidate status beside the real one',
      { statuses: [...statuses(), candidateStatus('web', digest('1'), { creator: { login: 'mallory' } })] },
      'posted by mallory',
    ],
    [
      'a candidate status naming another tree',
      {
        statuses: replaceStatus(3, {
          ...candidateStatus('exchange', digest('3')),
          description: `tree ${'f'.repeat(40)} ${digest('3')}`,
        }),
      },
      `names tree ${'f'.repeat(40)}`,
    ],
    [
      'a failed candidate status',
      { statuses: replaceStatus(1, candidateStatus('web', digest('1'), { state: 'failure' })) },
      'ci/candidate-web is failure',
    ],
    [
      'a digest the registry does not have',
      { images: { ...evidence().images, exchange: {} } },
      `exchange ${digest('3')} is not in the registry`,
    ],
    [
      'a registry image at another digest',
      { images: { ...evidence().images, web: { ...evidence().images.web, digest: digest('8') } } },
      `web ${digest('1')} is not in the registry`,
    ],
    [
      'gzip layers when main builds zstd',
      { images: { ...evidence().images, full: { ...evidence().images.full, compression: 'gzip' } } },
      'full has gzip layers, main builds zstd',
    ],
    [
      'zstd layers after the rollback to gzip',
      { expectedCompression: 'gzip' },
      'web has zstd layers, main builds gzip',
    ],
    [
      'mixed layers',
      { images: { ...evidence().images, exchange: { ...evidence().images.exchange, compression: 'mixed' } } },
      'exchange has mixed layers',
    ],
    ['an unknown expected compression', { expectedCompression: 'brotli' }, 'brotli is not zstd or gzip'],
    ['an unset expected compression', { expectedCompression: null }, '(unset) is not zstd or gzip'],
    ['catalogs that moved since the build', { catalogsHead: 'e'.repeat(40) }, 'web was built with catalogs'],
    ['catalogs that are unknown', { catalogsHead: null }, 'i18n/catalogs head is unknown'],
    ['changed production variables', { expectedConfigHash: 'other' }, 'production build variables differ'],
    ['an unknown config hash', { expectedConfigHash: null }, 'production build variables differ'],
  ])('refuses %s', (label, overrides, reason) => {
    const decision = decidePromotion(evidence(overrides));
    expect(decision.promoted).toBe(false);
    expect(decision.reason).toContain(reason);
    // Certain only where nothing can change after the push: a status can still be posted (a candidate run finishing
    // or re-run, a required-checks re-run), and the registry, the catalogs and the variables are read separately.
    expect(decision.certain, label).toBe(CERTAIN_NOS.has(label));
  });

  it('ships the newest complete set when a re-run posted new digests', () => {
    // The API lists newest first; the ids decide whatever the order.
    const older = statuses().map((st, i) => ({ ...st, id: i + 1 }));
    const newer = [
      { ...candidateStatus('web', digest('4'), { target_url: runUrl(2) }), id: 11 },
      { ...candidateStatus('full', digest('5'), { target_url: runUrl(2) }), id: 12 },
      { ...candidateStatus('exchange', digest('6'), { target_url: runUrl(2) }), id: 13 },
    ];
    const images = {
      web: { digest: digest('4'), catalogs, configHash: 'hash', compression: 'zstd' },
      full: { digest: digest('5'), catalogs, compression: 'zstd' },
      exchange: { digest: digest('6'), compression: 'zstd' },
    };
    for (const list of [
      [...newer.reverse(), ...older],
      [...older, ...newer],
    ])
      expect(decidePromotion(evidence({ statuses: list, images }))).toMatchObject({
        promoted: true,
        digests: { web: digest('4'), full: digest('5'), exchange: digest('6') },
      });
    // A re-run attempt of the same run counts as another run.
    const attempt2 = newer.map((st) => ({ ...st, target_url: runUrl(1, 2) }));
    expect(decidePromotion(evidence({ statuses: [...older, ...attempt2], images })).promoted).toBe(true);
  });

  it('still refuses a foreign status that is older than the bot’s', () => {
    const list = [
      ...statuses().map((st, i) => ({ ...st, id: i + 10 })),
      { ...candidateStatus('exchange', digest('3'), { creator: { login: 'mallory' } }), id: 1 },
    ];
    expect(decidePromotion(evidence({ statuses: list })).reason).toContain('posted by mallory');
  });

  it('accepts the statuses among others, whatever their order, and a re-run that repeats one', () => {
    const all = [
      { context: 'deploy/production', state: 'success', description: 'Deployed', creator: bot },
      { context: STATUS_CONTEXT, state: 'success', description: `tree ${'f'.repeat(40)}`, creator: bot },
      candidateStatus('full', digest('2')),
      ...statuses().reverse(),
    ];
    expect(decidePromotion(evidence({ statuses: all })).promoted).toBe(true);
  });

  it.each([
    ['a direct push', { pulls: [] }, true],
    ['no web-ci status', { statuses: statuses().slice(1) }, false],
    [
      'a missing candidate status',
      { statuses: statuses().filter((s) => s.context !== CANDIDATE_CONTEXTS.full) },
      false,
    ],
    ['a candidate status naming another tree', { tree: 'f'.repeat(40) }, false],
    ['a digest the registry does not have', { images: { ...evidence().images, exchange: {} } }, false],
    ['catalogs that moved since the build', { catalogsHead: 'e'.repeat(40) }, false],
    ['catalogs that are unknown', { catalogsHead: null }, false],
    ['changed production variables', { expectedConfigHash: 'other' }, false],
    ['an unknown config hash', { expectedConfigHash: null }, false],
    ['another layer compression', { expectedCompression: 'gzip' }, false],
  ])('calls a no for %s certain: %s', (_label, overrides, certain) => {
    expect(decidePromotion(evidence(overrides))).toMatchObject({ promoted: false, certain });
  });

  it('reads the digests from the statuses alone', () => {
    expect(candidateDigests(statuses(), tree)).toEqual({
      digests: { web: digest('1'), full: digest('2'), exchange: digest('3') },
    });
    expect(candidateDigests(statuses(), 'f'.repeat(40))).toEqual({
      code: 'candidate-tree',
      reason: `ci/candidate-web names tree ${tree}, not ${'f'.repeat(40)}`,
    });
  });
});

// Each answer names the rule that decided, so dora-metrics.mjs can count how often, and why, promotion says no.
describe('counting promotion’s answers', () => {
  it.each([
    [{}, 'promoted'],
    [{ eventName: 'workflow_dispatch' }, 'event'],
    [{ ref: 'refs/heads/next' }, 'ref'],
    [{ tree: '' }, 'tree-unknown'],
    [{ pulls: [] }, 'no-pull'],
    [{ pulls: [evidence().pulls[0], { ...evidence().pulls[0], number: 8 }] }, 'many-pulls'],
    [{ statuses: statuses().slice(1) }, 'not-vouched'],
    [{ statuses: statuses().filter((s) => s.context !== CANDIDATE_CONTEXTS.full) }, 'candidate-missing'],
    [
      { statuses: [...statuses(), candidateStatus('web', digest('1'), { creator: { login: 'mallory' } })] },
      'candidate-foreign',
    ],
    [
      { statuses: statuses().map((s, i) => (i === 1 ? candidateStatus('web', digest('1'), { state: 'pending' }) : s)) },
      'candidate-state',
    ],
    [
      { statuses: statuses().map((s, i) => (i === 1 ? candidateStatus('web', 'sha256:short') : s)) },
      'candidate-malformed',
    ],
    [
      {
        statuses: statuses().map((s, i) => (i === 2 ? candidateStatus('full', digest('2'), { target_url: null }) : s)),
      },
      'candidate-no-run',
    ],
    [
      { statuses: [{ ...candidateStatus('exchange', digest('9'), { target_url: runUrl(2) }), id: 9 }, ...statuses()] },
      'candidate-mixed-runs',
    ],
    [{ images: { ...evidence().images, exchange: {} } }, 'not-in-registry'],
    [{ expectedCompression: null }, 'compression-unknown'],
    [{ expectedCompression: 'gzip' }, 'compression'],
    [{ catalogsHead: null }, 'catalogs-unknown'],
    [{ catalogsHead: 'e'.repeat(40) }, 'catalogs'],
    [{ expectedConfigHash: 'other' }, 'config'],
  ])('%o -> %s', (overrides, code) => {
    expect(decidePromotion(evidence(overrides)).code).toBe(code);
  });

  it('writes the code and the promoted image’s asset versions as outputs, one line each', () => {
    const lines = outputLines({ ...decidePromotion(evidence()), tree, staticAssetVersions: '{"music":"x"}\n' });
    expect(lines).toContain('code=promoted');
    expect(lines).toContain('static_asset_versions={"music":"x"} ');
    expect(lines.every((line) => !line.includes('\n'))).toBe(true);
    const no = outputLines({ ...decidePromotion(evidence({ pulls: [] })), tree });
    expect(no).toContain('code=no-pull');
    expect(no).toContain('static_asset_versions=');
  });

  // release-completion drops the merged pull request's pre-merge prefetch, also when main rebuilt its images.
  it('names the merged pull request whatever the answer, once it is known', () => {
    expect(outputLines({ ...decidePromotion(evidence()), tree })).toContain('pull_request=7');
    expect(outputLines({ ...decidePromotion(evidence({ catalogsHead: 'e'.repeat(40) })), tree })).toContain(
      'pull_request=7',
    );
    expect(outputLines({ ...decidePromotion(evidence({ statuses: [] })), tree })).toContain('pull_request=7');
    expect(outputLines({ ...decidePromotion(evidence({ pulls: [] })), tree })).toContain('pull_request=');
    expect(outputLines({ ...decidePromotion(evidence({ eventName: 'workflow_dispatch' })), tree })).toContain(
      'pull_request=',
    );
  });

  it('keeps the answer as a notice annotation dora-metrics can read back, and a summary row', () => {
    const report = reportLines({ ...decidePromotion(evidence({ catalogsHead: null })), tree });
    expect(report.annotation).toBe(
      `::notice title=Image promotion::${REPORT_PREFIX}false certain=false code=catalogs-unknown reason=the i18n/catalogs head is unknown`,
    );
    expect(report.summary).toContain('| false | false | `catalogs-unknown` |');
    // A reason with a newline stays one workflow command.
    expect(reportLines({ promoted: false, certain: false, code: 'error', reason: 'a\nb' }).annotation).toContain(
      'reason=a%0Ab',
    );
  });

  it('prints the notice from the command line', () => {
    const result = spawnSync(process.execPath, [resolve(root, '.github/scripts/promotion.mjs')], {
      env: {
        PATH: process.env.PATH,
        GITHUB_EVENT_NAME: 'workflow_dispatch',
        GITHUB_REF: 'refs/heads/main',
        GITHUB_SHA: sha,
      },
      encoding: 'utf8',
    });
    expect(result.status).toBe(0);
    expect(result.stdout).toContain(`::notice title=Image promotion::${REPORT_PREFIX}false certain=true code=event`);
  });
});

describe('layer compression', () => {
  const zstd = { mediaType: 'application/vnd.oci.image.layer.v1.tar+zstd' };
  const ociGzip = { mediaType: 'application/vnd.oci.image.layer.v1.tar+gzip' };
  const dockerGzip = { mediaType: 'application/vnd.docker.image.rootfs.diff.tar.gzip' };
  it.each([
    [[zstd, zstd], 'zstd'],
    [[ociGzip, dockerGzip], 'gzip'],
    [[zstd, ociGzip], 'mixed'],
    [[zstd, { mediaType: 'application/vnd.oci.image.layer.v1.tar' }], 'unknown'],
    [[], 'unknown'],
    [undefined, 'unknown'],
  ])('%j -> %s', (layers, expected) => {
    expect(layerCompression(layers)).toBe(expected);
  });
});

/** A registry holding content-addressed JSON documents, as GHCR does. */
function registry() {
  const objects = new Map<string, string>();
  const put = (body: unknown) => {
    const text = JSON.stringify(body);
    const d = `sha256:${createHash('sha256').update(text).digest('hex')}`;
    objects.set(d, text);
    return d;
  };
  const zstdLayers = [{ mediaType: 'application/vnd.oci.image.layer.v1.tar+zstd', digest: digest('5') }];
  const image = (labels: Record<string, string>, annotations: Record<string, string> = {}, layers = zstdLayers) => {
    const config = put({ config: { Labels: labels } });
    return put({ config: { digest: config }, layers, annotations });
  };
  return { objects, put, image };
}

describe('reading an image from the registry by digest', () => {
  const respond = (body: unknown, status = 200) =>
    new Response(typeof body === 'string' ? body : JSON.stringify(body), { status });

  function serve(objects: Map<string, string>, urls: string[] = []) {
    return (async (url: string) => {
      urls.push(url);
      if (url.includes('/token?')) return respond({ token: 't' });
      const d = /\/(?:manifests|blobs)\/(sha256:[0-9a-f]{64})$/.exec(url)?.[1];
      const body = d && objects.get(d);
      return body ? respond(body) : respond({}, 404);
    }) as typeof fetch;
  }

  it('follows an index to the arm64 manifest and reads its annotation, layers and labels', async () => {
    const { objects, put, image } = registry();
    const platform = image(
      { 'io.rmh.public-config-hash': 'hash', 'io.rmh.static-asset-versions': '{}' },
      { 'io.rmh.catalogs-commit': catalogs },
    );
    const index = put({
      manifests: [
        { digest: platform, platform: { os: 'linux', architecture: 'arm64' } },
        { digest: digest('8'), platform: { os: 'unknown', architecture: 'unknown' } },
      ],
    });
    const urls: string[] = [];
    expect(await readImage('ghcr.io/owner/app', index, 'token', serve(objects, urls))).toEqual({
      digest: index,
      catalogs,
      configHash: 'hash',
      staticAssetVersions: '{}',
      compression: 'zstd',
    });
    expect(urls[0]).toBe('https://ghcr.io/token?service=ghcr.io&scope=repository:owner/app:pull');
    expect(urls[1]).toBe(`https://ghcr.io/v2/owner/app/manifests/${index}`);
    expect(urls.some((url) => url.includes('/manifests/tree-'))).toBe(false);
  });

  it('answers nothing for a digest the registry does not have, or a malformed one', async () => {
    const urls: string[] = [];
    expect(await readImage('ghcr.io/owner/app', digest('4'), 'token', serve(new Map(), urls))).toEqual({});
    expect(await readImage('ghcr.io/owner/app', 'latest', 'token', serve(new Map(), urls))).toEqual({});
    expect(urls.filter((url) => url.includes('/manifests/'))).toEqual([
      `https://ghcr.io/v2/owner/app/manifests/${digest('4')}`,
    ]);
  });

  it('refuses a registry answer whose bytes do not hash to the digest asked for', async () => {
    const { objects, image } = registry();
    const real = image({});
    objects.set(digest('6'), objects.get(real)!);
    await expect(readImage('ghcr.io/owner/app', digest('6'), 'token', serve(objects))).rejects.toThrow(
      'the registry answered',
    );
  });

  it('reads the Chromium refresh month the web image’s RUN history records', () => {
    const run = (args: string) => ({ created_by: `RUN ${args} /bin/sh -c apk add --no-cache chromium # buildkit` });
    expect(
      chromiumRefresh([
        { created_by: 'COPY . /app' },
        run('|1 CHROMIUM_REFRESH=2026-12'),
        run('|1 CHROMIUM_REFRESH=2026-12'),
      ]),
    ).toBe('2026-12');
    expect(chromiumRefresh([run('|2 OTHER=x CHROMIUM_REFRESH=2027-01')])).toBe('2027-01');
    // full and exchange take no such argument; two months, or none, is no answer.
    expect(chromiumRefresh([{ created_by: 'RUN /bin/sh -c make' }])).toBeUndefined();
    expect(chromiumRefresh([run('|1 CHROMIUM_REFRESH=2026-11'), run('|1 CHROMIUM_REFRESH=2026-12')])).toBeUndefined();
    expect(chromiumRefresh(undefined)).toBeUndefined();
  });

  it('reads what a tag names now as the hash of the manifest bytes, and nothing for a missing tag', async () => {
    const manifest = JSON.stringify({ manifests: [] });
    const urls: string[] = [];
    const fetchTag = (async (url: string) => {
      urls.push(url);
      if (url.includes('/token?')) return respond({ token: 't' });
      if (url.endsWith(`/manifests/${sha}`)) return respond(manifest);
      if (url.endsWith('/manifests/broken')) return respond({}, 500);
      return respond({}, 404);
    }) as typeof fetch;
    expect(await readTag('ghcr.io/owner/app', sha, 'token', fetchTag)).toBe(
      `sha256:${createHash('sha256').update(manifest).digest('hex')}`,
    );
    expect(await readTag('ghcr.io/owner/app', 'missing', 'token', fetchTag)).toBeNull();
    await expect(readTag('ghcr.io/owner/app', 'broken', 'token', fetchTag)).rejects.toThrow('HTTP 500');
    const before = urls.length;
    expect(await readTag('ghcr.io/owner/app', '../x', 'token', fetchTag)).toBeNull();
    expect(urls.length).toBe(before);
  });

  it('reads the expected config hash from the bake file with the image’s own asset versions', () => {
    const calls: unknown[][] = [];
    const run = (...args: unknown[]) => {
      calls.push(args);
      return JSON.stringify({ target: { web: { args: { PUBLIC_BUILD_CONFIG_HASH: 'from-bake' } } } });
    };
    expect(expectedConfigHash('{"music":"x"}', run as never)).toBe('from-bake');
    expect(calls[0]?.[1]).toEqual(['buildx', 'bake', '-f', 'docker-bake.hcl', '--print', 'web']);
    expect((calls[0]?.[2] as { env: Record<string, string> }).env.STATIC_ASSET_VERSIONS).toBe('{"music":"x"}');
  });

  it('answers promoted=false without the network on a manual run, and never fails', () => {
    const result = spawnSync(process.execPath, ['.github/scripts/promotion.mjs'], {
      cwd: root,
      env: {
        PATH: process.env.PATH ?? '',
        GITHUB_EVENT_NAME: 'workflow_dispatch',
        GITHUB_REF: 'refs/heads/main',
        GITHUB_SHA: sha,
      },
      encoding: 'utf8',
    });
    expect(result.status).toBe(0);
    expect(result.stdout).toContain('Promotion: no (a workflow_dispatch run builds its own images)');
  });
});

describe('gathering the evidence', () => {
  /** GitHub and GHCR for one merged pull request whose statuses name `named`; the tree tags point at `tagged`. */
  /**
   * `finishAt`: the candidate run is in progress until that moment on the fake clock (`clock.t`, advanced only by
   * `sleep`) and its three statuses exist from then on. `noRun`: the head has no candidate-image run at all.
   * `unvouched`: required-checks never posted ci/verified-tree.
   */
  function world(
    opts: {
      compression?: 'zstd' | 'gzip';
      forge?: boolean;
      finishAt?: number;
      noRun?: boolean;
      unvouched?: boolean;
      /** The head's only candidate run comes from a fork (it never finishes). */
      forkRun?: boolean;
      /** The candidate finished without posting (its test failed). */
      failed?: boolean;
    } = {},
  ) {
    const { objects, image } = registry();
    const layers = [
      { mediaType: `application/vnd.oci.image.layer.v1.tar+${opts.compression ?? 'zstd'}`, digest: digest('5') },
    ];
    const named = {
      web: image(
        { 'io.rmh.public-config-hash': 'hash', 'io.rmh.static-asset-versions': '{}' },
        { 'io.rmh.catalogs-commit': catalogs },
        layers,
      ),
      full: image({}, { 'io.rmh.catalogs-commit': catalogs }, layers),
      exchange: image({ exchange: 'yes' }, {}, layers),
    };
    // An untested image someone with packages: write tagged as this tree's.
    const tagged = image(
      { 'io.rmh.public-config-hash': 'hash', untested: 'yes' },
      { 'io.rmh.catalogs-commit': catalogs },
    );
    const status = (name: 'web' | 'full' | 'exchange') => candidateStatus(name, named[name]);
    const clock = { t: 0, sleeps: [] as number[] };
    const finished = () => clock.t >= (opts.finishAt ?? 0);
    const list = () => [
      ...(opts.unvouched
        ? []
        : [{ context: STATUS_CONTEXT, state: 'success', description: `tree ${tree}`, creator: bot }]),
      ...(finished() && !opts.failed && !opts.forkRun ? [status('web'), status('full'), status('exchange')] : []),
      ...(opts.forge ? [candidateStatus('web', tagged, { creator: { login: 'mallory' } })] : []),
    ];
    const urls: string[] = [];
    const runsUrl = `https://api.github.com/repos/${repository}/actions/workflows/candidate-image.yml/runs?head_sha=${head}&event=pull_request&per_page=100`;
    const fake = (async (url: string) => {
      urls.push(url);
      const json = (body: unknown, status = 200) =>
        new Response(typeof body === 'string' ? body : JSON.stringify(body), { status });
      if (url === `https://api.github.com/repos/${repository}/commits/${sha}/pulls`) return json(evidence().pulls);
      if (url === `https://api.github.com/repos/${repository}/commits/${head}/statuses?per_page=100&page=1`)
        return json(list());
      if (url === runsUrl)
        return json({
          workflow_runs: opts.noRun
            ? []
            : opts.forkRun
              ? [{ status: 'in_progress', conclusion: null, head_repository: { full_name: 'mallory/repo' } }]
              : [
                  {
                    status: finished() ? 'completed' : 'in_progress',
                    conclusion: finished() ? (opts.failed ? 'failure' : 'success') : null,
                    head_repository: { full_name: repository },
                  },
                ],
        });
      if (url === `https://api.github.com/repos/${repository}/git/ref/heads/i18n/catalogs`)
        return json({ object: { sha: catalogs } });
      if (url.includes('/token?')) return json({ token: 't' });
      if (url.includes(`/manifests/tree-`)) return json(objects.get(tagged)!);
      const d = /\/(?:manifests|blobs)\/(sha256:[0-9a-f]{64})$/.exec(url)?.[1];
      const body = d && objects.get(d);
      return body ? json(body) : json({}, 404);
    }) as typeof fetch;
    const io = {
      fetch: fake,
      tree: () => tree,
      configHash: () => 'hash',
      now: () => clock.t,
      sleep: async (ms: number) => {
        clock.sleeps.push(ms);
        clock.t += ms;
      },
      log: () => {},
    };
    return { named, tagged, urls, fake, clock, io, runsUrl };
  }
  const env = (compression = 'zstd') => ({
    GITHUB_EVENT_NAME: 'push',
    GITHUB_REF: 'refs/heads/main',
    GITHUB_SHA: sha,
    GITHUB_REPOSITORY: repository,
    GH_TOKEN: 'token',
    IMAGE_WEB: 'ghcr.io/owner/app',
    IMAGE_FULL: 'ghcr.io/owner/app-full',
    IMAGE_EXCHANGE: 'ghcr.io/owner/exchange',
    IMAGE_COMPRESSION: compression,
  });

  it('promotes the digests the statuses name and never reads a tree tag', async () => {
    const { named, tagged, urls, fake } = world();
    const result = await gatherAndDecide(env(), { fetch: fake, tree: () => tree, configHash: () => 'hash' });
    expect(result).toMatchObject({ promoted: true, tree, digests: named, staticAssetVersions: '{}' });
    expect(Object.values(result.digests ?? {})).not.toContain(tagged);
    expect(urls.some((url) => url.includes('tree-'))).toBe(false);
    for (const name of ['web', 'full', 'exchange'] as const)
      expect(urls.some((url) => url.endsWith(`/manifests/${named[name]}`))).toBe(true);
  });

  it('refuses when someone else posted a candidate status, before reading the registry', async () => {
    const { urls, fake } = world({ forge: true });
    const result = await gatherAndDecide(env(), { fetch: fake, tree: () => tree, configHash: () => 'hash' });
    expect(result.promoted).toBe(false);
    expect(result.reason).toContain('posted by mallory');
    expect(urls.some((url) => url.includes('ghcr.io'))).toBe(false);
  });

  it('answers an uncertain no when a request fails, and never throws', async () => {
    const { fake } = world();
    const failing = (async (url: string) => {
      if (url.includes('ghcr.io')) throw new Error('The operation was aborted due to timeout');
      return fake(url);
    }) as typeof fetch;
    const result = await decideSafely(env(), { fetch: failing, tree: () => tree, configHash: () => 'hash' });
    expect(result).toMatchObject({ tree, promoted: false, certain: false });
    expect(result.reason).toContain('could not gather the evidence (The operation was aborted due to timeout)');
    const lines = outputLines(result);
    expect(lines).toContain('promoted=false');
    expect(lines).toContain('certain=false');
    expect(lines.filter((line) => line.startsWith('reason='))).toHaveLength(1);
  });

  it('answers a certain no for a push with no pull request, before reading the registry', async () => {
    const urls: string[] = [];
    const none = (async (url: string) => {
      urls.push(url);
      return new Response('[]', { status: 200 });
    }) as typeof fetch;
    const result = await decideSafely(env(), { fetch: none, tree: () => tree });
    expect(result).toMatchObject({ promoted: false, certain: true });
    expect(outputLines(result)).toContain('certain=true');
    expect(urls).toEqual([`https://api.github.com/repos/${repository}/commits/${sha}/pulls`]);
  });

  it('never asks about the candidate run when its statuses are already there', async () => {
    const { urls, io, clock } = world();
    const result = await gatherAndDecide(env(), io);
    expect(result.promoted).toBe(true);
    expect(urls.some((url) => url.includes('/actions/'))).toBe(false);
    expect(clock.sleeps).toEqual([]);
  });

  it('waits for a candidate run still going when the commit lands, then promotes what it posted', async () => {
    const finishAt = 11 * 60_000;
    const { named, io, clock, runsUrl, urls } = world({ finishAt });
    const result = await gatherAndDecide(env(), io);
    expect(result).toMatchObject({ promoted: true, certain: true, digests: named });
    expect(clock.t).toBeGreaterThanOrEqual(finishAt);
    expect(clock.t).toBeLessThan(finishAt + POLL_SECONDS * 1000 + 1);
    expect(clock.sleeps.every((ms) => ms <= POLL_SECONDS * 1000)).toBe(true);
    // The run's state is read before the statuses on every round, so a run seen finished has posted everything.
    const order = urls.filter((url) => url === runsUrl || url.includes(`/commits/${head}/statuses`));
    expect(order[0]).toContain('/statuses');
    for (let i = 1; i < order.length; i += 2) {
      expect(order[i]).toBe(runsUrl);
      expect(order[i + 1]).toContain('/statuses');
    }
  });

  it('answers an uncertain no when the wait runs out, never past the limit', async () => {
    const { io, clock } = world({ finishAt: 60 * 60_000 });
    const result = await decideSafely({ ...env(), PROMOTION_WAIT_SECONDS: '300' }, io);
    expect(result).toMatchObject({ promoted: false, certain: false });
    expect(result.reason).toContain('no ci/candidate-web status');
    expect(clock.t).toBe(300_000);
    expect(outputLines(result)).toContain('certain=false');
  });

  it('uses the default wait when the variable is unset', async () => {
    const { io, clock } = world({ finishAt: 10 * 60 * 60_000 });
    const result = await gatherAndDecide(env(), io);
    expect(result).toMatchObject({ promoted: false, certain: false });
    expect(clock.t).toBe(DEFAULT_WAIT_SECONDS * 1000);
  });

  it('never sleeps with a wait of 0, and still calls the no uncertain while the run is going', async () => {
    const { io, clock } = world({ finishAt: 60_000 });
    const result = await gatherAndDecide({ ...env(), PROMOTION_WAIT_SECONDS: '0' }, io);
    expect(result).toMatchObject({ promoted: false, certain: false });
    expect(clock.sleeps).toEqual([]);
  });

  it('calls a no uncertain when the candidate finished without posting, since a re-run may still post', async () => {
    const { io, clock } = world({ finishAt: 5 * 60_000, failed: true });
    const result = await gatherAndDecide(env(), io);
    expect(result).toMatchObject({ promoted: false, certain: false });
    expect(clock.t).toBe(5 * 60_000);
  });

  it('does not wait for a fork’s candidate run', async () => {
    const { io, clock } = world({ finishAt: 60_000, forkRun: true });
    const result = await gatherAndDecide(env(), io);
    expect(result).toMatchObject({ promoted: false, certain: false });
    expect(clock.sleeps).toEqual([]);
  });

  it('polls again when the statuses read fails on the round that sees the run finished', async () => {
    const finishAt = 2 * 60_000;
    const { io, clock, named } = world({ finishAt });
    let failed = false;
    const flaky = (async (url: string) => {
      if (url.includes(`/commits/${head}/statuses`) && clock.t >= finishAt && !failed) {
        failed = true;
        return new Response('{}', { status: 502 });
      }
      return io.fetch(url);
    }) as typeof fetch;
    const result = await gatherAndDecide(env(), { ...io, fetch: flaky });
    expect(failed).toBe(true);
    expect(result).toMatchObject({ promoted: true, digests: named });
  });

  it('keeps waiting through a failed request and still promotes', async () => {
    const { io, clock, runsUrl, named } = world({ finishAt: 2 * 60_000 });
    let failures = 2;
    const flaky = (async (url: string) => {
      if (url === runsUrl && failures-- > 0) return new Response('{}', { status: 502 });
      return io.fetch(url);
    }) as typeof fetch;
    const result = await gatherAndDecide(env(), { ...io, fetch: flaky });
    expect(result).toMatchObject({ promoted: true, digests: named });
    expect(clock.t).toBeGreaterThanOrEqual(2 * 60_000);
  });

  it('answers at once when the head has no candidate run, uncertain since a status may still come', async () => {
    const { io, clock } = world({ finishAt: 60_000, noRun: true });
    const result = await gatherAndDecide(env(), io);
    expect(result).toMatchObject({ promoted: false, certain: false });
    expect(result.reason).toContain('no ci/candidate-web status');
    expect(clock.sleeps).toEqual([]);
  });

  it('does not wait for a tree web-ci never vouched for', async () => {
    const { io, clock, urls } = world({ finishAt: 60_000, unvouched: true });
    const result = await gatherAndDecide(env(), io);
    // Uncertain: required-checks can still post ci/verified-tree (a re-run after a bypass merge).
    expect(result).toMatchObject({ promoted: false, certain: false });
    expect(result.reason).toContain(`no ${STATUS_CONTEXT} success`);
    expect(clock.sleeps).toEqual([]);
    expect(urls.some((url) => url.includes('/actions/'))).toBe(false);
  });

  it('answers an uncertain no when asking about the run keeps failing until the deadline', async () => {
    const { io, clock } = world({ finishAt: 60 * 60_000 });
    const failing = (async (url: string) => {
      if (url.includes('/actions/')) return new Response('{}', { status: 403 });
      return io.fetch(url);
    }) as typeof fetch;
    const result = await decideSafely({ ...env(), PROMOTION_WAIT_SECONDS: '120' }, { ...io, fetch: failing });
    expect(result).toMatchObject({ promoted: false, certain: false });
    expect(result.reason).toContain('HTTP 403');
    expect(clock.t).toBe(120_000);
  });

  it.each([
    [undefined, DEFAULT_WAIT_SECONDS],
    ['', DEFAULT_WAIT_SECONDS],
    ['600', 600],
    ['99999', MAX_WAIT_SECONDS],
    ['0', 0],
    ['-5', 0],
    ['ten', 0],
    ['1.5', 0],
  ])('reads PROMOTION_WAIT_SECONDS %j as %i', (value, seconds) => {
    expect(waitSeconds(value)).toBe(seconds);
  });

  it('refuses images whose layers are not the compression main would build', async () => {
    const { fake } = world({ compression: 'gzip' });
    const result = await gatherAndDecide(env('zstd'), { fetch: fake, tree: () => tree, configHash: () => 'hash' });
    expect(result).toMatchObject({ promoted: false, reason: 'web has gzip layers, main builds zstd' });
  });
});

const hasWrite = (permissions: Job['permissions'], scope: string) =>
  permissions === 'write-all' || (typeof permissions === 'object' && permissions[scope] === 'write');
const usesSteps = (job: Job) => (job.steps ?? []).map((s) => s.uses ?? '');
const runs = (job: Job) => (job.steps ?? []).map((s) => s.run ?? '').join('\n');
const DEPENDENCY_CODE = /\b(pnpm|npx|yarn|npm)\b|node_modules|setup-deps/;

describe('candidate-image.yml: build, test, then the required check', () => {
  const candidate = workflow('.github/workflows/candidate-image.yml');
  const build = candidate.jobs.build!;
  const buildLocal = candidate.jobs['build-local']!;
  const test = candidate.jobs.test!;
  const final = candidate.jobs['candidate-image']!;
  const treeTags = candidate.jobs['tree-tags']!;
  const buildStep = (name: string) => build.steps!.find((s) => s.name === name || s.id === name)!;
  const testStep = (name: string) => test.steps!.find((s) => s.name === name || s.id === name)!;

  it('keeps the required check’s job id, and asks for writes only at job level', () => {
    expect(Object.keys(candidate.jobs)).toEqual([
      'seed',
      'translate',
      'prebuild',
      'build',
      'build-local',
      'test',
      'candidate-image',
      'tree-tags',
    ]);
    expect(candidate.permissions).toEqual({ contents: 'read' });
    expect(candidate.jobs.seed!.permissions).toEqual({ contents: 'read' });
    // actions: read lets build and test read this run's jobs and artifacts (the waits that replaced `needs:`).
    expect(build.permissions).toEqual({ actions: 'read', contents: 'read', packages: 'write' });
    expect(buildLocal.permissions).toEqual({ actions: 'read', contents: 'read', packages: 'read' });
    expect(test.permissions).toEqual({ actions: 'read', contents: 'read', packages: 'read' });
    // pull-requests: read only for the pre-merge prefetch's check that the pull request is approved or set to merge.
    expect(final.permissions).toEqual({ contents: 'read', 'pull-requests': 'read', statuses: 'write' });
    expect(treeTags.permissions).toEqual({ contents: 'read', packages: 'write' });
  });

  // Dependabot's pull requests come from this repository, and GitHub honours a workflow's `permissions` for them, so a
  // github-actions bump would run the new, unreviewed action SHA inside `build` with packages: write. They take
  // build-local, which is `build`'s own steps with a token that writes nothing.
  it('runs build only for a same-repository pull request a person opened, and the same steps read-only otherwise', () => {
    const notDependabot = "github.event.pull_request.user.login != 'dependabot[bot]'";
    expect(build.if).toBe(`github.event.pull_request.head.repo.full_name == github.repository && ${notDependabot}`);
    expect(buildLocal.if).toBe(
      "github.event.pull_request.head.repo.full_name != github.repository || github.event.pull_request.user.login == 'dependabot[bot]'",
    );
    expect(test.if).toContain(notDependabot);
    expect(buildLocal.steps).toEqual(build.steps);
    expect(buildLocal.outputs).toEqual(build.outputs);
    expect(buildLocal['timeout-minutes']).toBe(build['timeout-minutes']);
    // The shared classify step answers push=true only inside `build`.
    expect(buildStep('classify').env?.SAME_REPO).toContain("github.job == 'build' && ");
    expect(buildStep('classify').env?.SAME_REPO).toContain(notDependabot);
  });

  it('runs no dependency code in build, and checks out without persisted credentials', () => {
    expect(usesSteps(build).filter((u) => u.includes('setup-deps'))).toEqual([]);
    expect(runs(build)).not.toMatch(DEPENDENCY_CODE);
    const checkout = build.steps!.find((s) => s.uses?.startsWith('actions/checkout@'))!;
    expect(checkout.with?.['persist-credentials']).toBe(false);
    // The tests (and so setup-deps) run in build only on a fork's pull request, whose token GitHub makes read-only.
    const local = build.steps!.filter((s) => s.uses?.startsWith('./'));
    expect(local.map((s) => s.uses)).toEqual(['./.github/actions/candidate-test']);
    expect(local[0]!.if).toBe("steps.classify.outputs.candidate == 'true' && steps.classify.outputs.push == 'false'");
  });

  it('restores the image-variant seed in a job without a write token, and hands it to build as an artifact', () => {
    const seed = candidate.jobs.seed!;
    // build starts with seed and waits for the artifact at most a minute (then encodes cold).
    expect(build.needs).toBeUndefined();
    const wait = buildStep('seed-wait');
    expect(wait.run).toBe(
      'node scripts/ci/await-run-artifact.mjs --job seed --artifact variants-seed --timeout 60 --poll 10',
    );
    expect(wait.env).toEqual({ GH_TOKEN: '${{ github.token }}' });
    const restore = seed.steps!.find((s) => s.uses?.startsWith('actions/cache/restore@'))!;
    const deployRestore = workflow('.github/workflows/deploy.yml').jobs.build!.steps!.find(
      (s) => s.id === 'variants-seed',
    )!;
    expect(restore.with).toEqual(deployRestore.with);
    const upload = seed.steps!.find((s) => s.id === 'upload')!;
    expect(upload.uses).toMatch(/^actions\/upload-artifact@[0-9a-f]{40}$/);
    expect(upload.with).toMatchObject({ name: 'variants-seed', path: restore.with!.path });
    expect(seed.outputs?.found).toBe("${{ steps.upload.outcome == 'success' }}");
    const fetchSeed = buildStep('variants-seed');
    expect(fetchSeed.uses).toMatch(/^actions\/download-artifact@[0-9a-f]{40}$/);
    expect(fetchSeed.with).toEqual({ name: 'variants-seed', path: '.cache/variants-seed' });
    expect(fetchSeed.if).toBe("steps.classify.outputs.candidate == 'true' && steps.seed-wait.outputs.found == 'true'");
    expect(fetchSeed['continue-on-error' as keyof Step]).toBe(true);
    // Fetched before any credential exists on the runner: the private config is empty, and the builder boots
    // without one, until the login.
    const steps = build.steps!;
    expect(steps.indexOf(wait)).toBeLessThan(steps.indexOf(fetchSeed));
    expect(steps.indexOf(fetchSeed)).toBeLessThan(steps.indexOf(buildStep('Log in to GHCR')));
    expect(buildStep('images').env?.VARIANTS_SEED).toBe(
      "${{ steps.variants-seed.outcome == 'success' && '.cache/variants-seed' || '' }}",
    );
  });

  /** setup-buildx took 7-12 s after the checkout; the builder needs neither the repository nor the credentials. */
  it('boots the BuildKit builder in the background before the checkout, with the runner’s own buildx', () => {
    const steps = build.steps!;
    const start = buildStep('Make a private Docker config and start the BuildKit builder');
    const collect = buildStep('Wait for the BuildKit builder');
    expect(steps.indexOf(start)).toBe(0);
    expect(start.if).toBeUndefined();
    expect(steps.filter((s) => s.uses?.startsWith('docker/setup-buildx-action@'))).toEqual([]);
    // Collected before the seed's wait and the login.
    expect(collect.if).toBe("steps.classify.outputs.candidate == 'true'");
    expect(steps.indexOf(collect)).toBeLessThan(steps.indexOf(buildStep('seed-wait')));
    expect(steps.indexOf(collect)).toBeLessThan(steps.indexOf(buildStep('Log in to GHCR')));
  });

  describe('the BuildKit builder, started and collected', () => {
    // No entitlement beyond the defaults: the Dockerfiles need neither network.host nor security.insecure.
    const create = 'docker buildx create --name candidate --driver docker-container --use --bootstrap';
    const inspect = 'docker buildx inspect candidate';
    /** Both steps on one runner; `boot` is what `docker buildx create` does. */
    function boot(body: string, sleep = '', between = '') {
      const host = runner({ docker: `if [ "$2" = create ]; then echo booting\n${body}\nfi`, sleep });
      const env = { DOCKER_CONFIG: host.file('docker-config') };
      const start = buildStep('Make a private Docker config and start the BuildKit builder').run!;
      const collect = buildStep('Wait for the BuildKit builder').run!;
      return { host, ...host.run(`(${start}\n) && ${between || ':'} && (${collect}\n)`, env) };
    }

    it('creates it once, with a Docker config only the runner’s user can read', () => {
      const { host, status, stdout, calls } = boot('exit 0');
      expect(status).toBe(0);
      expect(calls).toEqual([create, inspect]);
      expect(stdout).toContain('booting');
      expect(statSync(host.file('docker-config')).mode & 0o777).toBe(0o700);
    });

    // A deadline would have both creates race for the same builder container.
    it('waits for a slow start however long it takes, without creating a second one', () => {
      const { status, calls } = boot(
        'for _ in {1..500}; do [ "$(cat "$RUNNER_TEMP/polls" 2>/dev/null | wc -l)" -lt 400 ] || exit 0; /bin/sleep 0.02; done; exit 1',
        'echo >> "$RUNNER_TEMP/polls"',
      );
      expect(status).toBe(0);
      expect(calls).toEqual([create, inspect]);
    });

    it('creates it in the foreground once the background start has failed', () => {
      const { status, stdout, calls } = boot(
        '[ -e "$RUNNER_TEMP/failed" ] || { touch "$RUNNER_TEMP/failed"; exit 1; }',
      );
      expect(status).toBe(0);
      expect(stdout).toContain('::warning::The BuildKit builder did not start in the background');
      expect(calls).toEqual([create, 'docker buildx rm --force candidate', create, inspect]);
    });

    it('creates it in the foreground when the background start was lost', () => {
      const lost =
        'until [ -s "$RUNNER_TEMP/buildx.status" ]; do /bin/sleep 0.02; done && rm "$RUNNER_TEMP/buildx.status" "$RUNNER_TEMP/buildx.pid"';
      const { status, calls } = boot('exit 0', '', lost);
      expect(status).toBe(0);
      expect(calls.slice(1)).toEqual(['docker buildx rm --force candidate', create, inspect]);
    });

    it('fails when neither start works', () => {
      const { status, calls } = boot('exit 1');
      expect(status).not.toBe(0);
      expect(calls).not.toContain(inspect);
    });
  });

  it('fetches the catalogs in the background and waits for them before anything reads locales/', () => {
    const steps = build.steps!;
    const start = buildStep('Start pulling translation catalogs');
    const collect = buildStep('Wait for the translation catalogs');
    expect(steps.indexOf(buildStep('Fetch the base commit'))).toBeLessThan(steps.indexOf(start));
    expect(steps.indexOf(start)).toBeLessThan(steps.indexOf(buildStep('seed-wait')));
    expect(steps.indexOf(collect)).toBeLessThan(steps.indexOf(buildStep('reuse')));
    expect(steps.indexOf(collect)).toBeLessThan(steps.indexOf(buildStep('images')));
  });

  it.each([
    [0, 0],
    [3, 1],
  ])('ends the catalogs’ wait with their log when the pull exits %i: exit %i', (pull, status) => {
    const host = runner({});
    host.add('scripts/i18n-pull.sh', `/bin/sleep 0.2; echo "pulled some"; exit ${pull}\n`);
    const start = buildStep('Start pulling translation catalogs').run!;
    const collect = buildStep('Wait for the translation catalogs').run!;
    // The steps' own second between two looks: 300 of them pass at once with the runner's stand-in.
    const result = host.run(`(${start}\n) && PATH=/usr/bin:/bin && (${collect}\n)`);
    expect(result.status).toBe(status);
    expect(result.stdout).toContain('pulled some');
    if (pull) expect(result.stdout).toContain(`::error::scripts/i18n-pull.sh: ${pull}`);
  });

  /** The paths .dockerignore drops (root *.md but README.md, testing/, deploy/, ...) need not be checked out to build. */
  it('checks out only what the build reads, and the tests’ files again before a fork’s tests', () => {
    const checkout = build.steps!.find((s) => s.uses?.startsWith('actions/checkout@'))!;
    const sparse = String(checkout.with?.['sparse-checkout']).trim().split('\n');
    expect(sparse).toEqual([
      '/*',
      '!/docs/',
      '/docs/*/build/package.json',
      '!/data/balatro/',
      '!/data/balatro-mp/',
      '!/testing/',
      '!/deploy/',
      '!/*.md',
      '/README.md',
    ]);
    const dockerignore = read('.dockerignore').split('\n');
    for (const excluded of ['docs', 'data/balatro/', 'data/balatro-mp/', 'testing', 'deploy', '*.md', '!README.md'])
      expect(dockerignore).toContain(excluded);
    // static-asset-versions.mjs reads the dockerignored public/music and public/sprites: they stay.
    expect(sparse.some((line) => line.startsWith('!/public'))).toBe(false);
    const widen = buildStep("Check out the test files for the fork's tests");
    expect(widen.if).toBe("steps.classify.outputs.candidate == 'true' && steps.classify.outputs.push == 'false'");
    expect(widen.run).toBe("git sparse-checkout set --no-cone '/*' '!/docs/' '/docs/*/build/package.json'");
    expect(build.steps!.indexOf(widen) + 1).toBe(
      build.steps!.indexOf(build.steps!.find((s) => s.uses === './.github/actions/candidate-test')!),
    );
    const testCheckout = test.steps!.find((s) => s.uses?.startsWith('actions/checkout@'))!;
    expect(String(testCheckout.with?.['sparse-checkout']).trim().split('\n')).toEqual([
      '/*',
      '!/docs/',
      '/docs/*/build/package.json',
      '!/public/',
      '!/data/balatro/',
    ]);
  });

  it('runs host scripts in build that import nothing outside node builtins and the repository', () => {
    const scripts = [...runs(build).matchAll(/\bnode (\S+\.mjs)/g)].map((m) => m[1]!);
    expect([...new Set(scripts)].sort()).toEqual([
      '.github/scripts/bake-timing.mjs',
      '.github/scripts/classify-change.mjs',
      'scripts/ci/await-prebuilds.mjs',
      'scripts/ci/await-run-artifact.mjs',
      'scripts/ci/pr-catalogs.mjs',
      'scripts/ci/reuse-base-images.mjs',
      'scripts/static-asset-versions.mjs',
    ]);
    // What they import, and what that imports (reuse-base-images.mjs reads the registry through promotion.mjs).
    const seen = new Set<string>();
    const visit = (script: string) => {
      if (seen.has(script)) return;
      seen.add(script);
      const specifiers = [
        ...read(script).matchAll(/(?:^import\s[^'"]*|\bimport\(|\brequire\()\s*['"]([^'"]+)['"]/gm),
      ].map((m) => m[1]!);
      expect(specifiers.length, script).toBeGreaterThan(0);
      for (const specifier of specifiers) {
        expect(specifier, `${script} imports ${specifier}`).toMatch(/^(node:|\.\.?\/)/);
        if (specifier.startsWith('.')) visit(posix.normalize(posix.join(posix.dirname(script), specifier)));
      }
    };
    for (const script of scripts) visit(script);
    expect(seen).toContain('.github/scripts/promotion.mjs');
    // Shell scripts: the commands, not the comments (scripts/i18n-pull.sh mentions `pnpm dev` in its header).
    const shells = [...runs(build).matchAll(/\bbash (\S+\.sh)/g)].map((m) => m[1]!);
    expect(shells).toEqual(['scripts/i18n-pull.sh']);
    for (const script of shells) {
      const commands = read(script)
        .split('\n')
        .filter((line) => !/^\s*#/.test(line))
        .join('\n');
      expect(commands, script).not.toMatch(DEPENDENCY_CODE);
    }
  });

  it('keeps the registry login in a private Docker config that only the build reads, deleted right after', () => {
    const scoped = build.steps!.filter((s) => s.env?.DOCKER_CONFIG);
    for (const step of scoped) expect(step.env!.DOCKER_CONFIG).toBe('${{ runner.temp }}/candidate-docker-config');
    expect(scoped.map((s) => s.name ?? s.uses?.split('@')[0])).toEqual([
      'Make a private Docker config and start the BuildKit builder',
      'Wait for the BuildKit builder',
      'Log in to GHCR',
      'Build the production images',
      'Remove the registry credentials',
    ]);
    const steps = build.steps!;
    const remove = steps.indexOf(buildStep('Remove the registry credentials'));
    expect(remove).toBe(steps.indexOf(buildStep('images')) + 1);
    expect(steps[remove]!.if).toBe('always()');
    expect(steps[remove]!.run).toBe('rm -rf "$DOCKER_CONFIG"');
    expect(steps.filter((s) => s.run?.includes('docker login'))).toEqual([buildStep('Log in to GHCR')]);
  });

  it('builds with the production config the deploy build uses', () => {
    const bake = buildStep('images');
    const reuse = buildStep('reuse');
    const deployBuild = workflow('.github/workflows/deploy.yml').jobs.build!.steps!.find((s) => s.id === 'images')!;
    for (const name of Object.keys(deployBuild.env!).filter((key) =>
      /^(VITE_|BETTER_AUTH|COMPOSE|DATABASE_URL|IMAGE_COMPRESSION)/.test(key),
    )) {
      expect(bake.env?.[name], name).toBe(deployBuild.env![name]);
      // The reuse decision computes the config hash the bake would, from the same variables.
      expect(reuse.env?.[name], `reuse ${name}`).toBe(deployBuild.env![name]);
    }
    expect(bake.env?.CANDIDATE_TAG).toBe('candidate-${{ steps.classify.outputs.tree }}');
  });

  /** An `images` step against a docker that bakes `digests`, and the command line of its bake of the images. */
  function bakeImages(run: string, env: Record<string, string>, digests: Record<string, string>, failures = 0) {
    const metadata = Object.fromEntries(
      Object.entries(digests).map(([name, d]) => [name, { 'containerimage.digest': d }]),
    );
    const host = runner({
      docker: [
        '[[ "$*" == *" --metadata-file "* ]] || exit 0',
        `if [ "$(grep -c -- --metadata-file "$RUNNER_TEMP/calls")" -le ${failures} ]; then exit 1; fi`,
        'echo "versions $STATIC_ASSET_VERSIONS"',
        `echo '${JSON.stringify(metadata)}' > "$RUNNER_TEMP/images.json"`,
      ].join('\n'),
      node: 'case "$*" in scripts/static-asset-versions.mjs) echo assets-1 ;; *"pr-catalogs.mjs content") echo content-1 ;; esac',
    });
    host.add('locales/.catalogs-commit', catalogs);
    const result = host.run(run, env);
    return { ...result, bakes: result.calls.filter((call) => call.includes(' --metadata-file ')) };
  }
  const digests = { web: digest('1'), full: digest('2'), exchange: digest('3') };
  const pushed = { PUSH: 'true', REUSE: 'false', PR_PREBUILT_TREE: tree, CANDIDATE_TAG: `candidate-${tree}` };

  // main's own build records the catalogs commit the same way, so the images it builds can be reused by a pull
  // request on top of it (scripts/ci/reuse-base-images.mjs needs the annotation on the base commit's images).
  it.each([
    ['candidate-image.yml', 'build'],
    ['deploy.yml', 'build'],
  ])('bakes the catalogs and asset versions into %s’s images and hands over what it pushed', (file, job) => {
    const run = workflow(`.github/workflows/${file}`).jobs[job]!.steps!.find((s) => s.id === 'images')!.run!;
    const { status, stdout, output, bakes } = bakeImages(run, pushed, digests);
    expect(status).toBe(0);
    expect(bakes).toHaveLength(1);
    for (const part of [
      '--push',
      `--set web.annotations=manifest:io.rmh.catalogs-commit=${catalogs}`,
      `--set full.annotations=manifest:io.rmh.catalogs-commit=${catalogs}`,
      '--set web.annotations=manifest:io.rmh.catalogs-content=content-1',
      `--set web.contexts.rust-builder=docker-image://ghcr.io/o/app:prebuild-${tree}-rust-builder`,
    ])
      expect(bakes[0]).toContain(` ${part} `);
    expect(stdout).toContain('versions assets-1');
    expect(output).toEqual([`web=${digest('1')}`, `full=${digest('2')}`, `exchange=${digest('3')}`]);
  });

  it('loads a fork’s images instead of pushing them, and names no digest', () => {
    const { status, output, bakes } = bakeImages(buildStep('images').run!, { ...pushed, PUSH: 'false' }, digests);
    expect(status).toBe(0);
    expect(bakes).toHaveLength(1);
    expect(bakes[0]).toContain(' --load ');
    expect(bakes[0]).not.toContain('--push');
    expect(output).toEqual([]);
  });

  it('bakes once more after a failure, and no third time', () => {
    const run = buildStep('images').run!;
    const second = bakeImages(run, pushed, digests, 1);
    expect([second.status, second.bakes.length]).toEqual([0, 2]);
    const never = bakeImages(run, pushed, digests, 9);
    expect([never.status, never.bakes.length, never.output]).toEqual([1, 2, []]);
  });

  it('fails on a digest bake reported in another form, and hands that one over to nobody', () => {
    const { status, stdout, output } = bakeImages(buildStep('images').run!, pushed, { ...digests, full: 'sha256:x' });
    expect(status).toBe(1);
    expect(stdout).toContain("bake reported 'sha256:x' for full");
    expect(output.join()).not.toContain('full=');
  });

  it('pushes only for a same-repository pull request, and hands over checked digests', () => {
    const classify = buildStep('classify');
    expect(classify.env?.SAME_REPO).toBe(
      "${{ github.job == 'build' && github.event.pull_request.head.repo.full_name == github.repository && github.event.pull_request.user.login != 'dependabot[bot]' }}",
    );
    const answer = (SAME_REPO: string, named = tree) =>
      runner({ git: `[ "$1" != rev-parse ] || echo '${named}'` }).run(classify.run!, { SAME_REPO });
    expect(answer('true').output).toEqual([`tree=${tree}`, 'push=true']);
    for (const other of ['false', '', 'True']) expect(answer(other).output, other).toContain('push=false');
    const bad = answer('true', 'HEAD^{tree}');
    expect([bad.status, bad.output]).toEqual([1, []]);
    expect(build.outputs).toEqual({
      candidate: '${{ steps.classify.outputs.candidate }}',
      push: '${{ steps.classify.outputs.push }}',
      tree: '${{ steps.classify.outputs.tree }}',
      web: '${{ steps.images.outputs.web }}',
      full: '${{ steps.images.outputs.full }}',
      exchange: '${{ steps.images.outputs.exchange }}',
    });
  });

  it('reuses the base commit’s images only for a same-repository change outside the contexts, by digest', () => {
    const reuse = buildStep('reuse');
    expect(reuse.if).toBe("steps.classify.outputs.candidate == 'true' && steps.classify.outputs.push == 'true'");
    expect(reuse.run).toBe('node scripts/ci/reuse-base-images.mjs');
    expect(reuse.env).toMatchObject({
      GHCR_TOKEN: '${{ github.token }}',
      BASE_SHA: '${{ github.event.pull_request.base.sha }}',
    });
    expect(reuse.env?.DOCKER_CONFIG).toBeUndefined();
    const images = buildStep('images');
    expect(images.env).toMatchObject({
      REUSE: '${{ steps.reuse.outputs.reuse }}',
      REUSE_WEB: '${{ steps.reuse.outputs.web }}',
    });
  });

  it('copies exactly the checked base digests, and builds when the decision is not a yes', () => {
    const run = buildStep('images').run!;
    const bin = mkdtempSync(resolve(tmpdir(), 'fake-docker-'));
    writeFileSync(
      resolve(bin, 'docker'),
      '#!/bin/sh\nprintf "%s|" "$@" >> "$(dirname "$0")/calls"; echo >> "$(dirname "$0")/calls"\n',
      { mode: 0o755 },
    );
    writeFileSync(resolve(bin, 'node'), '#!/bin/sh\necho "{}"\n', { mode: 0o755 });
    mkdirSync(resolve(bin, 'locales'));
    writeFileSync(resolve(bin, 'locales/.catalogs-commit'), catalogs);
    const calls = () =>
      existsSync(resolve(bin, 'calls')) ? readFileSync(resolve(bin, 'calls'), 'utf8').trim().split('\n') : [];
    const output = resolve(bin, 'output');
    const env = {
      PATH: `${bin}:/usr/bin:/bin`,
      GITHUB_OUTPUT: output,
      RUNNER_TEMP: bin,
      PUSH: 'true',
      REUSE: 'true',
      CANDIDATE_TAG: `candidate-${tree}`,
      IMAGE_WEB: 'ghcr.io/o/app',
      IMAGE_FULL: 'ghcr.io/o/app-full',
      IMAGE_EXCHANGE: 'ghcr.io/o/exchange',
      REUSE_WEB: digest('1'),
      REUSE_FULL: digest('2'),
      REUSE_EXCHANGE: digest('3'),
    };
    const exec = (overrides: Record<string, string>) =>
      spawnSync('/bin/bash', ['-c', run], { env: { ...env, ...overrides }, encoding: 'utf8', cwd: bin }).status;
    expect(exec({ REUSE_FULL: 'sha256:x; rm -rf /' })).toBe(1);
    expect(calls()).toEqual([]);
    expect(exec({})).toBe(0);
    expect(calls()).toEqual([
      `buildx|imagetools|create|--prefer-index=false|-t|ghcr.io/o/app:candidate-${tree}|ghcr.io/o/app@${digest('1')}|`,
      `buildx|imagetools|create|--prefer-index=false|-t|ghcr.io/o/app-full:candidate-${tree}|ghcr.io/o/app-full@${digest('2')}|`,
      `buildx|imagetools|create|--prefer-index=false|-t|ghcr.io/o/exchange:candidate-${tree}|ghcr.io/o/exchange@${digest('3')}|`,
    ]);
    // The reused digests are build's outputs like built ones: test tests them and the statuses name them.
    expect(readFileSync(output, 'utf8')).toBe(`web=${digest('1')}\nfull=${digest('2')}\nexchange=${digest('3')}\n`);
    // reuse=false (or a fork, whose step never ran, whatever REUSE says): the bake.
    const builds: Record<string, string>[] = [{ REUSE: 'false' }, { PUSH: 'false' }];
    for (const no of builds) {
      writeFileSync(resolve(bin, 'calls'), '');
      exec(no);
      expect(calls().some((line) => line.startsWith('buildx|bake|'))).toBe(true);
      expect(calls().some((line) => line.startsWith('buildx|imagetools|'))).toBe(false);
    }
  });

  it('starts the tests as the Rust is done, beside build’s last steps, in a job that can only read, and waits for the build’s digests', () => {
    // After the Rust, so that four runners do not wait out the compile; its setup fits in build's last two minutes.
    expect(test.needs).toEqual(['seed', 'prebuild']);
    // Not gated on seed's classification: build classifies again, and when the two disagree (one base fetch failed)
    // build can push images that only this job can test.
    expect(test.if).toBe(
      "${{ !cancelled() && github.event.pull_request.head.repo.full_name == github.repository && github.event.pull_request.user.login != 'dependabot[bot]' }}",
    );
    expect(test.name).toBe('test (${{ matrix.shard }}/4)');
    expect(test.strategy).toEqual({ 'fail-fast': false, matrix: { shard: [1, 2, 3, 4] } });
    expect(candidate.jobs.seed!.outputs?.candidate).toBe('${{ steps.classify.outputs.candidate }}');
    expect(hasWrite(test.permissions, 'packages')).toBe(false);
    expect(test.steps!.find((s) => s.uses?.startsWith('actions/checkout@'))!.with?.['persist-credentials']).toBe(false);
    const steps = test.steps!;
    const deps = steps.findIndex((s) => s.uses === './.github/actions/setup-deps');
    const wait = testStep('wait');
    // Fast only in the first minutes, where build's upload usually lands, so the shared API budget holds.
    expect(wait.run).toBe(
      'node scripts/ci/await-run-artifact.mjs --job build --artifact candidate-digests --timeout 2700 --poll 30 --fast-after 0 --fast-until 240 --fast-poll 10 --job-timeout 5400 --fresh',
    );
    // Everything that does not need the digests happens first: the database, main's images, the install; unless seed
    // said no image can change, when the candidate-test action does them itself if build pushed images after all.
    const ready = testStep("Get the smoke test's database and main's images ready");
    expect(steps.indexOf(ready)).toBeLessThan(deps);
    expect(deps).toBeLessThan(steps.indexOf(wait));
    const eager = "needs.seed.outputs.candidate != 'false'";
    expect(ready.if).toBe(eager);
    expect(steps[deps]!.if).toBe(eager);
    // The pulls by digest need the login whichever way.
    expect(testStep('Log in to GHCR to pull').if).toBeUndefined();
    expect(testStep("Fetch the build's digests").with).toEqual({
      name: 'candidate-digests',
      path: '${{ runner.temp }}/candidate-digests',
    });
    const run = steps.find((s) => s.uses === './.github/actions/candidate-test')!;
    expect(run.if).toBe("steps.digests.outputs.tested == 'true'");
    expect(run.with).toEqual({
      tree: '${{ steps.digests.outputs.tree }}',
      'web-digest': '${{ steps.digests.outputs.web }}',
      'full-digest': '${{ steps.digests.outputs.full }}',
      'exchange-digest': '${{ steps.digests.outputs.exchange }}',
      'integration-shard': '${{ matrix.shard }}/4',
      'deps-ready': "${{ needs.seed.outputs.candidate != 'false' }}",
    });
    expect(test.outputs).toEqual({
      tested: '${{ steps.digests.outputs.tested }}',
      tree: '${{ steps.digests.outputs.tree }}',
      web: '${{ steps.digests.outputs.web }}',
      full: '${{ steps.digests.outputs.full }}',
      exchange: '${{ steps.digests.outputs.exchange }}',
    });
    // build hands the same values over as a file, after its credentials are gone.
    const write = buildStep('Write the candidate digests for the test job');
    expect(build.steps!.indexOf(write)).toBeGreaterThan(
      build.steps!.indexOf(buildStep('Remove the registry credentials')),
    );
    expect(write.env).toEqual({
      TREE: '${{ steps.classify.outputs.tree }}',
      WEB: '${{ steps.images.outputs.web }}',
      FULL: '${{ steps.images.outputs.full }}',
      EXCHANGE: '${{ steps.images.outputs.exchange }}',
    });
    expect(buildStep('Hand the candidate digests to the test job').with).toMatchObject({
      name: 'candidate-digests',
      overwrite: true,
    });
  });

  it('waits for build as long as build may run, and keeps the digests long enough for a re-run of test alone', () => {
    const args = testStep('wait').run!.split(' ');
    const flag = (name: string) => Number(args[args.indexOf(name) + 1]);
    // While build runs, the wait lasts until build's own limit (counted from build's start) has passed.
    expect(flag('--job-timeout')).toBe(build['timeout-minutes']! * 60);
    expect(flag('--timeout')).toBeLessThanOrEqual(flag('--job-timeout'));
    // The job outlasts that wait plus its setup and the tests (about fifteen minutes).
    expect(test['timeout-minutes']! * 60).toBeGreaterThanOrEqual(
      flag('--job-timeout') + JOB_TIMEOUT_GRACE_SECONDS + 15 * 60,
    );
    // Polled gently: the repository's tokens share 1,000 API requests an hour.
    expect(flag('--poll')).toBeGreaterThanOrEqual(30);
    expect(
      Number(buildStep('Hand the candidate digests to the test job').with?.['retention-days']),
    ).toBeGreaterThanOrEqual(7);
  });

  /** The test job's reading of the artifact, run with the wait's outputs and a digests file. */
  function readDigests(env: Record<string, string>, file?: object) {
    const dir = mkdtempSync(resolve(tmpdir(), 'candidate-digests-'));
    if (file) {
      mkdirSync(resolve(dir, 'candidate-digests'));
      writeFileSync(resolve(dir, 'candidate-digests/digests.json'), JSON.stringify(file));
    }
    const output = resolve(dir, 'output');
    writeFileSync(output, '');
    const result = spawnSync('/bin/bash', ['-c', testStep('digests').run!], {
      env: {
        PATH: '/usr/bin:/bin',
        RUNNER_TEMP: dir,
        GITHUB_OUTPUT: output,
        FOUND: 'true',
        FINISHED: 'false',
        CONCLUSION: '',
        EXPIRED: 'false',
        REASON: 'r',
        TREE: tree,
        ...env,
      },
      encoding: 'utf8',
    });
    return { status: result.status, output: readFileSync(output, 'utf8') };
  }
  const digestsFile = { tree, web: digest('1'), full: digest('2'), exchange: digest('3') };

  it('tests the digests build handed over for this tree, and nothing when build ended without them', () => {
    expect(readDigests({}, digestsFile)).toEqual({
      status: 0,
      output: `tested=true\ntree=${tree}\nweb=${digest('1')}\nfull=${digest('2')}\nexchange=${digest('3')}\n`,
    });
    expect(readDigests({}, { ...digestsFile, tree: 'e'.repeat(40) }).status).toBe(1);
    expect(readDigests({}, { ...digestsFile, full: 'latest' }).status).toBe(1);
    expect(readDigests({ FOUND: 'false', FINISHED: 'true', CONCLUSION: 'success' })).toEqual({
      status: 0,
      output: 'tested=false\n',
    });
    // The wait ran out: a failure, never a pass.
    expect(readDigests({ FOUND: 'false', FINISHED: 'false' }).status).toBe(1);
  });

  /**
   * test does not depend on build, so "Re-run failed jobs" after a failed build re-runs test only if test failed too.
   * A test that passed with tested=false would be reused by the next attempt's required check, which could then
   * never pass. And a re-run of test alone past the artifact's retention must not pass as "nothing to test".
   */
  it('fails when build failed or its digests expired, so a re-run of the failed jobs re-runs test', () => {
    for (const conclusion of ['failure', 'cancelled', 'timed_out', 'unknown', ''])
      expect(readDigests({ FOUND: 'false', FINISHED: 'true', CONCLUSION: conclusion }), conclusion).toEqual({
        status: 1,
        output: '',
      });
    expect(readDigests({ FOUND: 'false', FINISHED: 'true', CONCLUSION: 'success', EXPIRED: 'true' })).toEqual({
      status: 1,
      output: '',
    });
    const wait = testStep('wait');
    expect(testStep('digests').env).toMatchObject({
      CONCLUSION: `\${{ steps.${wait.id}.outputs.conclusion }}`,
      EXPIRED: `\${{ steps.${wait.id}.outputs.expired }}`,
    });
  });

  it('shares one test definition: the smoke, the exchange check and the integration suite against the digests', () => {
    const action = YAML.parse(read('.github/actions/candidate-test/action.yml')) as {
      inputs: Record<string, { default?: string }>;
      runs: { using: string; steps: Step[] };
    };
    expect(action.runs.using).toBe('composite');
    expect(action.inputs['integration-shard']?.default).toBe('1/1');
    const steps = action.runs.steps;
    const at = (pred: (s: Step) => boolean) => steps.findIndex(pred);
    const deps = at((s) => s.uses === './.github/actions/setup-deps');
    const checks = at((s) => s.run === 'bash scripts/ci/candidate-tests.sh');
    expect(deps).toBeGreaterThan(0);
    expect(steps[deps]!.if).toBe("inputs.deps-ready != 'true'");
    expect(checks).toBeGreaterThan(deps);
    expect(steps[checks]!.env).toEqual({
      GIT_SHA: '${{ steps.refs.outputs.git_sha }}',
      WEB_DIGEST: '${{ inputs.web-digest }}',
      FULL_DIGEST: '${{ inputs.full-digest }}',
      WEB_REF: '${{ steps.refs.outputs.web }}',
      EXCHANGE_REF: '${{ steps.refs.outputs.exchange }}',
      INTEGRATION_SHARD: '${{ inputs.integration-shard }}',
    });
    const refs = (given: Record<string, string>) =>
      runner({}).run(steps[at((s) => s.id === 'refs')]!.run!, {
        TREE: tree,
        WEB_DIGEST: '',
        FULL_DIGEST: '',
        EXCHANGE_DIGEST: '',
        ...given,
      });
    const all = { WEB_DIGEST: digest('1'), FULL_DIGEST: digest('2'), EXCHANGE_DIGEST: digest('3') };
    expect(refs(all).output).toEqual([
      `git_sha=candidate-${tree}`,
      `web=ghcr.io/o/app@${digest('1')}`,
      `full=ghcr.io/o/app-full@${digest('2')}`,
      `exchange=ghcr.io/o/exchange@${digest('3')}`,
      'pull=true',
    ]);
    // A fork's images were never pushed: they are on this runner, under the candidate tag.
    expect(refs({}).output).toEqual([
      `git_sha=candidate-${tree}`,
      `web=ghcr.io/o/app:candidate-${tree}`,
      `full=ghcr.io/o/app-full:candidate-${tree}`,
      `exchange=ghcr.io/o/exchange:candidate-${tree}`,
      'pull=false',
    ]);
    for (const bad of [
      { ...all, FULL_DIGEST: '' },
      { ...all, WEB_DIGEST: 'latest' },
      { ...all, TREE: 'main' },
    ]) {
      const result = refs(bad);
      expect([result.status, result.output]).toEqual([1, []]);
    }
    // The database the smoke uses is started on the smoke's own port.
    expect(steps.some((s) => s.run?.startsWith('nohup bash scripts/ci/candidate-tests.sh prepare'))).toBe(true);
  });

  it('runs the required check without a checkout or repository code, as the only job here that posts statuses', () => {
    expect(final.needs).toEqual(['build', 'build-local', 'test']);
    expect(final.if).toBe('always()');
    expect(usesSteps(final).filter(Boolean)).toEqual([]);
    expect(runs(final)).not.toContain('${{');
    expect(runs(final)).not.toMatch(DEPENDENCY_CODE);
    expect(
      Object.entries(candidate.jobs)
        .filter(([, job]) => hasWrite(job.permissions, 'statuses'))
        .map(([id]) => id),
    ).toEqual(['candidate-image']);
    expect(
      Object.entries(candidate.jobs)
        .filter(([, job]) => hasWrite(job.permissions, 'packages'))
        .map(([id]) => id),
    ).toEqual(['prebuild', 'build', 'tree-tags']);
  });

  it('tags the tree only after the required check passed, in a job without a checkout or repository code', () => {
    expect(treeTags.needs).toEqual(['build', 'candidate-image']);
    expect(treeTags.if).toBe(
      "needs.candidate-image.result == 'success' && needs.build.outputs.candidate == 'true' && needs.build.outputs.push == 'true'",
    );
    expect(usesSteps(treeTags).filter(Boolean)).toEqual([]);
    expect(runs(treeTags)).not.toContain('${{');
    expect(runs(treeTags)).not.toMatch(DEPENDENCY_CODE);
    expect(runs(final)).not.toContain('imagetools');
  });

  it('tags the three tested digests with the tree, and nothing when one value is not what it should be', () => {
    const host = runner({ docker: FAKE_LOGIN });
    const given = {
      TREE: tree,
      WEB: digest('1'),
      FULL: digest('2'),
      EXCHANGE: digest('3'),
      GHCR_TOKEN: 'token-1',
      ACTOR: 'someone',
    };
    for (const bad of [{ TREE: 'main' }, { FULL: '' }, { EXCHANGE: `${digest('3')}; rm -rf /` }]) {
      const refused = host.run(runs(treeTags), { ...given, ...bad });
      expect([refused.status, refused.calls]).toEqual([1, []]);
    }
    const { status, calls } = host.run(runs(treeTags), given);
    expect(status).toBe(0);
    expect(calls).toEqual([
      'docker login ghcr.io -u someone --password-stdin',
      `docker buildx imagetools create --prefer-index=false -t ghcr.io/o/app:tree-${tree} ghcr.io/o/app@${digest('1')}`,
      `docker buildx imagetools create --prefer-index=false -t ghcr.io/o/app-full:tree-${tree} ghcr.io/o/app-full@${digest('2')}`,
      `docker buildx imagetools create --prefer-index=false -t ghcr.io/o/exchange:tree-${tree} ghcr.io/o/exchange@${digest('3')}`,
    ]);
    // The login does not outlive the step.
    expect(existsSync(host.file('tree-tag-docker-config'))).toBe(false);
  });

  it('posts one status per image, naming the tree and the tested digest, on the head commit', () => {
    const post = final.steps!.find((s) => s.name === 'Post the tested digests on the head commit')!;
    expect(post.if).toBe("needs.build.outputs.candidate == 'true' && needs.build.outputs.push == 'true'");
    expect(post.env).toMatchObject({
      HEAD_SHA: '${{ github.event.pull_request.head.sha }}',
      TREE: '${{ needs.build.outputs.tree }}',
      WEB: '${{ needs.build.outputs.web }}',
      FULL: '${{ needs.build.outputs.full }}',
      EXCHANGE: '${{ needs.build.outputs.exchange }}',
    });
    // The run attempt, which promotion uses to keep one attempt's set together.
    expect(post.env?.TARGET_URL).toBe(
      '${{ github.server_url }}/${{ github.repository }}/actions/runs/${{ github.run_id }}/attempts/${{ github.run_attempt }}',
    );
    expect(Object.values(CANDIDATE_CONTEXTS)).toEqual([
      'ci/candidate-web',
      'ci/candidate-full',
      'ci/candidate-exchange',
    ]);
    // 'tree <40> sha256:<64>' fits a commit status description (140 characters).
    expect(`tree ${tree} ${digest('1')}`.length).toBeLessThanOrEqual(140);
  });

  it('checks every value before posting any status', () => {
    const post = final.steps!.find((s) => s.name === 'Post the tested digests on the head commit')!.run!;
    const bin = mkdtempSync(resolve(tmpdir(), 'fake-gh-'));
    writeFileSync(
      resolve(bin, 'gh'),
      '#!/bin/sh\nprintf "%s|" "$@" >> "$(dirname "$0")/calls"; echo >> "$(dirname "$0")/calls"\n',
      { mode: 0o755 },
    );
    const calls = () =>
      existsSync(resolve(bin, 'calls')) ? readFileSync(resolve(bin, 'calls'), 'utf8').trim().split('\n') : [];
    const env = {
      PATH: `${bin}:/usr/bin:/bin`,
      GITHUB_REPOSITORY: 'o/r',
      GITHUB_STEP_SUMMARY: '/dev/null',
      TARGET_URL: 'u',
      HEAD_SHA: head,
      TREE: tree,
    };
    const good = { WEB: digest('1'), FULL: digest('2'), EXCHANGE: digest('3') };
    const run = (given: Record<string, string>) =>
      spawnSync('/bin/bash', ['-c', post], { env: { ...env, ...good, ...given }, encoding: 'utf8' }).status;
    const wrong: Record<string, string>[] = [
      { FULL: 'sha256:x; rm -rf /' },
      { EXCHANGE: '' },
      { HEAD_SHA: 'main' },
      { TREE: `${tree}0` },
    ];
    for (const bad of wrong) expect(run(bad), JSON.stringify(bad)).toBe(1);
    expect(calls()).toEqual([]);
    expect(run({})).toBe(0);
    expect(calls()).toEqual(
      (['web', 'full', 'exchange'] as const).map(
        (name, i) =>
          `api|repos/o/r/statuses/${head}|-f|state=success|-f|context=ci/candidate-${name}|-f|description=tree ${tree} ${digest(String(i + 1))}|-f|target_url=u|`,
      ),
    );
  });

  /** The required check's verdict, run with the needs' results and outputs. */
  function verdict(env: Record<string, string>) {
    const run = final.steps!.find((s) => s.name === 'Require the build and its tests')!.run!;
    const built = { TREE: tree, WEB: digest('1'), FULL: digest('2'), EXCHANGE: digest('3') };
    const tested = {
      TESTED: 'true',
      TESTED_TREE: tree,
      TESTED_WEB: digest('1'),
      TESTED_FULL: digest('2'),
      TESTED_EXCHANGE: digest('3'),
    };
    return spawnSync('/bin/bash', ['-c', run], {
      env: {
        PATH: '/usr/bin:/bin',
        BUILD_RESULT: 'success',
        TEST_RESULT: 'success',
        CANDIDATE: 'true',
        PUSH: 'true',
        ...built,
        ...tested,
        ...env,
      },
      encoding: 'utf8',
    }).status;
  }
  const none = { TESTED: '', TESTED_TREE: '', TESTED_WEB: '', TESTED_FULL: '', TESTED_EXCHANGE: '' };
  it.each([
    [{}, 0],
    [{ TEST_RESULT: 'failure' }, 1],
    [{ TEST_RESULT: 'cancelled' }, 1],
    [{ TEST_RESULT: 'skipped', ...none }, 1],
    // test passed, but not on what build pushed: never posts.
    [{ TESTED: 'false' }, 1],
    [{ TESTED_FULL: digest('9') }, 1],
    [{ TESTED_EXCHANGE: '' }, 1],
    [{ TESTED_TREE: 'e'.repeat(40) }, 1],
    [{ WEB: '', TESTED_WEB: '' }, 1],
    [{ BUILD_RESULT: 'failure', TEST_RESULT: 'skipped', ...none }, 1],
    [{ BUILD_RESULT: 'failure', TEST_RESULT: 'success', TESTED: 'false' }, 1],
    [{ BUILD_RESULT: 'cancelled', TEST_RESULT: 'skipped', CANDIDATE: '', PUSH: '' }, 1],
    [{ PUSH: 'false', TEST_RESULT: 'skipped', ...none }, 0],
    [{ PUSH: 'false', TEST_RESULT: 'success' }, 1],
    [{ CANDIDATE: 'false', TEST_RESULT: 'skipped', ...none }, 0],
    // test started beside build and found nothing to test.
    [{ CANDIDATE: 'false', TEST_RESULT: 'success', TESTED: 'false' }, 0],
    [{ CANDIDATE: 'false', TEST_RESULT: 'failure', TESTED: 'false' }, 1],
    [{ CANDIDATE: 'false', TEST_RESULT: 'success' }, 1],
    [{ CANDIDATE: 'false', PUSH: 'false', TEST_RESULT: 'skipped', ...none }, 0],
    [{ CANDIDATE: 'maybe', TEST_RESULT: 'skipped' }, 1],
  ])('the required check with %o exits %i', (env, status) => {
    expect(verdict(env)).toBe(status);
  });
});

describe('no pull_request job that runs dependency code can write packages or statuses', () => {
  const files = readdirSync(resolve(root, '.github/workflows')).filter((f) => f.endsWith('.yml'));
  const onPullRequest = (wf: Workflow) => {
    const on = wf.on as unknown;
    const keys = typeof on === 'string' ? [on] : Array.isArray(on) ? on : Object.keys((on ?? {}) as object);
    return keys.includes('pull_request') || keys.includes('pull_request_target');
  };
  const writers = files.flatMap((file) => {
    const wf = workflow(`.github/workflows/${file}`);
    if (!onPullRequest(wf)) return [];
    return Object.entries(wf.jobs)
      .filter(([, job]) => {
        const permissions = job.permissions ?? wf.permissions;
        // No permissions anywhere means the repository's default token, which may be write-all.
        return permissions === undefined || hasWrite(permissions, 'packages') || hasWrite(permissions, 'statuses');
      })
      .map(([id]) => `${file}:${id}`);
  });

  it('lists exactly the jobs that may', () => {
    expect(writers.sort()).toEqual([
      'candidate-image.yml:build',
      'candidate-image.yml:candidate-image',
      'candidate-image.yml:prebuild',
      'candidate-image.yml:tree-tags',
      'web-ci.yml:go-credit',
      'web-ci.yml:required-checks',
    ]);
  });

  // Dependency code in any job of the pull request can save entries in its cache scope, and a restore extracts a tar
  // that may write anywhere on the runner: a cache restored in a writer would run that code with the write token.
  it('restores or saves no Actions cache in those jobs', () => {
    for (const id of writers) {
      const [file, job] = id.split(':') as [string, string];
      const steps = workflow(`.github/workflows/${file}`).jobs[job]!.steps ?? [];
      expect(
        steps.filter((s) => s.uses?.startsWith('actions/cache')).map((s) => s.name ?? s.uses),
        id,
      ).toEqual([]);
      // A local action could restore one inside; the only one a writer uses runs on a fork, whose token is read-only.
      for (const step of steps.filter((s) => s.uses?.startsWith('./')))
        expect(step.if, `${id} ${step.uses}`).toContain("steps.classify.outputs.push == 'false'");
    }
  });

  // Dependabot opens its pull requests from branches of this repository, and GitHub honours a workflow's
  // `permissions` for them. A github-actions bump changes the SHA a job's `uses:` runs, so in a job holding any write
  // scope the new, unreviewed action code would run with that token before anyone reviews it. Such a job must not
  // run on a pull request Dependabot opened (keyed on its author, not github.actor, which a re-run changes).
  it('runs no action in a pull_request job with a write token on a pull request Dependabot opened', () => {
    const guard = "github.event.pull_request.user.login != 'dependabot[bot]'";
    const writing = (permissions: Job['permissions']) =>
      permissions === undefined ||
      permissions === 'write-all' ||
      (typeof permissions === 'object' && Object.values(permissions).includes('write'));
    const guarded: string[] = [];
    for (const file of files) {
      const wf = workflow(`.github/workflows/${file}`);
      if (!onPullRequest(wf)) continue;
      for (const [id, job] of Object.entries(wf.jobs)) {
        const actions = job.uses ? [job.uses] : usesSteps(job).filter(Boolean);
        if (!writing(job.permissions ?? wf.permissions) || actions.length === 0) continue;
        expect(job.if ?? '', `${file}:${id} runs ${actions.join(', ')} with a write token`).toContain(guard);
        guarded.push(`${file}:${id}`);
      }
    }
    expect(guarded.sort()).toEqual([
      'candidate-image.yml:build',
      'candidate-image.yml:prebuild',
      'senior-review.yml:senior-swe-review',
    ]);
  });

  // A freshly published release (a hijacked action tag, a malicious npm or Go patch) is not proposed the day it
  // appears: the cooldown gives the ecosystem time to notice and pull it first.
  it('holds every Dependabot ecosystem back for a cooldown', () => {
    const config = YAML.parse(read('.github/dependabot.yml')) as {
      updates: { 'package-ecosystem': string; cooldown?: { 'default-days'?: number } }[];
    };
    for (const update of config.updates)
      expect(update.cooldown?.['default-days'] ?? 0, update['package-ecosystem']).toBeGreaterThanOrEqual(7);
    expect(config.updates.map((u) => u['package-ecosystem'])).toContain('github-actions');
  });

  it('keeps web-ci’s required-checks free of checkouts, actions and installs', () => {
    const required = workflow('.github/workflows/web-ci.yml').jobs['required-checks']!;
    expect(required.permissions).toEqual({ contents: 'read', statuses: 'write' });
    expect(usesSteps(required).filter(Boolean)).toEqual([]);
    expect(runs(required)).not.toMatch(DEPENDENCY_CODE);
  });

  it('has web-ci vouch for the same tree, only after the verification and only for this repository', () => {
    const web = workflow('.github/workflows/web-ci.yml');
    const named = runner({ git: `[ "$*" = 'rev-parse HEAD^{tree}' ] && echo '${tree}'` });
    expect(named.run(web.jobs.changes!.steps!.find((s) => s.id === 'tree')!.run!).output).toEqual([`tree=${tree}`]);
    const required = web.jobs['required-checks']!;
    const vouch = required.steps!.find((s) => s.name === 'Vouch for the tested tree')!;
    expect(required.steps!.indexOf(vouch)).toBeGreaterThan(0);
    expect(vouch.if).toContain('success()');
    expect(vouch.if).toContain('github.event.pull_request.head.repo.full_name == github.repository');
    const env = { GITHUB_REPOSITORY: 'o/r', HEAD_SHA: head, TREE: tree, TARGET_URL: 'u' };
    expect(runner({ gh: '' }).run(vouch.run!, env).calls).toEqual([
      `gh api repos/o/r/statuses/${head} -f state=success -f context=${STATUS_CONTEXT} -f description=tree ${tree} -f target_url=u`,
    ]);
    // Without the status main builds the images itself, so a failed post does not fail the required check.
    const failed = runner({ gh: 'exit 1' }).run(vouch.run!, env);
    expect(failed.status).toBe(0);
    expect(failed.stdout).toContain(`::warning::Could not post ${STATUS_CONTEXT}`);
    expect(vouch.env?.HEAD_SHA).toBe('${{ github.event.pull_request.head.sha }}');
  });
});

describe('main ships promoted images through the same gate', () => {
  const deploy = workflow('.github/workflows/deploy.yml');
  const raw = read('.github/workflows/deploy.yml');
  const promotionStep = deploy.jobs.changes!.steps!.find((s) => s.id === 'promotion')!;

  it('decides in the changes job, with read-only permissions and main’s layer compression', () => {
    const changes = deploy.jobs.changes!;
    expect(changes.permissions).toEqual({
      actions: 'read',
      contents: 'read',
      packages: 'read',
      'pull-requests': 'read',
      statuses: 'read',
    });
    expect(promotionStep.run).toBe('node .github/scripts/promotion.mjs');
    expect(promotionStep.env?.IMAGE_COMPRESSION).toBe("${{ vars.DEPLOY_IMAGE_COMPRESSION || 'zstd' }}");
    expect(promotionStep.env?.IMAGE_COMPRESSION).toBe(
      deploy.jobs.build!.steps!.find((s) => s.id === 'images')!.env?.IMAGE_COMPRESSION,
    );
    expect(changes.outputs?.promoted).toBe("${{ steps.promotion.outputs.promoted == 'true' }}");
    for (const name of ['web', 'full', 'exchange'])
      expect(changes.outputs?.[`promoted_${name}`]).toBe(`\${{ steps.promotion.outputs.${name} }}`);
  });

  it('skips the pull request’s checks on main only when promoted, and leaves the full run to its own workflow', () => {
    expect(deploy.jobs.ci!.with!.checks).toContain("needs.changes.outputs.promoted != 'true'");
    expect(deploy.jobs.integration!.with!.frontend).toContain("needs.changes.outputs.promoted != 'true'");
    expect(deploy.jobs).not.toHaveProperty('ci-after-promotion');
    expect(raw).not.toMatch(/^\s+ci-after-promotion:/m);
  });

  it('asks the VPS to prefetch from changes the moment promotion says yes, and never fails there', () => {
    const steps = deploy.jobs.changes!.steps!;
    const index = steps.findIndex((s) => s.run === 'node .github/scripts/release-webhook.mjs prefetch');
    expect(index).toBe(steps.indexOf(promotionStep) + 1);
    const step = steps[index] as Step & { 'continue-on-error'?: boolean; 'timeout-minutes'?: number };
    expect(step.if).toBe("steps.promotion.outputs.promoted == 'true'");
    expect(step['continue-on-error']).toBe(true);
    expect(step['timeout-minutes']).toBeLessThanOrEqual(1);
    expect(step.env).toMatchObject({
      WEB_DIGEST: '${{ steps.promotion.outputs.web }}',
      FULL_DIGEST: '${{ steps.promotion.outputs.full }}',
      EXCHANGE_DIGEST: '${{ steps.promotion.outputs.exchange }}',
    });
    // changes holds the webhook secrets in that step only, and runs no dependency code or cache.
    expect(usesSteps(deploy.jobs.changes!).filter((u) => u && !u.startsWith('actions/checkout@'))).toEqual([]);
    expect(runs(deploy.jobs.changes!)).not.toMatch(DEPENDENCY_CODE);
    expect(steps.filter((s) => JSON.stringify(s).includes('secrets.')).map((s) => s.name)).toEqual([
      'Ask the VPS to prefetch the promoted images',
    ]);
  });

  it('keeps the build job’s prefetch for the unpromoted path, before the smoke', () => {
    const steps = deploy.jobs.build!.steps!;
    const prefetch = steps.findIndex((s) => s.run === 'node .github/scripts/release-webhook.mjs prefetch');
    expect(prefetch).toBeGreaterThan(steps.findIndex((s) => s.id === 'images'));
    expect(prefetch).toBeLessThan(steps.findIndex((s) => s.name === 'Smoke the published production images'));
    const step = steps[prefetch] as Step & { 'continue-on-error'?: boolean; 'timeout-minutes'?: number };
    expect(step['continue-on-error']).toBe(true);
    expect(step['timeout-minutes']).toBeLessThanOrEqual(2);
    expect(step.env?.WEB_DIGEST).toBe('${{ steps.images.outputs.web }}');
  });

  it('builds, syncs and gates only an unpromoted push; a promoted one skips the build entirely', () => {
    expect(deploy.jobs.build!.if).toContain("needs.changes.outputs.promoted != 'true'");
    expect(deploy.jobs['deploy-gate']!.if).toBe(
      "always() && github.ref == 'refs/heads/main' && needs.changes.outputs.promoted != 'true'",
    );
    expect(deploy.jobs.build!.steps!.some((s) => s.id === 'promote')).toBe(false);
    expect(runs(deploy.jobs.build!)).not.toContain('imagetools create');
    const retags = deploy.jobs['release-promoted']!.steps!.filter((s) =>
      /^\s*docker buildx imagetools create/m.test(s.run ?? ''),
    );
    expect(retags.map((s) => s.id)).toEqual(['promote']);
    // The full asset sync runs for a promoted push only when the CDN lacks a namespace's completion marker.
    expect(deploy.jobs.assets!.if).toBe(
      "github.ref == 'refs/heads/main' && needs.changes.outputs.candidate == 'true' && " +
        "(needs.changes.outputs.promoted != 'true' || needs.changes.outputs.assets_published != 'true')",
    );
    const probe = deploy.jobs.changes!.steps!.find((s) => s.id === 'assets')!;
    expect(probe.if).toBe("steps.promotion.outputs.promoted == 'true'");
    expect(probe.run).toBe('node .github/scripts/asset-markers.mjs probe');
    expect(probe.env).toEqual({
      CDN_BASE: '${{ vars.PROD_VITE_CDN_BASE_URL }}',
      STATIC_ASSET_VERSIONS: '${{ steps.promotion.outputs.static_asset_versions }}',
    });
    expect(deploy.jobs.changes!.outputs?.assets_published).toBe("${{ steps.assets.outputs.published == 'true' }}");
    expect(deploy.jobs.changes!.outputs?.static_asset_versions).toBe(
      '${{ steps.promotion.outputs.static_asset_versions }}',
    );
    expect(deploy.jobs.changes!.outputs?.pull_request).toBe('${{ steps.promotion.outputs.pull_request }}');
  });

  // A trigger whose answer was lost may still have started the release, so release-completion must read the host's
  // journal; one the listener refused started nothing, so nothing may wait 15 minutes for it. Both paths alike.
  it('counts a release as shipped when the host took it or may have, never when it refused it', () => {
    for (const name of ['deploy-gate', 'release-promoted']) {
      const job = deploy.jobs[name]!;
      expect(job.outputs?.shipped, name).toBe(
        "${{ steps.decide.outputs.state == 'ship' && (steps.trigger.outcome == 'success' || steps.trigger.outputs.delivery == 'unknown') }}",
      );
      const trigger = job.steps!.find((s) => s.run === 'node .github/scripts/release-webhook.mjs trigger')!;
      expect(trigger.id, name).toBe('trigger');
    }
  });

  describe('release-promoted', () => {
    const job = deploy.jobs['release-promoted']!;
    const steps = job.steps!;
    const at = (name: string) => steps.findIndex((s) => s.name === name || s.id === name);

    it('runs after changes, go-test and assets, for a promoted push on main only', () => {
      expect(job.needs).toEqual(['changes', 'go-test', 'assets']);
      expect(job.if).toBe("always() && github.ref == 'refs/heads/main' && needs.changes.outputs.promoted == 'true'");
      expect(job.permissions).toEqual({ contents: 'read', packages: 'write', actions: 'read', checks: 'read' });
      expect(job.outputs?.shipped).toBe(
        "${{ steps.decide.outputs.state == 'ship' && (steps.trigger.outcome == 'success' || steps.trigger.outputs.delivery == 'unknown') }}",
      );
      expect(job.outputs?.discord_msg_id).toBe('${{ steps.discord_out.outputs.id }}');
    });

    // It holds the deploy secrets and a packages: write token, so nothing in it may run a package or restore a cache.
    it('runs no dependency code, restores no cache and uses no local action', () => {
      expect(runs(job)).not.toMatch(DEPENDENCY_CODE);
      expect(
        usesSteps(job).filter((u) => u.startsWith('actions/cache') || u.startsWith('./') || u.includes('setup-deps')),
      ).toEqual([]);
      expect(
        usesSteps(job)
          .filter(Boolean)
          .map((u) => u.split('@')[0]),
      ).toEqual(['actions/checkout', 'actions/upload-artifact']);
      const checkout = steps[0]!;
      expect(checkout.uses).toMatch(/^actions\/checkout@/);
      expect(checkout.with).toMatchObject({
        'persist-credentials': false,
        filter: 'blob:none',
        'sparse-checkout': '.github/scripts',
      });
      for (const step of steps.filter((s) => s.run?.startsWith('node ')))
        expect(step.run, step.name).toMatch(
          /^node \.github\/scripts\/(release-webhook|asset-markers)\.mjs (trigger|recheck)$/,
        );
    });

    it('checks the variables, posts to Discord, checks the assets, triggers, then retags, in that order', () => {
      const order = [
        'decide',
        'Verify required deploy variables + secrets',
        'Discord — release started',
        'Check the promoted assets on the CDN',
        'trigger',
        'promote',
      ].map(at);
      expect(order.every((i) => i >= 0)).toBe(true);
      expect([...order].sort((a, b) => a - b)).toEqual(order);
      expect(steps[at('Discord — release started')]!.run).toContain('discord-notify.sh card');
      expect(steps[at('Check the promoted assets on the CDN')]!.if).toBe("needs.assets.result == 'skipped'");
      expect(steps[at('Check the promoted assets on the CDN')]!.run).toBe(
        'node .github/scripts/asset-markers.mjs recheck',
      );
      expect(steps[at('Check the promoted assets on the CDN')]!.env?.STATIC_ASSET_VERSIONS).toBe(
        '${{ needs.changes.outputs.static_asset_versions }}',
      );
      // Nothing after the gate step runs when the gate failed: no step between it and the trigger says always(),
      // except the one that only exports the Discord message id and the one that reports the failed gate.
      const gateFailed = 'Gate failed — CI or the assets blocked the deploy';
      for (const step of steps
        .slice(at('decide') + 1, at('trigger') + 1)
        .filter((s) => s.if && s.id !== 'discord_out' && s.name !== gateFailed))
        expect(step.if, step.name).not.toMatch(/always\(\)|failure\(\)|cancelled\(\)/);
      expect(steps[at('Export Discord message id')]!.if).toBe('always()');
      // The decision step fails on a blocked push (promotedGate below runs it), and only then this one reports.
      expect(steps[at(gateFailed)]!.if).toBe("failure() && steps.decide.outputs.state == 'fail'");
    });

    it('triggers the release with the promoted digests', () => {
      const trigger = steps[at('trigger')]!;
      expect(trigger.run).toBe('node .github/scripts/release-webhook.mjs trigger');
      expect(trigger.env).toMatchObject({
        WEB_DIGEST: '${{ needs.changes.outputs.promoted_web }}',
        FULL_DIGEST: '${{ needs.changes.outputs.promoted_full }}',
        EXCHANGE_DIGEST: '${{ needs.changes.outputs.promoted_exchange }}',
        COMMIT_SHA: '${{ github.sha }}',
        DISCORD_MSG_ID: '${{ steps.discord_out.outputs.id }}',
      });
      // The same handoff the gate makes for a built release.
      const gateTrigger = deploy.jobs['deploy-gate']!.steps!.find(
        (s) => s.run === 'node .github/scripts/release-webhook.mjs trigger',
      )!;
      expect(Object.keys(trigger.env!).sort()).toEqual(Object.keys(gateTrigger.env!).sort());
    });

    it('retags the digests promotion returned after the trigger, with retries, in a private Docker config', () => {
      const promote = steps[at('promote')]! as Step & { 'continue-on-error'?: boolean };
      expect(promote['continue-on-error']).toBe(true);
      // Also after a trigger whose answer was lost: the host may be deploying this commit.
      expect(promote.if).toBe("${{ !cancelled() && (success() || steps.trigger.outputs.delivery == 'unknown') }}");
      expect(promote.env).toMatchObject({
        WEB: '${{ needs.changes.outputs.promoted_web }}',
        FULL: '${{ needs.changes.outputs.promoted_full }}',
        EXCHANGE: '${{ needs.changes.outputs.promoted_exchange }}',
      });
      expect(steps[at('Retain candidate image digests')]!.if).toBe("steps.promote.outcome == 'success'");
    });

    describe('the retag', () => {
      const given = {
        GIT_SHA: sha,
        TREE: tree,
        WEB: digest('1'),
        FULL: digest('2'),
        EXCHANGE: digest('3'),
        GHCR_TOKEN: 'token-1',
        ACTOR: 'someone',
      };
      const tag = (image: string, d: string) =>
        `docker buildx imagetools create --prefer-index=false -t ${image}:${sha} -t ${image}:latest ${image}@${d}`;
      const login = 'docker login ghcr.io -u someone --password-stdin';
      /** The step against a registry that refuses the first `refusals` tags. */
      function retag(refusals: number, env: Record<string, string> = {}) {
        const host = runner({
          docker: `${FAKE_LOGIN}\n[ "$(grep -c imagetools "$RUNNER_TEMP/calls")" -gt ${refusals} ]`,
        });
        const result = host.run(steps[at('promote')]!.run!, { ...given, ...env });
        // The login does not outlive the step, however it ended.
        expect(existsSync(host.file('promote-docker-config'))).toBe(false);
        return { ...result, images: host.contents('release-images.json') };
      }

      it('tags each digest with the commit and latest, and keeps the digests', () => {
        const { status, calls, images, summary } = retag(0);
        expect(status).toBe(0);
        expect(calls).toEqual([
          login,
          tag('ghcr.io/o/app', digest('1')),
          tag('ghcr.io/o/app-full', digest('2')),
          tag('ghcr.io/o/exchange', digest('3')),
        ]);
        expect(JSON.parse(images)).toEqual({ web: digest('1'), full: digest('2'), exchange: digest('3') });
        expect(summary).toContain(`Promoted tree ${tree} to ${sha}`);
      });

      it('tries a tag three times, then fails without naming the digests as released', () => {
        const third = retag(2);
        expect(third.status).toBe(0);
        expect(third.calls.filter((call) => call === tag('ghcr.io/o/app', digest('1')))).toHaveLength(3);
        const never = retag(99);
        expect(never.status).toBe(1);
        expect(never.calls).toEqual([login, ...Array(3).fill(tag('ghcr.io/o/app', digest('1')))]);
        expect(never.images).toBe('');
      });

      it('does nothing with a digest that is not one', () => {
        const { status, calls } = retag(0, { EXCHANGE: 'latest' });
        expect([status, calls]).toEqual([1, []]);
      });
    });

    // A failed retag does not fail the run (dora-metrics and the asset syncs read its conclusion as the deploy's), but
    // a commit live without its :<sha> tag breaks deploy.sh's digest-less redeploy, so it is reported loudly.
    it('reports a failed retag as an error annotation, in the summary and on Discord, with the fix', () => {
      const report = steps[at('Report a failed retag')]!;
      expect(at('Report a failed retag')).toBe(at('promote') + 1);
      expect(report.if).toBe("${{ !cancelled() && steps.promote.outcome == 'failure' }}");
      const host = runner({});
      // Discord being down does not hide the other two.
      host.add('.github/scripts/discord-notify.sh', 'printf "%s\\n" "$@" > "$RUNNER_TEMP/discord"; exit 1\n');
      const env = { GIT_SHA: sha, WEB: digest('1'), FULL: digest('2'), EXCHANGE: digest('3') };
      const { status, stdout, summary } = host.run(report.run!, env);
      expect(status).toBe(0);
      for (const text of [stdout, summary]) {
        expect(text).toContain(`docker buildx imagetools create --prefer-index=false -t <image>:${sha}`);
        for (const image of ['app', 'app-full', 'exchange']) expect(text).toContain(`ghcr.io/o/${image}@sha256:`);
      }
      expect(stdout).toMatch(/^::error title=Promoted images not tagged::/);
      expect(stdout).toContain(`./deploy.sh production ${sha}`);
      expect(host.contents('discord')).toMatch(/^post\n/);
      expect(host.contents('discord')).toContain(`Commit ${sha.slice(0, 7)} — released by digest`);
    });

    it('is waited on by release-completion and followed by the cache maintenance, as the gate is', () => {
      const completion = deploy.jobs['release-completion']!;
      expect(completion.needs).toEqual(['changes', 'deploy-gate', 'release-promoted']);
      expect(completion.if).toContain(
        "(needs.deploy-gate.outputs.shipped == 'true' || needs.release-promoted.outputs.shipped == 'true')",
      );
      expect(completion.if).toContain("vars.DEPLOY_WAIT_FOR_RELEASE != 'false'");
      expect(completion.if).toMatch(/^!cancelled\(\)/);
      // Once the release ran, the merged pull request's pre-merge prefetch goes, also when main rebuilt its images.
      const drop = completion.steps!.find(
        (s) => s.run === 'node .github/scripts/release-webhook.mjs drop-prefetch',
      )! as Step & {
        'continue-on-error'?: boolean;
      };
      expect(completion.steps!.indexOf(drop)).toBe(completion.steps!.length - 1);
      // After the bake (the host refuses the drop while a deploy holds the lock), and on a run a newer push cancelled.
      expect(drop.if).toBe(
        "${{ always() && steps.wait.outcome != 'skipped' && needs.changes.outputs.pull_request != '' }}",
      );
      expect(drop['continue-on-error']).toBe(true);
      expect(drop.env?.PR_NUMBER).toBe('${{ needs.changes.outputs.pull_request }}');
      expect(runs(completion)).not.toMatch(DEPENDENCY_CODE);
      const maintenance = deploy.jobs['cache-maintenance']!;
      expect(maintenance.needs).toEqual(['build', 'release-promoted']);
      expect(maintenance.if).toContain(
        "(needs.build.result == 'success' || needs.release-promoted.result == 'success')",
      );
    });
  });
});

/** release-promoted's decision script, run with the needs' results. */
function promotedGate(env: Record<string, string>) {
  const run = workflow('.github/workflows/deploy.yml').jobs['release-promoted']!.steps!.find(
    (s) => s.id === 'decide',
  )!.run!;
  const result = spawnSync('/bin/bash', ['-c', run], {
    env: {
      PATH: '/usr/bin:/bin',
      GITHUB_OUTPUT: '/dev/null',
      CHANGES: 'success',
      GO: 'success',
      ASSETS: 'success',
      ASSETS_PUBLISHED: 'false',
      WEB: digest('1'),
      FULL: digest('2'),
      EXCHANGE: digest('3'),
      ...env,
    },
    encoding: 'utf8',
  });
  const state = /Gate state: (\w+)/.exec(result.stdout)?.[1];
  // The step itself fails exactly when the push is blocked: the Discord checklist's Images row follows it.
  expect(result.status, state).toBe(state === 'ship' ? 0 : 1);
  return state;
}

/** ci-checklist.sh `fields` against a run whose jobs are `jobs` (a fake gh answers the jobs API). */
function checklist(jobs: unknown[]) {
  const bin = mkdtempSync(resolve(tmpdir(), 'fake-gh-'));
  writeFileSync(resolve(bin, 'jobs.json'), JSON.stringify({ jobs }));
  writeFileSync(resolve(bin, 'gh'), `#!/bin/sh\ncat "${bin}/jobs.json"\n`, { mode: 0o755 });
  const result = spawnSync('/bin/bash', [resolve(root, '.github/scripts/ci-checklist.sh'), 'fields'], {
    env: { PATH: `${bin}:/usr/bin:/bin`, GITHUB_REPOSITORY: 'o/r', GITHUB_RUN_ID: '1' },
    encoding: 'utf8',
  });
  return JSON.parse(result.stdout) as { fields: Array<{ value: string }>; state: string };
}

describe('the Discord checklist on a promoted push', () => {
  const job = (name: string, conclusion: string, steps: Array<[string, string]> = []) => ({
    name,
    status: 'completed',
    conclusion,
    steps: steps.map(([step, c]) => ({ name: step, status: 'completed', conclusion: c })),
  });
  it.skipIf(spawnSync('jq', ['--version']).error !== undefined)(
    'shows the Images row red when release-promoted blocked the push',
    () => {
      const blocked = checklist([
        job('go-test / go-test', 'failure', [['build + test (bazel)', 'failure']]),
        job('release-promoted', 'failure', [['Decide whether this push ships', 'failure']]),
      ]);
      expect(blocked.fields[0]!.value).toContain('❌ Images promoted (tested on the pull request)');
      expect(blocked.state).toBe('failure');
      const shipped = checklist([
        job('go-test / go-test', 'success', [['build + test (bazel)', 'success']]),
        job('release-promoted', 'success', [['Decide whether this push ships', 'success']]),
      ]);
      expect(shipped.fields[0]!.value).toContain('✅ Images promoted (tested on the pull request)');
    },
  );
  // go-test is a reusable-workflow call (go-test.yml), so its check run is named "<caller> / <job>".
  it.skipIf(spawnSync('jq', ['--version']).error !== undefined)(
    'finds the Go tests under their reusable-workflow name',
    () => {
      const skipped = checklist([job('go-test / go-test', 'success', [['build + test (bazel)', 'skipped']])]);
      expect(skipped.fields[0]!.value).toContain('✅ Go tests (no changes)');
      const failed = checklist([job('go-test / go-test', 'failure', [['build + test (bazel)', 'failure']])]);
      expect(failed.fields[0]!.value).toContain('❌ Go tests');
    },
  );
});

describe('release-promoted’s gate', () => {
  it.each([
    [{}, 'ship'],
    [{ ASSETS: 'skipped', ASSETS_PUBLISHED: 'true' }, 'ship'],
    // Skipped without every marker on the CDN: nothing synced the assets.
    [{ ASSETS: 'skipped' }, 'fail'],
    [{ ASSETS: 'failure' }, 'fail'],
    [{ ASSETS: 'cancelled', ASSETS_PUBLISHED: 'true' }, 'fail'],
    [{ GO: 'failure' }, 'fail'],
    [{ GO: 'skipped' }, 'fail'],
    [{ CHANGES: 'failure' }, 'fail'],
    [{ EXCHANGE: '' }, 'fail'],
    [{ WEB: 'sha256:short' }, 'fail'],
    [{ FULL: `${digest('2')}; rm -rf /` }, 'fail'],
  ])('%o -> %s', (env, state) => {
    expect(promotedGate(env)).toBe(state);
  });
});

describe('go-test on a push that touches no Go', () => {
  const job = workflow('.github/workflows/go-test.yml').jobs['go-test']!;
  const steps = job.steps!;
  const changed = steps.find((s) => s.id === 'changed')!;
  const repo = mkdtempSync(resolve(tmpdir(), 'go-diff-'));
  const git = (...args: string[]) => spawnSync('git', ['-C', repo, ...args], { encoding: 'utf8' });
  git('init', '-q', '-b', 'main');
  git('config', 'user.email', 't@example.com');
  git('config', 'user.name', 't');
  mkdirSync(resolve(repo, 'go-services'));
  writeFileSync(resolve(repo, 'go-services/main.go'), 'package main\n');
  writeFileSync(resolve(repo, 'README.md'), 'a\n');
  git('add', '.');
  git('commit', '-qm', 'one');
  const base = git('rev-parse', 'HEAD').stdout.trim();
  /** The step's answer after a commit that changes `file`, with git fetch made a no-op (or a failure). */
  function answer(file: string | null, before: string, fetchFails = false) {
    if (file) {
      writeFileSync(resolve(repo, file), `${Math.random()}\n`);
      git('add', '.');
      git('commit', '-qm', 'two');
    }
    const bin = mkdtempSync(resolve(tmpdir(), 'fake-git-'));
    writeFileSync(
      resolve(bin, 'git'),
      `#!/bin/sh\nif [ "$1" = fetch ]; then exit ${fetchFails ? 1 : 0}; fi\nexec /usr/bin/git "$@"\n`,
      { mode: 0o755 },
    );
    const output = resolve(bin, 'out');
    writeFileSync(output, '');
    spawnSync('/bin/bash', ['-c', changed.run!], {
      cwd: repo,
      env: { PATH: `${bin}:${process.env.PATH}`, BEFORE: before, GITHUB_OUTPUT: output },
      encoding: 'utf8',
    });
    // The last answer wins, as in GITHUB_OUTPUT.
    return readFileSync(output, 'utf8').trim().split('\n').at(-1);
  }
  // The step runs the checked-out script, as the job's sparse checkout of .github/scripts has it.
  mkdirSync(resolve(repo, '.github/scripts'), { recursive: true });
  writeFileSync(resolve(repo, '.github/scripts/go-changes.mjs'), read('.github/scripts/go-changes.mjs'));
  git('add', '.');
  git('commit', '-qm', 'script');
  const head = () => git('rev-parse', 'HEAD').stdout.trim();

  it('answers go=false only when the diff from before shows no Go path', () => {
    expect(answer('README.md', head())).toBe('go=false');
    expect(answer('go-services/main.go', head())).toBe('go=true');
  });

  // Each is read by `bazelisk test //go-services/...`, or picks the Bazel that runs it.
  it.each([
    'bazel/defs.bzl',
    'BUILD.bazel',
    '.bazeliskrc',
    '.bazelversion',
    '.bazelrc',
    '.bazelignore',
    'MODULE.bazel',
    'scripts/preflight.sh',
  ])('runs the tests when a push changes %s', (file) => {
    mkdirSync(resolve(repo, posix.dirname(file)), { recursive: true });
    expect(answer(file, head())).toBe('go=true');
  });

  it.each([
    ['no before', ''],
    ['a new branch', '0'.repeat(40)],
    ['an unknown before', 'f'.repeat(40)],
  ])('runs the tests for %s', (_label, before) => {
    expect(answer(null, before)).toBe('go=true');
  });

  it('runs the tests when the fetch of before fails', () => {
    expect(answer(null, base, true)).toBe('go=true');
  });

  it('pins what counts as Go-relevant', () => {
    for (const path of [
      'go-services/x/main.go',
      'go-services/go.sum',
      'bazel/defs.bzl',
      'bazel/BUILD.bazel',
      'BUILD.bazel',
      'MODULE.bazel',
      'MODULE.bazel.lock',
      'WORKSPACE',
      'WORKSPACE.bzlmod',
      'REPO.bazel',
      '.bazelrc',
      '.bazelversion',
      '.bazeliskrc',
      '.bazelignore',
      'tools/bazel',
      'scripts/preflight.sh',
      '.github/workflows/go-test.yml',
      'public/BUILD',
      'some/where/rules.bzl',
    ])
      expect(goRelevant(path), path).toBe(true);
    // deploy.yml only calls go-test.yml: a push that edits its other jobs does not wait for Bazel.
    for (const path of [
      'README.md',
      'package.json',
      'pnpm-lock.yaml',
      'app/routes/index.tsx',
      'docs/bazel.md',
      'scripts/frontend-build.sh',
      'lib/bazelish.ts',
      '.github/workflows/deploy.yml',
    ])
      expect(goRelevant(path), path).toBe(false);
    expect(goAnswer(null)).toBe(true);
    expect(goAnswer([])).toBe(false);
    expect(changedPaths('')).toBeNull();
    expect(changedPaths('0'.repeat(40))).toBeNull();
    expect(
      changedPaths('a'.repeat(40), () => {
        throw new Error('bad object');
      }),
    ).toBeNull();
  });

  // A package outside the list is read only if something in it names it: keep every label inside the list.
  it('keeps every label the Go packages and their rules name inside what counts', () => {
    const files = (dir: string): string[] =>
      readdirSync(resolve(root, dir), { withFileTypes: true }).flatMap((e) =>
        e.isDirectory()
          ? files(`${dir}/${e.name}`)
          : /^(BUILD(\.bazel)?|.*\.bzl)$/.test(e.name)
            ? [`${dir}/${e.name}`]
            : [],
      );
    const sources = [...files('go-services'), ...files('bazel')];
    expect(sources).toContain('go-services/images/BUILD.bazel');
    for (const file of sources)
      for (const [, pkg] of read(file).matchAll(/"\/\/([^:"]*)[:"]/g)) {
        if (pkg === 'visibility') continue; // //visibility:public is Bazel's own, not a package
        const inside =
          pkg === 'go-services' || pkg === 'bazel' || pkg!.startsWith('go-services/') || pkg!.startsWith('bazel/');
        expect(inside && goRelevant(`${pkg}/BUILD.bazel`), `${file} names //${pkg}`).toBe(true);
      }
  });

  it('is defined in go-test.yml, which deploy.yml calls with the remote-cache secret', () => {
    const go = workflow('.github/workflows/go-test.yml');
    expect(go.on).toEqual({
      workflow_call: {
        inputs: { base: { type: 'string', required: false, default: '' } },
        secrets: { BAZEL_REMOTE_CACHE: { required: false } },
      },
    });
    expect(go.permissions).toEqual({ contents: 'read' });
    expect(Object.keys(go.jobs)).toEqual(['go-test']);
    const caller = workflow('.github/workflows/deploy.yml').jobs['go-test']! as Job & { secrets?: unknown };
    expect(caller.uses).toBe('./.github/workflows/go-test.yml');
    expect(caller.needs).toBeUndefined();
    expect(caller.if).toBeUndefined();
    expect(caller.permissions).toEqual({ contents: 'read', 'pull-requests': 'read', statuses: 'read' });
    expect(caller.secrets).toEqual({ BAZEL_REMOTE_CACHE: '${{ secrets.BAZEL_REMOTE_CACHE }}' });
    expect(changed.env).toEqual({
      BEFORE: '${{ inputs.base || github.event.before }}',
      GH_TOKEN: '${{ github.token }}',
    });
  });

  // The second checkout is what Bazel reads, the same set go-changes.mjs counts (root files, go-services/, bazel/,
  // tools/, any BUILD or .bzl file), and nothing of the web app's directories.
  it('checks out for Bazel only the files go-changes.mjs counts as Go-relevant', () => {
    const checkout = steps.filter((s) => s.uses?.startsWith('actions/checkout@'))[1]!;
    const sparse = String(checkout.with?.['sparse-checkout']).trim().split('\n');
    expect(checkout.with?.['sparse-checkout-cone-mode']).toBe(false);
    expect(sparse).toEqual(['/*', '!/*/', '/go-services/', '/bazel/', '/tools/', 'BUILD', 'BUILD.bazel', '*.bzl']);
    for (const path of [
      'go-services/cmd/status/main.go',
      'bazel/defs.bzl',
      'MODULE.bazel',
      '.bazelversion',
      'tools/bazel',
      'x/y/BUILD.bazel',
    ])
      expect(goRelevant(path), path).toBe(true);
    expect(steps.some((s) => s.run?.includes('./scripts/preflight.sh'))).toBe(false);
    expect(steps.find((s) => s.name === 'bootstrap bazelisk')!.run).toBe(
      'command -v bazelisk > /dev/null || npm install -g @bazel/bazelisk',
    );
  });

  it('skips the checkout, the cache and Bazel only on go=false, and the job still succeeds either way', () => {
    const after = steps.slice(steps.indexOf(changed) + 1);
    expect(after.length).toBeGreaterThanOrEqual(5);
    for (const step of after)
      expect(step.if, step.name ?? step.uses).toMatch(/^steps\.changed\.outputs\.go != 'false'/);
    expect(changed.run).toContain('--filter=blob:none');
    expect(steps[0]!.with).toMatchObject({ filter: 'blob:none', 'sparse-checkout': '.github/scripts' });
  });
});

describe('ci-after-promotion.yml runs the whole suite after a promoted push', () => {
  const after = workflow('.github/workflows/ci-after-promotion.yml');
  const deploy = workflow('.github/workflows/deploy.yml');

  it('runs once per commit on main and is never cancelled by a later push', () => {
    expect(after.on).toEqual({ push: { branches: ['main'] } });
    expect(after.concurrency).toEqual({ group: 'ci-after-promotion-${{ github.sha }}', 'cancel-in-progress': false });
    expect(after.permissions).toEqual({ contents: 'read' });
  });

  it('decides exactly as deploy’s changes job does', () => {
    const decide = after.jobs.decide!;
    const changes = deploy.jobs.changes!;
    expect(decide.permissions).toEqual(changes.permissions);
    expect(changes.permissions).toMatchObject({ actions: 'read' });
    // The longest wait the variable can ask for, plus the rest of the job, fits in both jobs' timeouts.
    expect(MAX_WAIT_SECONDS).toBeGreaterThanOrEqual(DEFAULT_WAIT_SECONDS);
    for (const job of [decide, changes])
      expect(job['timeout-minutes']! * 60).toBeGreaterThanOrEqual(MAX_WAIT_SECONDS + 300);
    expect(changes.steps!.find((s) => s.id === 'promotion')!.env?.PROMOTION_WAIT_SECONDS).toBe(
      '${{ vars.DEPLOY_PROMOTION_WAIT_SECONDS }}',
    );
    for (const id of ['classify', 'promotion']) {
      const mine = decide.steps!.find((s) => s.id === id)!;
      const theirs = changes.steps!.find((s) => s.id === id)!;
      expect(mine.env, id).toEqual(theirs.env);
      expect(mine.if, id).toEqual(theirs.if);
    }
    expect(decide.steps!.find((s) => s.id === 'promotion')!.run).toBe('node .github/scripts/promotion.mjs');
    const images = (YAML.parse(read('.github/workflows/ci-after-promotion.yml')) as { env: unknown }).env;
    expect(images).toEqual((YAML.parse(read('.github/workflows/deploy.yml')) as { env: unknown }).env);
    expect(decide.outputs?.promoted).toBe("${{ steps.promotion.outputs.promoted == 'true' }}");
  });

  it('calls every check, every unit test, unless promotion answered a certain no', () => {
    const checks = after.jobs.checks!;
    expect(checks.needs).toBe('decide');
    expect(checks.if).toBe("needs.decide.outputs.run_checks == 'true'");
    expect(after.jobs.decide!.outputs?.run_checks).toBe(
      "${{ steps.promotion.outcome != 'skipped' && (steps.promotion.outputs.promoted == 'true' || steps.promotion.outputs.certain != 'true') }}",
    );
    expect(checks.uses).toBe('./.github/workflows/ci-checks.yml');
    expect(checks.with).toEqual({ checks: true, 'test-scope': 'all', frontend: false });
    expect(checks.permissions).toEqual({ contents: 'read' });
  });
});

/** The deploy gate's decision script, run with the needs' results. */
function gate(env: Record<string, string>) {
  const steps = workflow('.github/workflows/deploy.yml').jobs['deploy-gate']!.steps!;
  const run = steps.find((s) => s.id === 'decide')!.run!;
  const result = spawnSync('/bin/bash', ['-c', run], {
    env: {
      PATH: '/usr/bin:/bin',
      GITHUB_OUTPUT: '/dev/null',
      CHANGES: 'success',
      CANDIDATE: 'true',
      PROMOTED: 'false',
      CI_RESULT: 'success',
      INTEGRATION: 'success',
      GO: 'success',
      BUILD: 'success',
      ASSETS: 'success',
      ...env,
    },
    encoding: 'utf8',
  });
  return /Gate state: (\w+)/.exec(result.stdout)?.[1];
}

describe('the deploy gate', () => {
  it.each([
    [{}, 'ship'],
    [{ PROMOTED: 'true' }, 'ship'],
    [{ PROMOTED: 'true', CI_RESULT: 'skipped', INTEGRATION: 'skipped' }, 'ship'],
    [{ CI_RESULT: 'skipped' }, 'fail'],
    [{ INTEGRATION: 'skipped' }, 'fail'],
    [{ PROMOTED: 'true', CI_RESULT: 'failure' }, 'fail'],
    [{ PROMOTED: 'true', BUILD: 'failure' }, 'fail'],
    [{ PROMOTED: 'true', ASSETS: 'failure' }, 'fail'],
    [{ PROMOTED: 'true', GO: 'failure' }, 'fail'],
    [{ CANDIDATE: 'false', BUILD: 'skipped', ASSETS: 'skipped' }, 'skip'],
    [{ CHANGES: 'failure' }, 'fail'],
  ])('%o -> %s', (env, state) => {
    expect(gate(env)).toBe(state);
  });
});

/**
 * candidate-smoke.sh's Postgres start, raced: the workflows start `prepare` in the background and the smoke run
 * starts Postgres itself when the container is not there yet, so both can reach `docker run` while the image pulls
 * (run 48194954715 failed this way when a node_modules cache hit made the steps in between take 19 s). A fake docker
 * plays the loser of that race.
 */
describe('the candidate smoke test’s database start', () => {
  /** `late`: the winner's container becomes inspectable only on the third try (run 48197479893 failed on that). */
  function startPostgres(behaviour: 'ok' | 'taken' | 'late' | 'broken') {
    const dir = mkdtempSync(resolve(tmpdir(), 'rmh-smoke-pg-'));
    writeFileSync(
      resolve(dir, 'docker'),
      `#!/bin/bash
case "$1:${behaviour}" in
  run:ok) echo 0123abcd ;;
  run:taken|run:late|run:broken) echo 'docker: Error response from daemon: Conflict. The container name "/x" is already in use.' >&2; exit 125 ;;
  inspect:taken) echo '[{}]' ;;
  inspect:late) n=$(cat "${dir}/n" 2>/dev/null || echo 0); echo $((n + 1)) > "${dir}/n"; [ "$n" -ge 2 ] ;;
  inspect:*) exit 1 ;;
esac
`,
      { mode: 0o755 },
    );
    return spawnSync('bash', [resolve(root, 'scripts/ci/candidate-smoke.sh'), 'prepare'], {
      env: {
        PATH: `${dir}:/usr/bin:/bin`,
        PG_CONTAINER_WAIT_SECONDS: '4',
        IMAGE_WEB: 'ghcr.io/o/app',
        IMAGE_FULL: 'ghcr.io/o/app-full',
        GIT_SHA: 'candidate-0123456789ab',
      },
      encoding: 'utf8',
    });
  }

  it('starts the container', () => {
    expect(startPostgres('ok').status).toBe(0);
  });

  it('takes the container a concurrent start created as the one wanted', () => {
    const result = startPostgres('taken');
    expect(result.status).toBe(0);
    expect(result.stderr).toBe('');
  });

  it('waits for the winner’s container to become inspectable', () => {
    const result = startPostgres('late');
    expect(result.status).toBe(0);
    expect(result.stderr).toBe('');
  });

  it('fails, showing docker’s error, when no container exists', () => {
    const result = startPostgres('broken');
    expect(result.status).not.toBe(0);
    expect(result.stderr).toContain('Conflict');
  });
});

/**
 * scripts/ci/candidate-tests.sh runs the smoke beside the integration suite: on its own database and ports, with
 * its own log, and fails when any of the three checks failed, after all three ran. Fake smoke and integration
 * scripts and a fake docker stand in for the images.
 */
describe('the candidate checks, side by side', () => {
  function runChecks(behaviour: { smoke?: number; integration?: number; exchange?: 'refuses' | 'starts' | 'crashes' }) {
    const dir = mkdtempSync(resolve(tmpdir(), 'rmh-candidate-tests-'));
    writeFileSync(
      resolve(dir, 'smoke.sh'),
      `echo "smoke ports $SMOKE_PG_PORT $SMOKE_PORT"; sleep 0.3; echo "smoke done" >> "${dir}/order"; exit ${behaviour.smoke ?? 0}\n`,
    );
    writeFileSync(
      resolve(dir, 'integration.sh'),
      `echo "integration ran"; echo "integration done" >> "${dir}/order"; exit ${behaviour.integration ?? 0}\n`,
    );
    const refusal =
      behaviour.exchange === 'starts'
        ? 'echo listening; exit 0'
        : behaviour.exchange === 'crashes'
          ? 'echo "error while loading shared libraries" >&2; exit 127'
          : "echo 'error: RMX_INTERNAL_SECRET is required' >&2; exit 1";
    writeFileSync(
      resolve(dir, 'docker'),
      `#!/bin/bash\ncase "$1" in run) ${refusal} ;; image) echo 'exchange image: 1MB' ;; esac\n`,
      { mode: 0o755 },
    );
    const result = spawnSync('bash', [resolve(root, 'scripts/ci/candidate-tests.sh')], {
      env: {
        PATH: `${dir}:/usr/bin:/bin`,
        RUNNER_TEMP: dir,
        CANDIDATE_SMOKE_SCRIPT: resolve(dir, 'smoke.sh'),
        CANDIDATE_INTEGRATION_SCRIPT: resolve(dir, 'integration.sh'),
        IMAGE_EXCHANGE: 'ghcr.io/o/exchange',
        WEB_REF: 'ghcr.io/o/app@x',
        EXCHANGE_REF: 'ghcr.io/o/exchange@x',
      },
      encoding: 'utf8',
    });
    return { ...result, order: readFileSync(resolve(dir, 'order'), 'utf8').trim().split('\n'), dir };
  }

  it('runs the smoke on its own ports while the suite runs, and prints each check’s log and verdict', () => {
    const result = runChecks({});
    expect(result.status).toBe(0);
    // The suite (fast here) finished while the smoke was still going: they ran at once.
    expect(result.order).toEqual(['integration done', 'smoke done']);
    expect(result.stdout).toContain('::group::smoke log');
    expect(result.stdout).toContain('smoke ports 5433 7006');
    expect(result.stdout).toContain('rmx-server refused to start without RMX_INTERNAL_SECRET');
    expect(result.stdout).toMatch(/ok {6}production smoke[\s\S]*ok {6}exchange refuses[\s\S]*ok {6}integration suite/);
    expect(readFileSync(resolve(result.dir, 'candidate-tests/smoke.log'), 'utf8')).toContain('smoke ports 5433 7006');
  });

  it.each([
    [{ smoke: 3 }, 'smoke'],
    [{ integration: 1 }, 'integration'],
    [{ exchange: 'starts' as const }, 'exchange'],
    // Ending without the message is not the refusal.
    [{ exchange: 'crashes' as const }, 'exchange'],
  ])('fails when %o, after every check ran', (behaviour, failed) => {
    const result = runChecks(behaviour);
    expect(result.status).not.toBe(0);
    expect(result.order).toContain('smoke done');
    expect(result.order).toContain('integration done');
    expect(result.stdout).toContain(`::error::candidate ${failed} check failed`);
  });

  it('starts the smoke’s database on 5433, beside the suite’s 5432', () => {
    const dir = mkdtempSync(resolve(tmpdir(), 'rmh-candidate-pg-'));
    writeFileSync(resolve(dir, 'docker'), `#!/bin/bash\necho "$@" >> "${dir}/calls"; echo 0123abcd\n`, { mode: 0o755 });
    const result = spawnSync('bash', [resolve(root, 'scripts/ci/candidate-tests.sh'), 'prepare'], {
      env: {
        PATH: `${dir}:/usr/bin:/bin`,
        IMAGE_WEB: 'ghcr.io/o/app',
        IMAGE_FULL: 'ghcr.io/o/app-full',
        GIT_SHA: 'candidate-0123456789ab',
      },
      encoding: 'utf8',
    });
    expect(result.status).toBe(0);
    expect(readFileSync(resolve(dir, 'calls'), 'utf8')).toContain('-p 127.0.0.1:5433:5432');
  });

  it.each([
    ['its default ports', {}, 5432, 7005],
    ['the ports it is given', { SMOKE_PG_PORT: '5433', SMOKE_PORT: '7006' }, 5433, 7006],
  ])('runs the smoke on %s', (_, env, pg, web) => {
    // The database's container exists once it was started.
    const docker = '[ "$1" != inspect ] || grep -q -- "^docker run -d --name $2 " "$RUNNER_TEMP/calls"';
    const host = runner({ docker, curl: '' });
    host.add('deploy/smoke-test.sh', 'echo "smoked $BASE_URL"\n');
    const result = host.run(`bash ${resolve(root, 'scripts/ci/candidate-smoke.sh')}`, { GIT_SHA: 'c1', ...env });
    expect(result.status, result.stderr).toBe(0);
    expect(result.stdout).toContain(`smoked http://127.0.0.1:${web}`);
    expect(result.calls.find((call) => call.startsWith('docker run -d --name candidate-c1-pg '))).toContain(
      ` -p 127.0.0.1:${pg}:5432 `,
    );
    const app = result.calls.find((call) => call.startsWith('docker run -d --name candidate-c1 '));
    expect(app).toContain(`@127.0.0.1:${pg}/rmh `);
    expect(app).toContain(` PORT=${web} `);
  });

  it('keeps deploy.yml’s smoke of main’s images on the default ports', () => {
    const deploy = Object.values(workflow('.github/workflows/deploy.yml').jobs).flatMap((job) => job.steps ?? []);
    const smokes = deploy.filter((s) => s.run?.includes('candidate-smoke.sh'));
    expect(smokes.length).toBeGreaterThan(0);
    for (const step of smokes) expect(step.env?.SMOKE_PG_PORT ?? step.env?.SMOKE_PORT).toBeUndefined();
  });
});

/**
 * scripts/ci/integration-against-image.sh prepare migrates the suite's database with main's image while build builds,
 * so the candidate applies only its own migrations. It may do so only when main's migrations are all this checkout's,
 * byte for byte, and the run must fall back to a fresh database whenever the prepare did not finish cleanly. A fake
 * docker, curl and pnpm stand in for the images, Postgres and the suite.
 */
describe('the integration database migrated ahead with main’s image', () => {
  const script = resolve(root, 'scripts/ci/integration-against-image.sh');
  const sum = (text: string) => createHash('sha256').update(text).digest('hex');
  const local = { 'a/migration.sql': 'create table a();\n', 'b/migration.sql': 'create table b();\n' };

  function setup(image: Record<string, string>) {
    const dir = mkdtempSync(resolve(tmpdir(), 'rmh-integration-prepare-'));
    for (const [name, text] of Object.entries(local)) {
      mkdirSync(resolve(dir, 'migrations', posix.dirname(name)), { recursive: true });
      writeFileSync(resolve(dir, 'migrations', name), text);
    }
    writeFileSync(
      resolve(dir, 'image-sums'),
      Object.entries(image)
        .sort(([a], [b]) => (a < b ? -1 : 1))
        .map(([name, text]) => `${sum(text)}  ./${name}\n`)
        .join(''),
    );
    writeFileSync(
      resolve(dir, 'docker'),
      [
        '#!/bin/bash',
        `echo "$*" >> "${dir}/calls"`,
        // A prepare stopped while its database's docker run waits on the pgvector pull, and that run creating the
        // container first, as candidate-smoke.sh's start_postgres has also met.
        'if [[ "$*" == "run -d --name integration-pg "* ]]; then',
        `  if [ -n "$FAKE_PG_HANG" ]; then echo $$ > "${dir}/hung-docker.tmp"; mv "${dir}/hung-docker.tmp" "${dir}/hung-docker"; exec sleep 30; fi`,
        `  if [ -n "$FAKE_PG_FAIL_ONCE" ] && [ ! -e "${dir}/failed-once" ]; then touch "${dir}/failed-once"; echo "Conflict. The container name is already in use" >&2; exit 1; fi`,
        'fi',
        'case "$1" in',
        `  run) if [[ "$*" == *sha256sum* ]]; then cat "${dir}/image-sums"; elif [[ "$*" != *"migrate deploy"* ]]; then echo 0123abcd; fi ;;`,
        '  inspect) echo true ;;',
        'esac',
        '',
      ].join('\n'),
      { mode: 0o755 },
    );
    writeFileSync(
      resolve(dir, 'curl'),
      '#!/bin/bash\n[[ "$*" != *"-D -"* ]] || echo "server-timing: rust, total;dur=1"\nexit 0\n',
      { mode: 0o755 },
    );
    writeFileSync(
      resolve(dir, 'pnpm'),
      `#!/bin/bash\necho "suite ran $*\${RUST_API_PART:+ part $RUST_API_PART}" >> "${dir}/calls"\n`,
      {
        mode: 0o755,
      },
    );
    const baseEnv = {
      PATH: `${dir}:/usr/bin:/bin`,
      RUNNER_TEMP: dir,
      INTEGRATION_STATE_DIR: dir,
      MIGRATIONS_DIR: resolve(dir, 'migrations'),
    };
    const run = (args: string[], env: Record<string, string> = {}, entry = script) => {
      const result = spawnSync('bash', [entry, ...args], { env: { ...baseEnv, ...env }, encoding: 'utf8' });
      const calls = existsSync(resolve(dir, 'calls'))
        ? readFileSync(resolve(dir, 'calls'), 'utf8').trim().split('\n')
        : [];
      writeFileSync(resolve(dir, 'calls'), '');
      const state = existsSync(resolve(dir, 'integration-pg.state'))
        ? readFileSync(resolve(dir, 'integration-pg.state'), 'utf8').trim()
        : null;
      return { ...result, calls, state };
    };
    return { dir, run, baseEnv };
  }
  const main = 'ghcr.io/o/app:latest';
  const candidate = { WEB_REF: 'ghcr.io/o/app@sha256:c' };
  const startsPostgres = (calls: string[]) => calls.some((call) => call.startsWith('run -d --name integration-pg '));
  const migratesWith = (calls: string[], ref: string) =>
    calls.some((call) => call.startsWith('run --rm') && call.includes(`${ref} scripts/db/migrate.mjs`));

  it('migrates with main’s image when its migrations are a subset of the checkout’s, and the run reuses that database', () => {
    const { run } = setup({ 'a/migration.sql': local['a/migration.sql'] });
    const prepared = run(['prepare', main]);
    expect(prepared.status).toBe(0);
    expect(startsPostgres(prepared.calls)).toBe(true);
    expect(migratesWith(prepared.calls, main)).toBe(true);
    expect(prepared.state).toBe(`migrated with ${main}`);

    const tested = run([], candidate);
    expect(tested.status).toBe(0);
    expect(tested.stdout).toContain(`prepared database: migrated with ${main}`);
    expect(startsPostgres(tested.calls)).toBe(false);
    // The candidate still runs its own migrate deploy (the rest of its migrations), then the suite; the database is
    // removed only once the suite is done.
    expect(migratesWith(tested.calls, candidate.WEB_REF)).toBe(true);
    const suite = tested.calls.findIndex((call) => call.startsWith('suite ran'));
    expect(suite).toBeGreaterThan(0);
    expect(tested.calls.indexOf('rm -f integration-web integration-pg integration-prepare-migrate')).toBeGreaterThan(
      suite,
    );
    // Nothing is left for a later run.
    expect(tested.state).toBeNull();
  });

  it.each([
    ['has a migration the checkout does not', { ...local, 'c/migration.sql': 'create table c();\n' }],
    ['has an old migration the pull request edited', { ...local, 'a/migration.sql': 'create table a(id int);\n' }],
  ])('leaves the database empty when main’s image %s, and the candidate migrates it from scratch', (_, image) => {
    const { run } = setup(image);
    const prepared = run(['prepare', main]);
    expect(prepared.status).toBe(0);
    expect(migratesWith(prepared.calls, main)).toBe(false);
    expect(prepared.state).toMatch(/^empty/);
    const tested = run([], candidate);
    expect(tested.status).toBe(0);
    expect(startsPostgres(tested.calls)).toBe(false);
    expect(migratesWith(tested.calls, candidate.WEB_REF)).toBe(true);
  });

  it.each([
    ['without a prepare', null],
    ['after a failed prepare', 'failed (exit 1)'],
    ['after a prepare that is still running', 'running'],
  ])('starts a fresh database %s', (_, state) => {
    const { dir, run } = setup(local);
    if (state) writeFileSync(resolve(dir, 'integration-pg.state'), `${state}\n`);
    const tested = run([], { ...candidate, PREPARE_WAIT_SECONDS: '1' });
    expect(tested.status).toBe(0);
    expect(tested.calls).toContain('rm -f integration-web integration-pg integration-prepare-migrate');
    expect(startsPostgres(tested.calls)).toBe(true);
    expect(migratesWith(tested.calls, candidate.WEB_REF)).toBe(true);
  });

  /** A bash killed while it waits on a foreground command leaves that command running, and its EXIT trap never runs. */
  it('stops a prepare still running together with the docker run it was waiting on', async () => {
    const { dir, run, baseEnv } = setup(local);
    const prepare = spawn('bash', [script, 'prepare', main], {
      env: { ...baseEnv, FAKE_PG_HANG: '1' },
      stdio: 'ignore',
    });
    const exited = new Promise<NodeJS.Signals | null>((done) => prepare.on('exit', (_code, signal) => done(signal)));
    const pause = () => new Promise((done) => setTimeout(done, 50));
    const hung = resolve(dir, 'hung-docker');
    for (let i = 0; i < 200 && !existsSync(hung); i++) await pause();
    const docker = Number(readFileSync(hung, 'utf8'));
    expect(docker).toBeGreaterThan(0);
    // A zombie still answers kill(pid, 0): read its state instead.
    const alive = (pid: number) =>
      existsSync(`/proc/${pid}`) && !/^\d+ \(.*\) Z/.test(readFileSync(`/proc/${pid}/stat`, 'utf8'));
    expect(alive(docker)).toBe(true);

    try {
      const tested = run([], { ...candidate, PREPARE_WAIT_SECONDS: '1' });
      expect(tested.status).toBe(0);
      expect(tested.stdout).toContain('prepared database: running');
      expect(await exited).toBe('SIGTERM');
      for (let i = 0; i < 40 && alive(docker); i++) await pause();
      expect(alive(docker)).toBe(false);
      expect(startsPostgres(tested.calls)).toBe(true);
      expect(tested.state).toBeNull();
    } finally {
      // Nothing outlives a failure here either.
      prepare.kill();
      if (alive(docker)) process.kill(docker);
    }
  });

  it('creates the database once more when another docker run took its name first', () => {
    const { run } = setup(local);
    const tested = run([], { ...candidate, FAKE_PG_FAIL_ONCE: '1' });
    expect(tested.status).toBe(0);
    const creates = tested.calls.flatMap((call, i) => (call.startsWith('run -d --name integration-pg ') ? [i] : []));
    expect(creates).toHaveLength(2);
    expect(tested.calls.slice(creates[0], creates[1])).toContain('rm -f integration-pg');
    expect(migratesWith(tested.calls, candidate.WEB_REF)).toBe(true);
  });

  // Each shard compares its own quarter of the run's twelfth, so the shards finish together.
  it('runs only its share of the suite, and no smoke, on a shard after the first', () => {
    const { run } = setup(local);
    const env = {
      ...candidate,
      IMAGE_EXCHANGE: 'ghcr.io/o/exchange',
      EXCHANGE_REF: 'ghcr.io/o/exchange@x',
      INTEGRATION_SHARD: '2/4',
      GITHUB_RUN_NUMBER: '17',
    };
    const tested = run([], env, resolve(root, 'scripts/ci/candidate-tests.sh'));
    expect(tested.status, tested.stderr).toBe(0);
    expect(tested.calls.filter((call) => call.startsWith('suite ran'))).toEqual([
      'suite ran test:integration --shard=2/4',
      'suite ran test:integration testing/integration/rust-api.test.ts part 22/48',
    ]);
    expect(tested.calls.some((call) => call.includes('ghcr.io/o/exchange'))).toBe(false);
    expect(tested.stdout).toContain('skipped production smoke and exchange check');
  });

  it('is started by the test job while build builds, with main’s web image', () => {
    const ready = workflow('.github/workflows/candidate-image.yml').jobs.test!.steps!.find(
      (s) => s.name === "Get the smoke test's database and main's images ready",
    )!;
    expect(ready.run).toContain('nohup bash scripts/ci/integration-against-image.sh prepare "${IMAGE_WEB}:latest"');
  });
});
