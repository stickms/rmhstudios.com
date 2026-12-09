/**
 * A pull request whose changes cannot reach an image reuses the base commit's images instead of building
 * (scripts/ci/reuse-base-images.mjs, candidate-image.yml `build` step `reuse`). Reuse is only sound when the changed
 * files are really outside every build context and the base images were built from the same inputs, so every way it
 * could answer yes wrongly is a case here; anything uncertain must answer no, which builds.
 *
 * The matcher follows github.com/moby/patternmatcher v0.6.1, the matcher BuildKit applies to .dockerignore. It was
 * cross-checked against that Go package on every path of this repository (24,680 paths, no difference) and on the
 * edge cases below; the cases pin what that check found.
 */
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  ALWAYS_BUILD,
  contextExcludes,
  contextExclusion,
  currentMonth,
  decideReuse,
  decideReuseSafely,
  outputLines,
  outsideEveryContext,
  readIgnoreFile,
  sameBuildInputs,
} from '../../scripts/ci/reuse-base-images.mjs';

const root = resolve(import.meta.dirname, '../..');
const rootIgnore = readIgnoreFile(readFileSync(resolve(root, '.dockerignore'), 'utf8'));
const exchangeIgnore = readIgnoreFile(readFileSync(resolve(root, 'exchange/.dockerignore'), 'utf8'));
const ignores = { '.dockerignore': rootIgnore, 'exchange/.dockerignore': exchangeIgnore };
const digest = (c: string) => `sha256:${c.repeat(64)}`;
const base = 'a'.repeat(40);
const catalogs = 'c'.repeat(40);

describe('reading an ignore file as BuildKit does', () => {
  it('drops comments and blank lines, trims, cleans and strips a leading slash', () => {
    expect(readIgnoreFile('﻿# comment\n\n  docs/  \n/public/music\n! keep.md \n./a/../b\n #not a comment\r\n')).toEqual([
      'docs',
      'public/music',
      '!keep.md',
      'b',
      '#not a comment',
    ]);
  });
});

describe('whether the build context excludes a file', () => {
  it.each([
    ['docs/architecture.md', true],
    ['deploy/smoke-test.sh', true],
    ['testing/integration/casino-restart.test.ts', true],
    ['.github/workflows/web-ci.yml', true],
    ['CLAUDE.md', true],
    ['lib/__tests__/ci-promotion.test.ts', true],
    ['features/casino/server/__tests__/clock.test.ts', true],
    ['data/balatro/pack.zip', true],
    ['public/music/theme.mp3', true],
    // In the context: what the image is built from.
    ['README.md', false],
    ['lib/CLAUDE.md', false], // `*.md` is the context root's only
    ['.env.example', false],
    ['features/casino/server/clock.ts', false],
    ['package.json', false],
    ['public/images/logo.png', false],
    ['scripts/ci/reuse-base-images.mjs', false],
    ['data/balatro-pack/core.zip', false],
  ])('%s -> %s', (file, excluded) => {
    expect(contextExcludes(rootIgnore, file)).toBe(excluded);
  });

  it('keeps a file a later pattern re-includes', () => {
    expect(contextExcludes(['docs', '!docs/keep.md'], 'docs/keep.md')).toBe(false);
    expect(contextExcludes(['docs', '!docs/keep.md'], 'docs/other.md')).toBe(true);
  });

  it('counts a file as excluded only when both of BuildKit’s matching paths exclude it', () => {
    // MatchesOrParentMatches lets `!a` re-include a/b/c through its parent; the walk does not. One says in, so in.
    expect(contextExclusion(['a/b', '!a'], 'a/b/c')).toEqual({ byParents: false, byWalk: true });
    expect(contextExcludes(['a/b', '!a'], 'a/b/c')).toBe(false);
  });

  it('matches *, ** and ? as the Go matcher does', () => {
    expect(contextExcludes(['*.md'], 'README.md')).toBe(true);
    expect(contextExcludes(['*.md'], 'docs/a.md')).toBe(false);
    expect(contextExcludes(['**/*.md'], 'docs/a.md')).toBe(true);
    expect(contextExcludes(['**/node_modules'], 'a/node_modules/x/y.js')).toBe(true);
    expect(contextExcludes(['public/**/*.psd'], 'public/a/b/c.psd')).toBe(true);
    expect(contextExcludes(['public/**/*.psd'], 'public/c.psd')).toBe(true);
    expect(contextExcludes(['file?.txt'], 'file1.txt')).toBe(true);
    expect(contextExcludes(['file?.txt'], 'file10.txt')).toBe(false);
    expect(contextExcludes(['docs/**'], 'docs/a/b')).toBe(true);
  });

  it('answers “cannot tell” for syntax it does not reproduce exactly, never a guess', () => {
    expect(outsideEveryContext(['docs/a.md'], { ...ignores, '.dockerignore': ['docs/[ab].md'] })).toEqual({
      ok: false,
      reason: 'cannot match pattern "docs/[ab].md" exactly',
    });
    expect(outsideEveryContext(['docs/a.md'], { ...ignores, '.dockerignore': ['docs\\a.md'] }).ok).toBe(false);
  });
});

