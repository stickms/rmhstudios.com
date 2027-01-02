/**
 * Whether a nightly run has anything new to test:
 *
 *   node .github/scripts/nightly-changes.mjs <workflow file>
 *
 * Writes `run=true|false` to GITHUB_OUTPUT. `false` only when none of the paths in the workflow's `pull_request.paths`
 * changed between the commit of its last scheduled run that passed and this one, and it is not Sunday. Every doubt (no
 * such run, an unreadable history) is `true`.
 */
import { execFileSync } from 'node:child_process';
import { appendFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

/** The list under `pull_request:` → `paths:`. The workflow is the one place that says what is relevant to it. */
export function relevantPaths(workflow) {
  const [, list = ''] = /\n {2}pull_request:\n {4}paths:[^\n]*\n((?: {6}- .*\n)+)/.exec(workflow) ?? [];
  return [...list.matchAll(/- ['"]?([^'"\n]+)['"]?/g)].map((m) => m[1]);
}

/**
 * @param {{ sunday: boolean, paths: string[], base: string | undefined, changed: (base: string, paths: string[]) => string[] }} input
 * @returns {{ run: boolean, reason: string }}
 */
export function decide({ sunday, paths, base, changed }) {
  if (sunday) return { run: true, reason: 'the weekly run' };
  if (!paths.length) return { run: true, reason: 'the workflow names no paths' };
  if (!/^[a-f0-9]{40}$/.test(base ?? '')) return { run: true, reason: 'no earlier night passed' };
  const files = changed(base, paths);
  return files.length
    ? { run: true, reason: `${files.length} relevant files changed since ${base}, ${files[0]} among them` }
    : { run: false, reason: `nothing relevant changed since ${base}` };
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  const git = (...args) => execFileSync('git', args, { encoding: 'utf8' });
  const file = process.argv[2];
  let result;
  try {
    const runs = `repos/${process.env.GITHUB_REPOSITORY}/actions/workflows/${file}/runs`;
    const base = execFileSync(
      'gh',
      ['api', `${runs}?event=schedule&status=success&branch=main&per_page=1`, '-q', '.workflow_runs[0].head_sha // ""'],
      { encoding: 'utf8' },
    ).trim();
    result = decide({
      sunday: new Date().getUTCDay() === 0,
      paths: relevantPaths(git('show', `HEAD:.github/workflows/${file}`)),
      base,
      changed: (from, paths) => {
        git('fetch', '--no-tags', '--depth=1', '--filter=blob:none', 'origin', from);
        // Without rename detection, which would fetch blobs to compare them.
        const specs = paths.map((p) => `:(glob)${p}`);
        return git('diff', '--name-only', '--no-renames', from, 'HEAD', '--', ...specs).split('\n').filter(Boolean);
      },
    });
  } catch (error) {
    result = { run: true, reason: `could not tell: ${error.message}` };
  }
  console.log(`${result.run ? 'Run' : 'Skip'}: ${result.reason}.`);
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `run=${result.run}\n`);
}
