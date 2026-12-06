import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  PRIVATE_EVENT_EXEMPT,
  PRIVATE_EVENT_READ_PATHS,
  readsEventTable,
  unclassifiedReaders,
  withoutComments,
} from '@/lib/events/private-readers';

// The registry of event readers is DERIVED from the source: every non-test .ts under lib/, app/, server/ and features/
// that reads the event table must be in PRIVATE_EVENT_READ_PATHS or PRIVATE_EVENT_EXEMPT (s17-10, FR-4).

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

describe('private event readers', () => {
  it('every file that reads the event table is classified, and every classified file reads it', () => {
    const all = sources();
    expect(unclassifiedReaders(all)).toEqual([]);
    const listed = [...Object.keys(PRIVATE_EVENT_READ_PATHS), ...Object.keys(PRIVATE_EVENT_EXEMPT)];
    // A stale entry (a file that moved or stopped reading events) is as wrong as a missing one.
    const stale = listed.filter((p) => !(p in all) || !readsEventTable(all[p] ?? ''));
    expect(stale).toEqual([]);
  });

  it('each classification carries a reason, and no file is in both lists', () => {
    for (const [path, why] of [...Object.entries(PRIVATE_EVENT_READ_PATHS), ...Object.entries(PRIVATE_EVENT_EXEMPT)]) {
      expect(why.length, path).toBeGreaterThan(20);
    }
    expect(Object.keys(PRIVATE_EVENT_READ_PATHS).filter((p) => p in PRIVATE_EVENT_EXEMPT)).toEqual([]);
  });

  it('a fixture that reads prisma.event.findMany and is in neither list fails the scan', () => {
    const fixture = {
      'lib/new-thing/leaky.server.ts': 'export const all = () => prisma.event.findMany({ where: {} });',
      'lib/events.server.ts': 'prisma.event.findMany()',
    };
    expect(unclassifiedReaders(fixture)).toEqual(['lib/new-thing/leaky.server.ts']);
  });

  it.each([
    ['prisma.event.findFirst', 'await prisma.event.findFirst({})', true],
    ['tx.event.count', 'tx.event.count({})', true],
    ['db.event.groupBy', 'db.event.groupBy({})', true],
    ['db.event.aggregate', 'db.event.aggregate({})', true],
    ['a raw table', 'await prisma.$queryRaw`SELECT id FROM "event" WHERE 1`', true],
    ['a raw aliased table', 'sql`SELECT * FROM event e WHERE e.id = 1`', true],
    ['an rsvp include', 'prisma.rsvp.findMany({ include: { event: true } })', true],
    ['an invite select', 'prisma.eventInvite.findMany({ select: { event: { select: { id: true } } } })', true],
    ['any client name', 'client.event.findMany({})', true],
    ['lower-case raw SQL', 'prisma.$queryRaw`select id from event e where e.id = 1`', true],
    ['a co-host include', 'prisma.eventCohost.findMany({ include: { event: true } })', true],
    [
      'an override select',
      'tx.eventOccurrenceOverride.findMany({ select: { event: { select: { id: true } } } })',
      true,
    ],
    ['a hosted-events relation', 'prisma.user.findUnique({ where: { id }, include: { eventsHostedV2: true } })', true],
    [
      'a community calendar relation',
      'prisma.community.findUnique({ where: { id }, select: { calendarEvents: true } })',
      true,
    ],
    ['a write only', 'prisma.event.create({ data: {} })', false],
    ['a comment', '// prisma.event.findMany is not called here\n/* tx.event.count */', false],
    ['an rsvp read without event', 'prisma.rsvp.findMany({ select: { userId: true } })', false],
    ['prose about the event table', 'const s = "events from the event feed"', false],
  ])('readsEventTable: %s', (_name, src, expected) => {
    expect(readsEventTable(src)).toBe(expected);
  });

  it('withoutComments keeps URLs and strings intact', () => {
    expect(withoutComments("const u = 'https://x.test'; // note")).toContain('https://x.test');
  });
});