describe('whether a change can reach an image', () => {
  it('reuses for workflow, deploy, test and documentation changes', () => {
    expect(
      outsideEveryContext(
        ['.github/workflows/web-ci.yml', 'deploy/smoke-test.sh', 'testing/integration/a.test.ts', 'docs/testing.md', 'lib/__tests__/x.test.ts'],
        ignores,
      ),
    ).toEqual({ ok: true });
  });

  it('builds for any file in a context, the exchange context by its own ignore file', () => {
    expect(outsideEveryContext(['deploy/x.sh', 'lib/money.ts'], ignores)).toEqual({ ok: false, reason: 'lib/money.ts is in the root build context' });
    expect(outsideEveryContext(['exchange/crates/rmx/src/main.rs'], ignores)).toEqual({
      ok: false,
      reason: 'exchange/crates/rmx/src/main.rs is in the exchange build context',
    });
    // Excluded from the exchange context, but the root context excludes nothing under exchange/ but the build output.
    expect(outsideEveryContext(['exchange/target/debug/x'], ignores).ok).toBe(false);
  });

  it.each([
    'Dockerfile',
    'exchange/Dockerfile',
    'Dockerfile.dev',
    '.dockerignore',
    'exchange/.dockerignore',
    'docker-bake.hcl',
    '.github/workflows/candidate-image.yml',
    '.github/workflows/deploy.yml',
    'scripts/static-asset-versions.mjs',
    'scripts/i18n-pull.sh',
    'public/music/theme.mp3',
    'public/sprites/a.png',
  ])('always builds when %s changes', (file) => {
    expect(ALWAYS_BUILD.some((pattern: RegExp) => pattern.test(file))).toBe(true);
    expect(outsideEveryContext([file], ignores).ok).toBe(false);
  });

  it('builds for an empty change list, an unreadable ignore file and an odd path', () => {
    expect(outsideEveryContext([], ignores).ok).toBe(false);
    expect(outsideEveryContext(['docs/a.md'], { 'exchange/.dockerignore': exchangeIgnore }).ok).toBe(false);
    expect(outsideEveryContext(['docs/../lib/a.ts'], ignores).ok).toBe(false);
  });
});

const sameImages = () => ({
  web: { digest: digest('1'), compression: 'zstd', catalogs, staticAssetVersions: 'v1', configHash: 'hash', chromiumRefresh: '2026-12' },
  full: { digest: digest('2'), compression: 'zstd', catalogs },
  exchange: { digest: digest('3'), compression: 'zstd' },
});
const inputs = (overrides: Record<string, unknown> = {}) => ({
  images: sameImages(),
  catalogs,
  compression: 'zstd',
  staticAssetVersions: 'v1',
  configHash: 'hash',
  month: '2026-12',
  ...overrides,
});

describe('whether the base images were built from this tree’s inputs', () => {
  it('accepts images whose every recorded input matches', () => {
    expect(sameBuildInputs(inputs())).toEqual({ ok: true });
  });

  it.each([
    ['a missing image', { images: { ...sameImages(), full: {} } }],
    ['other layer compression', { compression: 'gzip' }],
    ['unknown compression', { compression: undefined }],
    ['other catalogs', { catalogs: 'e'.repeat(40) }],
    ['no catalogs pulled', { catalogs: '' }],
    ['unrecorded catalogs (a main build)', { images: { ...sameImages(), web: { ...sameImages().web, catalogs: undefined } } }],
    ['other static asset versions', { staticAssetVersions: 'v2' }],
    ['other production variables', { configHash: 'other' }],
    ['no config hash', { configHash: null }],
    ['another Chromium month', { month: '2027-01' }],
    ['an unrecorded Chromium month', { images: { ...sameImages(), web: { ...sameImages().web, chromiumRefresh: undefined } } }],
  ])('refuses %s', (_, overrides) => {
    expect(sameBuildInputs(inputs(overrides as Record<string, unknown>)).ok).toBe(false);
  });

  it('names the month as docker-bake.hcl does, in UTC', () => {
    expect(currentMonth(Date.UTC(2026, 11, 31, 23, 59))).toBe('2026-12');
    expect(currentMonth(Date.UTC(2027, 0, 1, 0, 0))).toBe('2027-01');
  });
});

