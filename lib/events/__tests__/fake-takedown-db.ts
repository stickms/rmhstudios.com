/**
 * An in-memory stand-in for the event tables, for the takedown tests (s17-16). Test-support only (no `.test.ts` suffix,
 * so it is not collected as a suite). Every query goes through a small `where` evaluator that understands what the
 * readers write (equality, null, `in`/`notIn`/`not`, comparisons, `OR`/`AND`/`NOT`, and a relation filter that joins the
 * row's event), so a reader that forgets `moderatedAt: null` gets the taken-down row back, as Postgres would return it.
 * Wrap the result in `shapeChecked` when it is handed to the Prisma mock.
 */

export type Row = Record<string, unknown>;

export interface FakeState {
  events: Row[];
  updates: Row[];
  rsvps: Row[];
  invites: Row[];
  cohosts: Row[];
  communities: Row[];
  members: Row[];
}

export const emptyState = (): FakeState => ({
  events: [],
  updates: [],
  rsvps: [],
  invites: [],
  cohosts: [],
  communities: [],
  members: [],
});

const isObject = (v: unknown): v is Row => !!v && typeof v === 'object' && !Array.isArray(v) && !(v instanceof Date);

const cmp = (a: unknown, b: unknown): number => {
  const x = a instanceof Date ? a.getTime() : (a as number);
  const y = b instanceof Date ? b.getTime() : (b as number);
  return x < y ? -1 : x > y ? 1 : 0;
};

/** Does `row` satisfy `where`? `join` resolves a relation key to the related row (or undefined to skip the filter). */
export function matches(
  row: Row,
  where: Row,
  join: (key: string, row: Row) => Row | Row[] | null | undefined,
): boolean {
  for (const [key, cond] of Object.entries(where)) {
    if (key === 'OR') {
      if (!(cond as Row[]).some((c) => matches(row, c, join))) return false;
      continue;
    }
    if (key === 'AND') {
      const list = Array.isArray(cond) ? (cond as Row[]) : [cond as Row];
      if (!list.every((c) => matches(row, c, join))) return false;
      continue;
    }
    if (key === 'NOT') {
      const list = Array.isArray(cond) ? (cond as Row[]) : [cond as Row];
      if (list.some((c) => matches(row, c, join))) return false;
      continue;
    }
    const value = row[key];
    if (isObject(cond) && !(key in row)) {
      const related = join(key, row);
      if (related === undefined) continue; // a relation this fake does not model: not filtered
      if (Array.isArray(related)) {
        const sub = cond as Row;
        if ('some' in sub ? !related.some((r) => matches(r, sub.some as Row, join)) : false) return false;
        continue;
      }
      if (related === null) return false;
      if (!matches(related, ('is' in cond ? cond.is : cond) as Row, join)) return false;
      continue;
    }
    if (cond instanceof Date) {
      if (!(value instanceof Date) || value.getTime() !== cond.getTime()) return false;
    } else if (isObject(cond)) {
      const c = cond;
      if ('in' in c && !(c.in as unknown[]).includes(value)) return false;
      if ('notIn' in c && (c.notIn as unknown[]).includes(value)) return false;
      if ('not' in c) {
        const not = c.not;
        if (not === null ? value === null || value === undefined : value === not) return false;
      }
      if ('gte' in c && !(value != null && cmp(value, c.gte) >= 0)) return false;
      if ('gt' in c && !(value != null && cmp(value, c.gt) > 0)) return false;
      if ('lte' in c && !(value != null && cmp(value, c.lte) <= 0)) return false;
      if ('lt' in c && !(value != null && cmp(value, c.lt) < 0)) return false;
    } else if (cond === null) {
      if (value !== null && value !== undefined) return false;
    } else if (value !== cond) return false;
  }
  return true;
}

