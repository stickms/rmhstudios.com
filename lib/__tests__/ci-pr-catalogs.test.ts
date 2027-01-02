import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import YAML from 'yaml';
import {
  INPUTS,
  apply,
  artifactName,
  contentHash,
  due,
  fetchMerged,
  isLive,
  pickArtifact,
  seal,
} from '@/scripts/ci/pr-catalogs.mjs';

/** A pull request's translations, carried into its images and, after the merge, into i18n/catalogs. */
const root = resolve(__dirname, '../..');
const BASE = 'a'.repeat(40);
const dirs: string[] = [];
afterEach(() => dirs.splice(0).forEach((dir) => rmSync(dir, { recursive: true, force: true })));
const temp = () => {
  const dir = mkdtempSync(join(tmpdir(), 'pr-catalogs-'));
  dirs.push(dir);
  return dir;
};
const put = (dir: string, files: Record<string, string>) => {
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(join(dir, path, '..'), { recursive: true });
    writeFileSync(join(dir, path), text);
  }
  return dir;
};
const catalogs = (fr: string, extra: Record<string, string> = {}) =>
  put(temp(), {
    '.catalogs-commit': `${BASE}\n`,
    'en/common.json': '{"a":"Hello"}',
    'fr/common.json': fr,
    'fr/.sources.common.json': '{}',
    ...extra,
  });
/** The set a pull request hands over: French translated. */
const sealed = (checked = true) => {
  const out = join(temp(), 'set');
  seal({ locales: catalogs('{"a":"Bonjour"}'), out, checked });
  return out;
};

describe('applying a pull request’s translations', () => {
  it('replaces the catalogs, records included, and keeps the commit they were made on', () => {
    const locales = catalogs('{}', { 'de/common.json': '{}' });
    expect(apply({ locales, from: sealed(), sameCatalogs: true })).toMatchObject({ applied: true });
    expect(readFileSync(join(locales, 'fr/common.json'), 'utf8')).toBe('{"a":"Bonjour"}');
    expect(readFileSync(join(locales, 'fr/.sources.common.json'), 'utf8')).toBe('{}');
    expect(readFileSync(join(locales, '.catalogs-commit'), 'utf8').trim()).toBe(BASE);
    expect(() => readFileSync(join(locales, 'de/common.json'))).toThrow();
    expect(contentHash(locales)).toBe(contentHash(catalogs('{"a":"Bonjour"}')));
  });

  it.each<[string, () => string, (locales: string) => void]>([
    ['the tests failed on', () => sealed(false), () => {}],
    ['were made from other English', () => sealed(), (l) => writeFileSync(join(l, 'en/common.json'), '{"a":"Hi"}')],
    ['start from other catalogs', () => sealed(), (l) => writeFileSync(join(l, '.catalogs-commit'), 'b'.repeat(40))],
    ['hold something else than catalogs', () => put(sealed(), { 'locales/fr/x.ts': 'run()' }), () => {}],
    ['hold English', () => put(sealed(), { 'locales/en/common.json': '{}' }), () => {}],
    ['hold broken JSON', () => put(sealed(), { 'locales/fr/x.json': '{' }), () => {}],
    [
      'hold a link',
      () => {
        const s = sealed();
        symlinkSync('/etc/passwd', join(s, 'locales/fr/x.json'));
        return s;
      },
      () => {},
    ],
    ['are not there', () => temp(), () => {}],
  ])('leaves everything alone when they %s', (_why, from, change) => {
    const locales = catalogs('{}');
    change(locales);
    expect(apply({ locales, from: from(), sameCatalogs: true }).applied).toBe(false);
    expect(readFileSync(join(locales, 'fr/common.json'), 'utf8')).toBe('{}');
  });
});

describe('finding a pull request’s translations', () => {
  const artifact = (over = {}) => ({
    ...{ id: 1, name: artifactName(7), expired: false, created_at: '2027-01-02T00:00:00Z' },
    workflow_run: { repository_id: 1, head_repository_id: 1 },
    ...over,
  });

  it('takes the newest of this repository’s own runs, never a fork’s', () => {
    const fork = artifact({
      id: 9,
      created_at: '2027-01-03T00:00:00Z',
      workflow_run: { repository_id: 1, head_repository_id: 2 },
    });
    const newer = artifact({ id: 2, created_at: '2027-01-02T01:00:00Z' });
    expect(pickArtifact([artifact(), fork, newer], artifactName(7))!.id).toBe(2);
    expect(pickArtifact([fork, artifact({ expired: true }), artifact({ name: 'x' })], artifactName(7))).toBeNull();
  });

  it('asks about merged pull requests only, newest first, and goes on past one that fails', async () => {
    const zip = join(temp(), 'set.zip');
    execFileSync('zip', ['-qr', zip, '.'], { cwd: sealed() });
    const pulls = [
      { number: 1, merged_at: '2027-01-01T00:00:00Z' },
      { number: 2, merged_at: null },
      { number: 3, merged_at: '2027-01-02T00:00:00Z' },
      { number: 4, merged_at: '2027-01-03T00:00:00Z' },
    ];
    const asked: string[] = [];
    const fetchImpl = (async (url: string) => {
      asked.push(url);
      if (url.includes('/pulls?')) return Response.json(pulls);
      if (url.endsWith('/zip')) return new Response(new Uint8Array(readFileSync(zip)));
      const pull = Number(/name=pr-catalogs-(\d+)/.exec(url)![1]);
      if (pull === 4) return new Response('', { status: 500 });
      return Response.json({ artifacts: [artifact({ name: artifactName(pull) })] });
    }) as unknown as typeof fetch;
    const out = temp();
    const found = await fetchMerged({ out }, { GITHUB_REPOSITORY: 'o/r', GH_TOKEN: 't' }, fetchImpl, () => {});
    expect(found).toEqual([join(out, '3/locales'), join(out, '1/locales')]);
    expect(readFileSync(join(found[0]!, 'fr/common.json'), 'utf8')).toBe('{"a":"Bonjour"}');
    expect(asked.some((url) => url.includes('pr-catalogs-2&'))).toBe(false);
  });
});

