/**
 * The flyover's surfaces table (Sprint 16 Wave 0; owner O-16-1; plan §Surfaces): every pattern parses, no excluded page
 * is a surface, and a row is enabled only by a feature that exists. The flyover is default-on, so an enabled row is a
 * page whose presentation changes for everyone: this table is where that decision is visible.
 */
import { existsSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { FLYOVER_EXCLUDED, FLYOVER_SURFACES, matchPattern, parsePattern, surfaceFor } from '../surfaces';

const FEATURES = join(__dirname, '../../../docs/autonomous/sprint-16/features');
const KINDS = ['feed', 'thread', 'profile', 'discovery', 'inbox', 'collection', 'reading'];
const excludedPatterns = FLYOVER_EXCLUDED.flatMap((e) => e.patterns);

/** A concrete path for a pattern (each `$param` filled, a trailing `*` dropped). */
const sample = (pattern: string) => pattern.replace(/\$[A-Za-z]+/g, 'x1').replace(/\/\*$/, '') || '/';

describe('FLYOVER_SURFACES', () => {
  it('every pattern parses, is unique and names a surface kind', () => {
    for (const row of FLYOVER_SURFACES) {
      expect(parsePattern(row.pattern), row.pattern).not.toBeNull();
      expect(row.pattern.endsWith('*'), `${row.pattern}: a surface is one route, not a subtree`).toBe(false);
      expect(KINDS).toContain(row.kind);
      expect(row.owner).toMatch(/^s16-\d{2}$/);
    }
    const patterns = FLYOVER_SURFACES.map((r) => r.pattern);
    expect(new Set(patterns).size).toBe(patterns.length);
  });

  it('lists the 23 route patterns of plan §Surfaces, owned by the five surface features', () => {
    expect(FLYOVER_SURFACES).toHaveLength(23);
    expect([...new Set(FLYOVER_SURFACES.map((r) => r.owner))].sort()).toEqual([
      's16-06',
      's16-20',
      's16-21',
      's16-24',
      's16-26',
    ]);
  });

  it('each enabled row names an owner whose feature specification exists', () => {
    const specs = readdirSync(FEATURES);
    for (const row of FLYOVER_SURFACES.filter((r) => r.enabled)) {
      const nn = row.owner.slice(4);
      expect(
        specs.some((f) => f.startsWith(`${nn}-`) && existsSync(join(FEATURES, f))),
        `${row.pattern}: ${row.owner} has no feature file`,
      ).toBe(true);
    }
  });

  it('the home feed is enabled and owned by 06', () => {
    expect(surfaceFor('/')).toMatchObject({ pattern: '/', kind: 'feed', enabled: true, owner: 's16-06' });
  });

  it('profiles, Explore, tags, communities, the read view and follows are enabled and owned by 21', () => {
    const rows = [
      ['/u/someone', 'profile'],
      ['/explore', 'discovery'],
      ['/tag/rust', 'discovery'],
      ['/c/chess', 'discovery'],
      ['/c/chess/read/r1', 'discovery'],
      ['/follows', 'profile'],
    ] as const;
    for (const [path, kind] of rows)
      expect(surfaceFor(path), path).toMatchObject({ kind, enabled: true, owner: 's16-21' });
    expect(FLYOVER_SURFACES.filter((r) => r.owner === 's16-21').every((r) => r.enabled)).toBe(true);
    // `/search` is a redirect to `/explore`, not a surface.
    expect(surfaceFor('/search')).toBeNull();
  });

  it('matches each pattern to its own row', () => {
    for (const row of FLYOVER_SURFACES) expect(surfaceFor(sample(row.pattern))).toBe(row);
    expect(surfaceFor('/u/someone/post/p1')?.pattern).toBe('/u/$userid/post/$postid');
    expect(surfaceFor('/u/someone')?.pattern).toBe('/u/$userid');
    expect(surfaceFor('/news/')?.pattern).toBe('/news');
    expect(surfaceFor('/settings')).toBeNull();
    expect(surfaceFor('/messages/abc')).toBeNull();
  });
});

describe('FLYOVER_EXCLUDED', () => {
  it('states a reason for every exclusion, and every pattern parses', () => {
    expect(FLYOVER_EXCLUDED.length).toBeGreaterThanOrEqual(9);
    for (const e of FLYOVER_EXCLUDED) {
      expect(e.reason.length, e.what).toBeGreaterThan(8);
      for (const p of e.patterns) expect(parsePattern(p), p).not.toBeNull();
    }
  });

  it('no excluded pattern is a surface, enabled or not', () => {
    for (const p of excludedPatterns) {
      expect(surfaceFor(sample(p)), p).toBeNull();
      for (const row of FLYOVER_SURFACES)
        expect(matchPattern(p, sample(row.pattern)), `${p} vs ${row.pattern}`).toBe(false);
    }
  });

  it('no enabled row covers an excluded page', () => {
    for (const row of FLYOVER_SURFACES.filter((r) => r.enabled)) {
      for (const p of excludedPatterns)
        expect(matchPattern(row.pattern, sample(p)), `${row.pattern} vs ${p}`).toBe(false);
    }
  });
});

describe('matchPattern', () => {
  it('matches params as one segment and a trailing * as the path and below', () => {
    expect(matchPattern('/', '/')).toBe(true);
    expect(matchPattern('/', '')).toBe(true);
    expect(matchPattern('/tag/$tag', '/tag/art')).toBe(true);
    expect(matchPattern('/tag/$tag', '/tag/art/more')).toBe(false);
    expect(matchPattern('/admin/*', '/admin')).toBe(true);
    expect(matchPattern('/admin/*', '/admin/jobs/1')).toBe(true);
    expect(matchPattern('/admin/*', '/administrator')).toBe(false);
    expect(parsePattern('admin')).toBeNull();
    expect(parsePattern('/a//b')).toBeNull();
    expect(parsePattern('/*')).toBeNull();
    expect(parsePattern('/a/*/b')).toBeNull();
  });
});

describe('the inbox and collections (s16-24)', () => {
  const rows = FLYOVER_SURFACES.filter((r) => r.owner === 's16-24');

  it('owns five enabled rows: the inbox index, saves, a list, history and drafts', () => {
    expect(rows.map((r) => [r.pattern, r.kind, r.enabled])).toEqual([
      ['/messages', 'inbox', true],
      ['/saves', 'collection', true],
      ['/lists/$id', 'collection', true],
      ['/history', 'collection', true],
      ['/drafts', 'collection', true],
    ]);
  });

  it('an open conversation, the message requests and a group chat match no enabled row', () => {
    for (const path of ['/messages/abc', '/messages/requests', '/messages/abc/', '/groups/g1', '/groups']) {
      expect(surfaceFor(path), path).toBeNull();
      for (const row of FLYOVER_SURFACES.filter((r) => r.enabled)) expect(matchPattern(row.pattern, path)).toBe(false);
    }
    expect(surfaceFor('/messages')?.owner).toBe('s16-24');
    expect(surfaceFor('/messages/')?.owner).toBe('s16-24');
    expect(surfaceFor('/lists/l1')?.pattern).toBe('/lists/$id');
  });
});

describe('the posts family (20)', () => {
  it('enables a post page, a thread, a custom feed and a series, owned by 20', () => {
    expect(surfaceFor('/u/someone/post/p1')).toMatchObject({ kind: 'thread', enabled: true, owner: 's16-20' });
    expect(surfaceFor('/thread/t1')).toMatchObject({ kind: 'thread', enabled: true, owner: 's16-20' });
    expect(surfaceFor('/feeds/f1')).toMatchObject({ kind: 'feed', enabled: true, owner: 's16-20' });
    expect(surfaceFor('/series/s1')).toMatchObject({ kind: 'thread', enabled: true, owner: 's16-20' });
    expect(surfaceFor('/qotd')).toMatchObject({ kind: 'thread', enabled: true, owner: 's16-20' });
  });
});
