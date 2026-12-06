import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';
import { schemaModels } from '@/lib/db/query-shape';
import {
  PRIVATE_EVENT_EXEMPT,
  PRIVATE_EVENT_READ_PATHS,
  readsEventTable,
  withoutComments,
} from '@/lib/events/private-readers';
import {
  EVENT_TAKEDOWN_EXEMPT,
  EVENT_TAKEDOWN_READ_PATHS,
  appliesTakedown,
  classifiedEventReaders,
  eventVisibleWhere,
  readsEventUpdateTable,
  unclassifiedTakedownReaders,
  updateVisibleWhere,
} from '@/lib/events/takedown';

// The registry of takedown readers is DERIVED from the source (s17-16): every non-test .ts under lib/, app/, server/ and
// features/ that reads the event table (feature 10's scan) or the event-update table must be in
// EVENT_TAKEDOWN_READ_PATHS (and show `moderatedAt: null`, `eventVisibleWhere`, `updateVisibleWhere` or `canViewEvent`)
// or in EVENT_TAKEDOWN_EXEMPT with its reason.

const ROOT = join(__dirname, '..', '..', '..');
const SCANNED = ['lib', 'app', 'server', 'features'];
const SKIP_DIR = new Set(['node_modules', '__tests__', 'generated', '.cache']);

function walk(dir: string, out: string[]): void {
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    const st = statSync(full);
    if (st.isDirectory()) {
      if (!SKIP_DIR.has(name)) walk(full, out);
    } else if (/\.tsx?$/.test(name) && !/\.(test|spec)\.tsx?$/.test(name) && !name.endsWith('.d.ts')) {
      out.push(full);
    }
  }
}

function sources(): Record<string, string> {
  const files: string[] = [];
  for (const d of SCANNED) walk(join(ROOT, d), files);
  const out: Record<string, string> = {};
  for (const f of files) {
    if (/\.gen\.ts$|prepaint\/generated\.ts$/.test(f)) continue;
    out[relative(ROOT, f)] = readFileSync(f, 'utf8');
  }
  return out;
}

describe('takedown readers', () => {
  it('every file that reads the event or update table is classified, and every classified file reads one', () => {
    const all = sources();
    expect(unclassifiedTakedownReaders(all, readsEventTable)).toEqual([]);
    const stale = classifiedEventReaders().filter(
      (p) => !(p in all) || !(readsEventTable(all[p] ?? '') || readsEventUpdateTable(all[p] ?? '')),
    );
    expect(stale).toEqual([]);
  });

  it('every reader feature 10 classifies is classified here too', () => {
    const here = new Set(classifiedEventReaders());
    const missing = [...Object.keys(PRIVATE_EVENT_READ_PATHS), ...Object.keys(PRIVATE_EVENT_EXEMPT)].filter(
      (p) => !here.has(p),
    );
    expect(missing).toEqual([]);
  });

  it('each classification carries a reason, and no file is in both lists', () => {
    for (const [path, why] of [
      ...Object.entries(EVENT_TAKEDOWN_READ_PATHS),
      ...Object.entries(EVENT_TAKEDOWN_EXEMPT),
    ]) {
      expect(why.length, path).toBeGreaterThan(20);
    }
    expect(Object.keys(EVENT_TAKEDOWN_READ_PATHS).filter((p) => p in EVENT_TAKEDOWN_EXEMPT)).toEqual([]);
  });

  it('every file in the read list applies the takedown in code, not in a comment', () => {
    const all = sources();
    const missing = Object.keys(EVENT_TAKEDOWN_READ_PATHS).filter((p) => !appliesTakedown(all[p] ?? ''));
    expect(missing).toEqual([]);
  });

  it('the readers that build their own where carry the filter itself, not only the access check', () => {
    const all = sources();
    for (const path of [
      'lib/calendar/my-events.server.ts',
      'lib/calendar/feed.server.ts',
      'lib/schedule/grid.server.ts',
      'lib/competitive/game-night.server.ts',
      'lib/digest/assemble.server.ts',
      'lib/api/v1/events.server.ts',
    ]) {
      expect(withoutComments(all[path] ?? ''), path).toMatch(/\.\.\.eventVisibleWhere/);
    }
    expect(withoutComments(all['lib/events/updates.server.ts'] ?? '')).toMatch(/\.\.\.updateVisibleWhere/);
    expect(withoutComments(all['lib/events.server.ts'] ?? '')).toMatch(/\.\.\.eventVisibleWhere/);
  });

  it('the filters are the null comparison on an optional column', () => {
    expect(eventVisibleWhere).toEqual({ moderatedAt: null });
    expect(updateVisibleWhere).toEqual({ moderatedAt: null });
    const models = schemaModels();
    for (const model of ['Event', 'EventUpdate']) {
      const field = models.get(model)?.fields.get('moderatedAt');
      expect(field, model).toMatchObject({ type: 'DateTime', optional: true, list: false });
    }
  });

  it('the public mod log reads the real table and quoted column names', () => {
    const src = readFileSync(join(ROOT, 'lib/communities/modlog.server.ts'), 'utf8');
    expect(src).toContain(
      `FROM event e WHERE e."id" = m."targetId" AND e."visibility" = 'PUBLIC' AND e."moderatedAt" IS NULL`,
    );
    const schema = readFileSync(join(ROOT, 'prisma/schema/events.prisma'), 'utf8');
    expect(schema).toMatch(/@@map\("event"\)/);
    expect(schema).toMatch(/moderatedAt\s+DateTime\?/);
  });

  describe('the scan itself', () => {
    it('a fixture that reads prisma.eventUpdate.findMany and is in neither list fails', () => {
      const fixture = {
        'lib/new-thing/leaky.server.ts': 'export const all = () => prisma.eventUpdate.findMany({ where: {} });',
        'lib/events/updates.server.ts': 'prisma.eventUpdate.findMany()',
      };
      expect(unclassifiedTakedownReaders(fixture, readsEventTable)).toEqual(['lib/new-thing/leaky.server.ts']);
    });

    it('a fixture that reads the event table and is in neither list fails', () => {
      const fixture = { 'lib/new-thing/leaky.server.ts': 'prisma.event.findMany({})' };
      expect(unclassifiedTakedownReaders(fixture, readsEventTable)).toEqual(['lib/new-thing/leaky.server.ts']);
    });

    it.each([
      ['a find', 'await prisma.eventUpdate.findMany({})', true],
      ['a count under another name', 'tx.eventUpdate.count({})', true],
      ['raw SQL', 'sql`SELECT * FROM "event_update" WHERE 1`', true],
      ['a write only', 'prisma.eventUpdate.updateMany({ where: {}, data: {} })', false],
      ['a comment', '// prisma.eventUpdate.findMany()', false],
    ])('reads the update table: %s', (_name, src, expected) => {
      expect(readsEventUpdateTable(src)).toBe(expected);
    });

    it('evidence in a comment does not count', () => {
      expect(appliesTakedown('// moderatedAt: null\nconst x = 1;')).toBe(false);
      expect(appliesTakedown('const where = { ...eventVisibleWhere };')).toBe(true);
      expect(appliesTakedown('if (!(await canViewEvent(row, id))) return null;')).toBe(true);
    });
  });
});