it('calls the site up to date only when its image holds exactly these catalogs', async () => {
  const locales = catalogs('{"a":"Bonjour"}');
  const ask = (catalogsContent?: string, digest: string | null = 'sha256:x') =>
    isLive({ locales }, { IMAGE_WEB: 'ghcr.io/o/app' }, {
      readTag: async () => digest,
      readImage: async () => ({ catalogsContent }),
    } as never);
  expect(await ask(contentHash(locales))).toBe(true);
  expect(await ask(contentHash(catalogs('{}')))).toBe(false);
  expect(await ask(undefined)).toBe(false);
  expect(await ask(contentHash(locales), null)).toBe(false);
});

it('is due when the strings or their rules changed, and answers the fallback for a base it cannot read', () => {
  const repo = put(temp(), { 'locales/en/common.json': '{}', 'app/x.ts': '' });
  const git = (...args: string[]) =>
    execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.com', ...args], {
      cwd: repo,
      encoding: 'utf8',
    }).trim();
  const commit = () => (git('add', '.'), git('commit', '-qm', 'x'), git('rev-parse', 'HEAD'));
  git('init', '-q');
  const first = commit();
  put(repo, { 'app/x.ts': 'x' });
  const second = commit();
  expect(due(first, true, repo)).toBe(false);
  put(repo, { 'locales/en/common.json': '{"a":"b"}' });
  commit();
  expect(due(second, false, repo)).toBe(true);
  for (const fallback of [true, false]) expect(due('refs/none', fallback, repo)).toBe(fallback);
});

describe('the workflows that carry them', () => {
  type Step = { name?: string; id?: string; if?: string; run?: string; uses?: string; env?: Record<string, string>; with?: Record<string, string> }; // prettier-ignore
  type Job = { if?: string; needs?: unknown; permissions?: unknown; 'continue-on-error'?: boolean; steps: Step[] };
  const jobs = (file: string) =>
    (YAML.parse(readFileSync(resolve(root, '.github/workflows', file), 'utf8')) as { jobs: Record<string, Job> }).jobs;
  const candidate = jobs('candidate-image.yml');
  const named = (job: Job, name: string) => job.steps.find((s) => s.name === name)!;

  it('reads every path that decides what is due', () => {
    for (const path of INPUTS)
      expect(() => execFileSync('git', ['ls-files', '--error-unmatch', path], { cwd: root })).not.toThrow();
  });

  it('translates only a person’s same-repository pull request, with a token that only reads', () => {
    const { translate } = candidate;
    expect(translate!.if).toBe(
      "needs.seed.outputs.english == 'true' && github.event.pull_request.head.repo.full_name == github.repository && github.event.pull_request.user.login != 'dependabot[bot]'",
    );
    expect(translate!.permissions).toEqual({ actions: 'read', contents: 'read' });
    // No check waits for it, and a failure does not fail the run.
    expect(translate!['continue-on-error']).toBe(true);
    expect(candidate['candidate-image']!.needs).not.toContain('translate');
  });

  it('keeps what a failed or cancelled run paid for', () => {
    for (const name of ['Seal the catalogs', 'Hand the catalogs to the build and to the run after the merge'])
      expect(named(candidate.translate!, name).if).toBe('always()');
  });

  it('downloads them in build before its registry login, and uses them before the images', () => {
    const { build } = candidate;
    const at = (name: string) => build!.steps.indexOf(named(build!, name));
    const order = [
      "Wait for the pull request's translations",
      "Fetch the pull request's translations",
      'Log in to GHCR',
      'Wait for the translation catalogs',
      "Use the pull request's translations",
      'Build the production images',
    ].map(at);
    expect(order).toEqual([...order].sort((a, b) => a - b));
    expect(order[0]).toBeGreaterThan(0);
    expect(named(build!, "Wait for the pull request's translations").run).toContain(
      '--job translate --artifact "pr-catalogs-${PULL}"',
    );
  });

  it('records what the catalogs held on both ways to an image', () => {
    for (const job of [candidate.build!, jobs('deploy.yml').build!]) {
      const { run } = job.steps.find((s) => s.id === 'images')!;
      expect(run).toContain('content=$(node scripts/ci/pr-catalogs.mjs content)');
      expect(run).toContain('--set "web.annotations=manifest:io.rmh.catalogs-content=${content}"');
    }
    expect(named(jobs('deploy.yml').build!, "Use the pull request's translations").run).toContain('--same-catalogs');
  });
});
