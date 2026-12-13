/**
 * Did this push change anything `bazelisk test //go-services/...` can read? go-test.yml (deploy.yml's go-test) asks it
 * to skip the checkout, the cache and Bazel on a push that provably did not (it then still succeeds, so the gate and
 * release-promoted read the same result).
 *
 * What the test reads, and so what counts (GO_PATHS below):
 *   - go-services/**: the packages, their BUILD files and go.mod/go.sum (go_deps.from_file);
 *   - bazel/**: go-services/images/BUILD.bazel loads //bazel:defs.bzl;
 *   - the workspace's own files at the root: MODULE.bazel (and its lock), BUILD.bazel, WORKSPACE*, REPO.bazel and every
 *     .bazel* file (.bazelrc, .bazelversion, and .bazeliskrc, whose USE_BAZEL_VERSION picks the Bazel that runs);
 *   - tools/bazel*: bazelisk runs a tools/bazel wrapper when there is one;
 *   - scripts/preflight.sh (the job's toolchain bootstrap until it only needed bazelisk; still counted, which costs a
 *     run only when it changes) and go-test.yml, the workflow that defines the job. Not
 *     deploy.yml: it only calls go-test.yml, and its other jobs are not the test (a push that edited only those used to
 *     hold a promoted release for the whole Bazel run);
 *   - any BUILD, BUILD.bazel or .bzl file anywhere: a load or a label can reach it.
 * A package outside these can only be read if one of these names it, so a push that adds such a reference changes one
 * of them. lib/__tests__/ci-promotion.test.ts pins the list and checks that every label under go-services/ and bazel/
 * stays inside it.
 *
 * Any doubt answers go=true: no usable `before` (a new branch, a force-push) or a failed diff.
 *
 * Usage: node .github/scripts/go-changes.mjs <before sha>   (writes go=true|false to GITHUB_OUTPUT)
 */
import { execFileSync } from 'node:child_process';
import { appendFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

/** Whether Bazel's test of //go-services/... can read `path` (a repository-relative path with forward slashes). */
export function goRelevant(path) {
  const base = path.split('/').pop() ?? '';
  const atRoot = !path.includes('/');
  return (
    path.startsWith('go-services/') ||
    path.startsWith('bazel/') ||
    path.startsWith('tools/bazel') ||
    path === 'scripts/preflight.sh' ||
    path === '.github/workflows/go-test.yml' ||
    base === 'BUILD' ||
    base === 'BUILD.bazel' ||
    base.endsWith('.bzl') ||
    (atRoot && (base.startsWith('.bazel') || base.startsWith('MODULE.bazel') || base.startsWith('WORKSPACE') || base === 'REPO.bazel'))
  );
}

/**
 * go=false only when the diff was read and names nothing Go-relevant (an empty diff changed nothing).
 * @param {string[] | null} paths null when the diff could not be read
 */
export function goAnswer(paths) {
  if (!paths) return true;
  return paths.some(goRelevant);
}

/** The paths changed between `before` and HEAD, or null on any doubt. Renames off: in a blobless clone rename
 * detection fetches blobs one by one; without it a rename lists both paths, which can only answer go=true more often. */
export function changedPaths(before, run = (args) => execFileSync('git', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] })) {
  if (!/^[0-9a-f]{40}$/.test(before ?? '') || /^0+$/.test(before)) return null;
  try {
    return run(['-c', 'diff.renames=false', 'diff', '--name-only', '-z', before, 'HEAD']).split('\0').filter(Boolean);
  } catch {
    return null;
  }
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  const paths = changedPaths(process.argv[2]);
  const go = goAnswer(paths);
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `go=${go}\n`);
  if (!paths) process.stdout.write('Could not read the diff from before; running the Bazel tests.\n');
  else if (go) process.stdout.write(`Go-relevant changes: ${paths.filter(goRelevant).slice(0, 20).join(' ')}\n`);
  else process.stdout.write('No Go changes in this push — skipping the Bazel tests.\n');
}
