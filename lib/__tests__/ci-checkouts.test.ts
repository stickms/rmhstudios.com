import { readdirSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import YAML from 'yaml';

/**
 * Which checkouts may be blobless. A partial clone (`filter: blob:none`) fetches the trees at once and every blob
 * the sparse patterns keep at checkout time, and GitHub builds that second pack blob by blob: keeping public/ (24k
 * files) took 36-46 s on the runners, against about 20 s for a full depth-1 fetch, which GitHub serves as one
 * ready pack, plus 3-6 s to check it out (measured 2026-12-13 on both). Without public/ the blobless fetch is the
 * faster one (17 s), so a job that drops public/, or checks out only a few paths, stays blobless.
 */
const root = resolve(import.meta.dirname, '../..');
const dir = resolve(root, '.github/workflows');

type Step = { uses?: string; with?: Record<string, unknown> };
type Job = { steps?: Step[] };

const checkouts = readdirSync(dir)
  .filter((f) => /\.ya?ml$/.test(f))
  .flatMap((file) => {
    const wf = YAML.parse(readFileSync(resolve(dir, file), 'utf8')) as { jobs?: Record<string, Job> };
    return Object.entries(wf.jobs ?? {}).flatMap(([job, j]) =>
      (j.steps ?? [])
        .filter((s) => s.uses?.startsWith('actions/checkout@'))
        .map((s) => ({ where: `${file}:${job}`, with: s.with ?? {} })),
    );
  });

/**
 * Whether the step checks out the whole of public/: no sparse patterns, or patterns under which the directory
 * public/ is included, the last matching pattern winning as in git's non-cone mode. A step that keeps one folder of
 * it (candidate-image's seed keeps public/images/) fetches far fewer blobs and is left alone.
 */
function keepsPublic(w: Record<string, unknown>): boolean {
  const sparse = w['sparse-checkout'];
  if (typeof sparse !== 'string') return true;
  const patterns = sparse.split('\n').map((p) => p.trim()).filter(Boolean);
  if (w['sparse-checkout-cone-mode'] !== false) return patterns.some((p) => /^\/?public\/?$/.test(p));
  let kept = false;
  for (const p of patterns) {
    const body = p.replace(/^!/, '');
    if (['/*', '/*/', '*', '/public', '/public/', 'public', 'public/'].includes(body)) kept = !p.startsWith('!');
  }
  return kept;
}

describe('workflow checkouts', () => {
  it('finds the checkouts it judges', () => {
    expect(checkouts.length).toBeGreaterThan(20);
    expect(checkouts.map((c) => c.where)).toContain('ci-checks.yml:test');
  });

  it('fetch everything in one pack when they keep public/', () => {
    const blobless = checkouts.filter((c) => c.with.filter === 'blob:none' && keepsPublic(c.with)).map((c) => c.where);
    expect(blobless, 'drop `filter: blob:none` from these, or drop public/ from their sparse patterns').toEqual([]);
  });

  it('stay blobless where they drop public/', () => {
    const typecheck = checkouts.find((c) => c.where === 'ci-checks.yml:typecheck');
    expect(typecheck?.with).toMatchObject({ filter: 'blob:none' });
    expect(keepsPublic(typecheck!.with)).toBe(false);
  });
});
