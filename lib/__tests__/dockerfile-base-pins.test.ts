/**
 * The production images' base images and build tools are pinned to content, not to names that can move.
 *
 * An official image tag (`node:26.15.1-alpine`, `rust:1-bookworm`) is re-pushed in place, and a cargo version range
 * resolves to whatever crates.io serves on the next cold build, so either could change the shipped web, full and
 * exchange images without a commit. Each external FROM carries its multi-arch index digest, cargo-chef is one exact
 * release, and Dependabot's docker entry proposes digest bumps as reviewed pull requests.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import YAML from 'yaml';

const ROOT = join(import.meta.dirname, '../..');
const read = (file: string) => readFileSync(join(ROOT, file), 'utf8');
const PRODUCTION_DOCKERFILES = ['Dockerfile', 'exchange/Dockerfile'];

/** Each FROM's image, without the stages built earlier in the same file and `scratch`. */
function externalBases(dockerfile: string): string[] {
  const stages = new Set<string>(['scratch']);
  const bases: string[] = [];
  for (const match of dockerfile.matchAll(/^FROM\s+(?:--platform=\S+\s+)?(\S+)(?:\s+AS\s+(\S+))?\s*$/gim)) {
    const [, image, alias] = match;
    if (!stages.has(image!)) bases.push(image!);
    if (alias) stages.add(alias);
  }
  return bases;
}

describe('production base images', () => {
  it.each(PRODUCTION_DOCKERFILES)('%s pins every external FROM by tag and digest', (file) => {
    const bases = externalBases(read(file));
    expect(bases.length).toBeGreaterThan(0);
    for (const base of bases)
      expect(base, `${file}: FROM ${base}`).toMatch(/^[a-z0-9./-]+:[\w.-]+@sha256:[0-9a-f]{64}$/);
  });

  it('builds every node stage on one digest, the version .nvmrc names', () => {
    const nodes = new Set(externalBases(read('Dockerfile')).filter((b) => b.startsWith('node:')));
    expect(nodes.size).toBe(1);
    const [node] = [...nodes];
    expect(node).toMatch(new RegExp(`^node:${read('.nvmrc').trim().replaceAll('.', '\\.')}-alpine@`));
  });

  it.each(PRODUCTION_DOCKERFILES)('%s installs cargo-chef at one exact release, never a range', (file) => {
    const install = /cargo install cargo-chef .*--version (\S+)/.exec(read(file));
    expect(install?.[1]).toMatch(/^=\d+\.\d+\.\d+$/);
  });

  it('has Dependabot propose base image bumps for both Dockerfiles, after a cooldown', () => {
    const config = YAML.parse(read('.github/dependabot.yml')) as {
      updates: {
        'package-ecosystem': string;
        directory?: string;
        directories?: string[];
        cooldown?: { 'default-days'?: number };
      }[];
    };
    const docker = config.updates.find((u) => u['package-ecosystem'] === 'docker');
    expect(docker?.directories ?? [docker?.directory]).toEqual(expect.arrayContaining(['/', '/exchange']));
    expect(docker?.cooldown?.['default-days']).toBeGreaterThanOrEqual(7);
  });
});
