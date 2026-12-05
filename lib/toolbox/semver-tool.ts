/** Semantic versions, a thin wrapper over the `semver` package that never throws. */

import semver from 'semver';

export interface ParsedVersion {
  major: number;
  minor: number;
  patch: number;
  prerelease: readonly (string | number)[];
  build: readonly string[];
  normalized: string;
}

export function parseVersion(input: string): ParsedVersion | null {
  const v = semver.parse(input.trim().replace(/^v/i, ''));
  if (!v) return null;
  return { major: v.major, minor: v.minor, patch: v.patch, prerelease: v.prerelease, build: v.build, normalized: v.version };
}

/** -1, 0 or 1; null when either side is not a version. */
export function compareVersions(a: string, b: string): -1 | 0 | 1 | null {
  const x = parseVersion(a);
  const y = parseVersion(b);
  return x && y ? (semver.compare(x.normalized, y.normalized) as -1 | 0 | 1) : null;
}

/** Whether `version` satisfies the range; null when the range or version is invalid. */
export function satisfiesRange(version: string, range: string, includePrerelease = false): boolean | null {
  const v = parseVersion(version);
  if (!v || semver.validRange(range.trim()) === null) return null;
  return semver.satisfies(v.normalized, range.trim(), { includePrerelease });
}

export type BumpKind = 'major' | 'minor' | 'patch' | 'premajor' | 'preminor' | 'prepatch' | 'prerelease';
export const BUMP_KINDS: readonly BumpKind[] = ['major', 'minor', 'patch', 'premajor', 'preminor', 'prepatch', 'prerelease'];

export function bumpVersion(version: string, kind: BumpKind): string | null {
  const v = parseVersion(version);
  return v ? semver.inc(v.normalized, kind) : null;
}

/** The highest of `candidates` that satisfies `range`, or null. */
export function maxSatisfying(candidates: readonly string[], range: string): string | null {
  if (semver.validRange(range.trim()) === null) return null;
  const valid = candidates.map((c) => parseVersion(c)?.normalized).filter((c): c is string => Boolean(c));
  return semver.maxSatisfying(valid, range.trim());
}