/** The fake client: the event tables the readers touch, over `state`. */
export function createFakeClient(state: () => FakeState) {
  const userFor = (id: unknown) => ({
    id,
    name: `Name ${String(id)}`,
    username: null,
    handle: String(id),
    image: null,
  });
  const join = (key: string, row: Row): Row | Row[] | null | undefined => {
    const s = state();
    if (key === 'event') return s.events.find((e) => e.id === row.eventId) ?? null;
    if (key === 'community') return s.communities.find((c) => c.id === row.communityId) ?? null;
    if (key === 'members') return s.members.filter((m) => m.communityId === row.id);
    return undefined;
  };
  const withRelations = (row: Row): Row => ({
    ...row,
    host: row.hostId ? userFor(row.hostId) : null,
    community: state().communities.find((c) => c.id === row.communityId) ?? null,
  });
  const rowsOf = (list: () => Row[], where: Row | undefined) =>
    list().filter((r) => (where ? matches(r, where, join) : true));
  const eventsOf = (where: Row | undefined) => rowsOf(() => state().events, where).map(withRelations);
  const joined = (list: () => Row[], where: Row | undefined) =>
    rowsOf(list, where).map((r) => ({
      ...r,
      user: userFor(r.userId),
      event: withRelations(state().events.find((e) => e.id === r.eventId) ?? {}),
    }));
  const first = <T>(rows: T[]): T | null => rows[0] ?? null;
  const updateMany =
    (list: () => Row[]) =>
    async ({ where, data }: { where: Row; data: Row }) => {
      const hit = rowsOf(list, where);
      for (const r of hit) Object.assign(r, data);
      return { count: hit.length };
    };

  return {
    event: {
      findMany: async ({ where }: { where?: Row }) => eventsOf(where),
      findFirst: async ({ where }: { where?: Row }) => first(eventsOf(where)),
      findUnique: async ({ where }: { where: Row }) => first(eventsOf(where)),
      count: async ({ where }: { where?: Row }) => eventsOf(where).length,
      updateMany: updateMany(() => state().events),
    },
    eventUpdate: {
      findMany: async ({ where }: { where?: Row }) => joined(() => state().updates, where),
      findFirst: async ({ where }: { where?: Row }) => first(joined(() => state().updates, where)),
      findUnique: async ({ where }: { where: Row }) => first(joined(() => state().updates, where)),
      updateMany: updateMany(() => state().updates),
    },
    rsvp: {
      findMany: async ({ where }: { where?: Row }) => joined(() => state().rsvps, where),
      findFirst: async ({ where }: { where?: Row }) => first(joined(() => state().rsvps, where)),
      findUnique: async ({ where }: { where: Row }) => {
        const key = where.eventId_userId_occurrenceAt as Row | undefined;
        return first(rowsOf(() => state().rsvps, key ?? where));
      },
      count: async ({ where }: { where?: Row }) => rowsOf(() => state().rsvps, where).length,
      groupBy: async ({ where }: { where?: Row }) => {
        const counts = new Map<string, number>();
        for (const r of rowsOf(() => state().rsvps, where)) {
          const key = `${String(r.eventId)}|${String(r.status)}`;
          counts.set(key, (counts.get(key) ?? 0) + 1);
        }
        return [...counts].map(([key, n]) => {
          const [eventId, status] = key.split('|');
          return { eventId, status, _count: { _all: n } };
        });
      },
    },
    eventInvite: {
      findMany: async ({ where }: { where?: Row }) => joined(() => state().invites, where),
      count: async ({ where }: { where?: Row }) => rowsOf(() => state().invites, where).length,
    },
    eventCohost: {
      findMany: async ({ where }: { where?: Row }) =>
        rowsOf(() => state().cohosts, where).map((c) => ({ ...c, user: userFor(c.userId) })),
      count: async ({ where }: { where?: Row }) => rowsOf(() => state().cohosts, where).length,
    },
    eventOccurrenceOverride: { findMany: async () => [] },
    calendarFeed: { findUnique: async () => null },
    community: {
      findUnique: async ({ where }: { where: Row }) => {
        const c = state().communities.find((x) => x.id === where.id);
        return c ? { ...c, members: [] } : null;
      },
    },
    communityMember: {
      findMany: async ({ where }: { where?: Row }) => rowsOf(() => state().members, where),
    },
    user: { findMany: async () => [] },
    userBlock: { findMany: async () => [] },
    availabilityPollResponse: { findMany: async () => [] },
  };
}

/** A member event with every column the readers select. */
export function eventRow(over: Row = {}): Row {
  return {
    id: 'ev1',
    owner: 'USER',
    kind: 'event',
    hostId: 'host',
    communityId: null,
    title: 'Board game afternoon',
    description: 'Bring a game',
    href: null,
    startsAt: new Date(Date.now() + 3 * 86_400_000),
    endsAt: null,
    venueKind: 'URL',
    venueRef: 'https://example.com/room',
    capacity: null,
    visibility: 'PUBLIC',
    canceledAt: null,
    moderatedAt: null,
    recurrence: null,
    recurUntil: null,
    recurTz: null,
    rotatingHostIds: [],
    meta: {},
    pollId: null,
    createdAt: new Date('2026-12-01T00:00:00Z'),
    ...over,
  };
}

export const REMOVED_AT = new Date('2026-12-05T12:00:00Z');