describe('deciding', () => {
  const env = {
    BASE_SHA: base,
    IMAGE_WEB: 'ghcr.io/o/app',
    IMAGE_FULL: 'ghcr.io/o/app-full',
    IMAGE_EXCHANGE: 'ghcr.io/o/exchange',
    GHCR_TOKEN: 't',
    IMAGE_COMPRESSION: 'zstd',
    CATALOGS_FILE: 'catalogs-commit',
  };
  const tags: Record<string, string> = { 'ghcr.io/o/app': digest('1'), 'ghcr.io/o/app-full': digest('2'), 'ghcr.io/o/exchange': digest('3') };
  const byImage: Record<string, object> = {
    'ghcr.io/o/app': sameImages().web,
    'ghcr.io/o/app-full': sameImages().full,
    'ghcr.io/o/exchange': sameImages().exchange,
  };
  function io(overrides: Record<string, unknown> = {}) {
    const calls: string[] = [];
    return {
      calls,
      io: {
        git: () => 'deploy/smoke-test.sh\0.github/workflows/web-ci.yml\0',
        readFile: (path: string) => (path === 'catalogs-commit' ? `${catalogs}\n` : readFileSync(resolve(root, path), 'utf8')),
        readTag: async (image: string, tag: string) => {
          calls.push(`tag ${image}:${tag}`);
          return tags[image] ?? null;
        },
        readImage: async (image: string) => byImage[image] ?? {},
        staticAssetVersions: () => 'v1',
        configHash: () => 'hash',
        now: () => Date.UTC(2026, 11, 9),
        ...overrides,
      },
    };
  }

  it('reuses the base commit’s tags, by the digests they name now', async () => {
    const { io: fakes, calls } = io();
    const result = await decideReuse(env, fakes);
    expect(result).toMatchObject({ reuse: true, digests: { web: digest('1'), full: digest('2'), exchange: digest('3') } });
    expect(calls).toEqual([`tag ghcr.io/o/app:${base}`, `tag ghcr.io/o/app-full:${base}`, `tag ghcr.io/o/exchange:${base}`]);
    expect(outputLines(result)).toEqual(['reuse=true', `reason=${result.reason}`, `web=${digest('1')}`, `full=${digest('2')}`, `exchange=${digest('3')}`]);
  });

  it('builds without reading the registry when a change is in a context', async () => {
    const { io: fakes, calls } = io({ git: () => 'deploy/a.sh\0lib/money.ts\0' });
    expect(await decideReuse(env, fakes)).toEqual({ reuse: false, reason: 'lib/money.ts is in the root build context' });
    expect(calls).toEqual([]);
  });

  it('builds when the base commit has no images, or a tag names a digest the registry cannot show', async () => {
    expect((await decideReuse(env, io({ readTag: async () => null }).io)).reuse).toBe(false);
    expect((await decideReuse(env, io({ readImage: async () => ({ digest: digest('9') }) }).io)).reuse).toBe(false);
  });

  it('builds when the inputs differ', async () => {
    expect((await decideReuse(env, io({ configHash: () => 'other' }).io)).reason).toBe(
      'the base web image was built with other production build variables',
    );
    expect((await decideReuse(env, io({ now: () => Date.UTC(2027, 0, 1) }).io)).reuse).toBe(false);
  });

  it('builds for an unknown base, an unlistable change and an error', async () => {
    expect((await decideReuse({ ...env, BASE_SHA: '' }, io().io)).reuse).toBe(false);
    const failingGit = () => {
      throw new Error('no base');
    };
    expect((await decideReuse(env, io({ git: failingGit }).io)).reuse).toBe(false);
    const failingTag = async () => {
      throw new Error('HTTP 500');
    };
    expect(await decideReuseSafely(env, io({ readTag: failingTag }).io)).toEqual({ reuse: false, reason: 'could not decide (HTTP 500)' });
    expect(outputLines({ reuse: false, reason: 'x\ny' })).toEqual(['reuse=false', 'reason=x y', 'web=', 'full=', 'exchange=']);
  });
});
