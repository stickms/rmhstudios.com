/**
 * The party journal holds its promises (sprint 17, feature 02): only the game master writes; a removed or blocked
 * member reads nothing; the 500-entry cap and the single pin are checked in one transaction behind the party's lock; a
 * game master under a `comment` timeout is refused; a taken-down entry is absent for players and marked for the game
 * master; a new entry tells every other member once; the export and the erasure cover the member's own entries.
 *
 * Prisma is an in-memory fake that understands the `where` and `orderBy` shapes the module uses, wrapped in
 * `shapeChecked` so a query the real schema would reject fails here too; every body goes through `assertJsonSafe`.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { assertJsonSafe } from '@/lib/db/query-shape';

interface Entry {
  id: string;
  partyId: string;
  authorId: string;
  title: string;
  body: string;
  sessionOn: string | null;
  pinned: boolean;
  createdAt: Date;
  updatedAt: Date;
  moderatedAt: Date | null;
}

const store = vi.hoisted(() => ({
  parties: [] as { id: string; ownerId: string; name: string }[],
  members: [] as { partyId: string; userId: string }[],
  users: [] as { id: string; bannedUntil: Date | null }[],
  blocks: [] as { blockerId: string; blockedId: string }[],
  entries: [] as unknown[],
  /** Ordered record of the lock and the cap read, to prove the lock comes first and both share one transaction. */
  log: [] as string[],
  seq: 0,
  clock: 1_800_000_000_000,
}));
const notify = vi.hoisted(() => vi.fn(async (_input: Record<string, unknown>) => true));
const restricted = vi.hoisted(() => ({ response: null as Response | null }));
const session = vi.hoisted(() => ({ userId: 'gm' }));
const fakeDb = vi.hoisted(() => ({ current: null as unknown }));

type Where = Record<string, unknown>;

const cmp = (a: unknown, b: unknown): number => {
  const x = a instanceof Date ? a.getTime() : a;
  const y = b instanceof Date ? b.getTime() : b;
  return (x as number) < (y as number) ? -1 : (x as number) > (y as number) ? 1 : 0;
};

function matches(row: Record<string, unknown>, where: Where | undefined): boolean {
  if (!where) return true;
  return Object.entries(where).every(([key, want]) => {
    if (key === 'OR') return (want as Where[]).some((w) => matches(row, w));
    if (key === 'AND') return (want as Where[]).every((w) => matches(row, w));
    if (key === 'members') {
      const some = (want as { some: Where }).some;
      return store.members.some((m) => m.partyId === row.id && matches(m as never, some));
    }
    if (key === 'party') {
      const p = store.parties.find((x) => x.id === row.partyId);
      return !!p && matches(p as never, want as Where);
    }
    const have = row[key];
    if (want === null) return have === null;
    if (want instanceof Date) return have instanceof Date && have.getTime() === want.getTime();
    if (want && typeof want === 'object') {
      const op = want as Record<string, unknown>;
      if ('lt' in op) return have !== null && cmp(have, op.lt) < 0;
      if ('not' in op) return op.not === null ? have !== null : have !== op.not;
      if ('in' in op) return (op.in as unknown[]).includes(have);
      if ('notIn' in op) return !(op.notIn as unknown[]).includes(have);
    }
    return have === want;
  });
}

type OrderKey = Record<string, 'asc' | 'desc' | { sort: 'asc' | 'desc'; nulls?: 'first' | 'last' }>;

function sortRows(rows: Entry[], orderBy: OrderKey[] | undefined): Entry[] {
  if (!orderBy) return rows;
  return [...rows].sort((a, b) => {
    for (const key of orderBy) {
      const [field, spec] = Object.entries(key)[0]!;
      const dir = typeof spec === 'string' ? spec : spec.sort;
      const nulls = typeof spec === 'string' ? (dir === 'desc' ? 'first' : 'last') : (spec.nulls ?? 'first');
      const av = (a as never as Record<string, unknown>)[field];
      const bv = (b as never as Record<string, unknown>)[field];
      if (av === null || bv === null) {
        if (av === bv) continue;
        const aFirst = nulls === 'first';
        return av === null ? (aFirst ? -1 : 1) : aFirst ? 1 : -1;
      }
      const c = cmp(av, bv);
      if (c !== 0) return dir === 'desc' ? -c : c;
    }
    return 0;
  });
}

const rows = () => store.entries as Entry[];
const partyOf = (id: string) => store.parties.find((p) => p.id === id);

const db = {
  rmhCharacterParty: {
    findFirst: async ({ where }: { where: Where }) => store.parties.find((p) => matches(p as never, where)) ?? null,
  },
  rmhCharacterPartyMember: {
    findMany: async ({ where }: { where: Where }) => store.members.filter((m) => matches(m as never, where)),
  },
  user: {
    findUnique: async ({ where }: { where: { id: string } }) => store.users.find((u) => u.id === where.id) ?? null,
  },
  userBlock: {
    findFirst: async ({ where }: { where: { OR: { blockerId: string; blockedId: string }[] } }) =>
      store.blocks.find((b) => where.OR.some((w) => w.blockerId === b.blockerId && w.blockedId === b.blockedId)) ??
      null,
  },
  rmhCharacterPartyJournalEntry: {
    count: async ({ where }: { where: Where }) => {
      store.log.push('count');
      return rows().filter((r) => matches(r as never, where)).length;
    },
    create: async ({ data }: { data: Partial<Entry> }) => {
      store.log.push('create');
      const now = new Date(store.clock++);
      const row: Entry = {
        id: `e${++store.seq}`,
        partyId: '',
        authorId: '',
        title: '',
        body: '',
        sessionOn: null,
        pinned: false,
        createdAt: now,
        updatedAt: now,
        moderatedAt: null,
        ...data,
      };
      store.entries.push(row);
      return { ...row };
    },
    updateMany: async ({ where, data }: { where: Where; data: Partial<Entry> }) => {
      store.log.push('updateMany');
      const hit = rows().filter((r) => matches(r as never, where));
      for (const r of hit) Object.assign(r, data, { updatedAt: new Date(store.clock++) });
      return { count: hit.length };
    },
    deleteMany: async ({ where }: { where: Where }) => {
      const hit = rows().filter((r) => matches(r as never, where));
      store.entries = rows().filter((r) => !hit.includes(r));
      return { count: hit.length };
    },
    findFirst: async ({ where }: { where: Where }) => {
      const r = rows().find((x) => matches(x as never, where));
      return r ? { ...r } : null;
    },
    findUnique: async ({ where }: { where: { id: string } }) => {
      const r = rows().find((x) => x.id === where.id);
      return r ? { ...r } : null;
    },
    findMany: async ({ where, orderBy, take }: { where: Where; orderBy?: OrderKey[]; take?: number }) => {
      const hit = sortRows(
        rows().filter((r) => matches(r as never, where)),
        orderBy,
      );
      return hit.slice(0, take ?? hit.length).map((r) => ({
        ...r,
        party: { name: partyOf(r.partyId)?.name ?? '' },
        author: { id: r.authorId, name: `Name ${r.authorId}`, image: null, username: null, handle: null },
      }));
    },
  },
  $executeRaw: async (_strings: TemplateStringsArray, ...values: unknown[]) => {
    store.log.push(`lock:${String(values[0])}`);
    return 1;
  },
  $transaction: async (fn: (tx: unknown) => unknown) => {
    store.log.push('tx');
    return fn(db);
  },
};

// The fake is built below the mock, so the client is resolved on first use (the factory runs while imports load).
const checked = vi.hoisted(() => ({ client: null as Record<string, unknown> | null }));
vi.mock('@/lib/prisma.server', async () => {
  const { shapeChecked } = await import('@/lib/db/query-shape');
  return {
    prisma: new Proxy(
      {},
      {
        get: (_t, key: string) => {
          checked.client ??= shapeChecked(fakeDb.current as object) as Record<string, unknown>;
          return checked.client[key];
        },
      },
    ),
  };
});
fakeDb.current = db;
vi.mock('@/lib/notifications.server', () => ({ createNotification: notify }));
vi.mock('@/lib/games/thread-notices.server', () => ({
  reachableRecipients: async (actor: string, ids: string[]) => ids.filter((id) => id !== actor),
}));
vi.mock('@/lib/auth', () => ({
  auth: { api: { getSession: async () => ({ user: { id: session.userId } }) } },
}));
vi.mock('@/lib/moderation/restrictions.server', () => ({ restrictionResponse: async () => restricted.response }));

import { JOURNAL_MAX_ENTRIES, JOURNAL_PAGE } from '../journal';
import {
  createJournalEntry,
  deleteJournalEntry,
  exportPartyJournal,
  journalPreviews,
  journalReadableBy,
  journalReportAuthor,
  journalTargets,
  listJournal,
  takeDownJournalEntry,
  updateJournalEntry,
} from '../journal.server';
import { route as listRoute } from '../../api/rmhcharacters.parties.$id.journal.server';
import { route as oneRoute } from '../../api/rmhcharacters.parties.$id.journal.$entryId.server';

const input = (over: Partial<Parameters<typeof createJournalEntry>[2]> = {}) => ({
  title: 'Session 1',
  body: 'We met in a tavern.',
  ...over,
});

function addEntry(over: Partial<Entry> = {}): Entry {
  const at = new Date(store.clock++);
  const row: Entry = {
    id: `e${++store.seq}`,
    partyId: 'p1',
    authorId: 'gm',
    title: 'T',
    body: 'B',
    sessionOn: null,
    pinned: false,
    createdAt: at,
    updatedAt: at,
    moderatedAt: null,
    ...over,
  };
  store.entries.push(row);
  return row;
}

beforeEach(() => {
  store.parties = [{ id: 'p1', ownerId: 'gm', name: 'The Lost Mine' }];
  store.members = [
    { partyId: 'p1', userId: 'gm' },
    { partyId: 'p1', userId: 'ann' },
    { partyId: 'p1', userId: 'bob' },
  ];
  store.users = ['gm', 'ann', 'bob', 'stranger'].map((id) => ({ id, bannedUntil: null }));
  store.blocks = [];
  store.entries = [];
  store.log = [];
  store.seq = 0;
  store.clock = 1_800_000_000_000;
  notify.mockClear();
  restricted.response = null;
  session.userId = 'gm';
});

describe('who writes', () => {
  it('lets the game master write, and refuses a player (403), a stranger (404) and a banned game master', async () => {
    const made = await createJournalEntry('gm', 'p1', input());
    expect(made.ok).toBe(true);
    expect(rows()).toHaveLength(1);
    expect(rows()[0]?.authorId).toBe('gm');

    expect(await createJournalEntry('ann', 'p1', input())).toEqual({ ok: false, code: 'FORBIDDEN' });
    expect(await createJournalEntry('stranger', 'p1', input())).toEqual({ ok: false, code: 'NOT_FOUND' });
    store.users.find((u) => u.id === 'gm')!.bannedUntil = new Date(Date.now() + 86_400_000);
    expect(await createJournalEntry('gm', 'p1', input())).toEqual({ ok: false, code: 'NOT_FOUND' });
    expect(rows()).toHaveLength(1);
  });

  it('refuses a player’s edit, pin and delete and leaves the entry as it was', async () => {
    const e = addEntry({ title: 'Original' });
    expect(await updateJournalEntry('ann', 'p1', e.id, { title: 'Hacked' })).toEqual({ ok: false, code: 'FORBIDDEN' });
    expect(await updateJournalEntry('ann', 'p1', e.id, { pinned: true })).toEqual({ ok: false, code: 'FORBIDDEN' });
    expect(await deleteJournalEntry('ann', 'p1', e.id)).toEqual({ ok: false, code: 'FORBIDDEN' });
    expect(await deleteJournalEntry('stranger', 'p1', e.id)).toEqual({ ok: false, code: 'NOT_FOUND' });
    expect(rows()).toHaveLength(1);
    expect(rows()[0]?.title).toBe('Original');
    expect(rows()[0]?.pinned).toBe(false);
  });

  it('never writes under another party’s id: an entry of one party is not editable through another', async () => {
    store.parties.push({ id: 'p2', ownerId: 'gm', name: 'Other' });
    const e = addEntry({ partyId: 'p1' });
    expect(await updateJournalEntry('gm', 'p2', e.id, { title: 'x' })).toEqual({ ok: false, code: 'NOT_FOUND' });
    expect(await deleteJournalEntry('gm', 'p2', e.id)).toEqual({ ok: false, code: 'NOT_FOUND' });
  });
});

describe('who reads', () => {
  it('shows members the entries and a removed member nothing, at once', async () => {
    addEntry({ title: 'Visible' });
    const seen = await listJournal('ann', 'p1');
    expect(seen?.entries.map((e) => e.title)).toEqual(['Visible']);
    expect(seen?.canWrite).toBe(false);
    assertJsonSafe(seen);

    store.members = store.members.filter((m) => m.userId !== 'ann');
    expect(await listJournal('ann', 'p1')).toBeNull();
    expect(await listJournal('stranger', 'p1')).toBeNull();
    expect(await journalReadableBy(rows()[0]!.id, 'ann')).toBe(false);
  });

  it('shuts out a banned member and one blocked either way with the game master', async () => {
    addEntry();
    store.blocks = [{ blockerId: 'bob', blockedId: 'gm' }];
    expect(await listJournal('bob', 'p1')).toBeNull();
    store.blocks = [{ blockerId: 'gm', blockedId: 'bob' }];
    expect(await listJournal('bob', 'p1')).toBeNull();
    store.blocks = [];
    store.users.find((u) => u.id === 'bob')!.bannedUntil = new Date(Date.now() + 86_400_000);
    expect(await listJournal('bob', 'p1')).toBeNull();
    expect(await listJournal('ann', 'p1')).not.toBeNull();
  });

  it('answers a malformed cursor with nothing', async () => {
    expect(await listJournal('ann', 'p1', 'not-a-cursor')).toBeNull();
  });
});

describe('taken-down entries', () => {
  it('are absent for players (in the query) and marked, without text, for the game master', async () => {
    addEntry({ title: 'Kept' });
    const gone = addEntry({ title: 'Secret words', body: 'Secret body', moderatedAt: new Date(store.clock++) });
    const asPlayer = await listJournal('ann', 'p1');
    expect(asPlayer?.entries.map((e) => e.title)).toEqual(['Kept']);
    expect(JSON.stringify(asPlayer)).not.toContain('Secret');

    const asGm = await listJournal('gm', 'p1');
    const removed = asGm?.entries.find((e) => e.id === gone.id);
    expect(removed).toMatchObject({ removed: true, title: '', body: '' });
    expect(JSON.stringify(asGm)).not.toContain('Secret');
    assertJsonSafe(asGm);
  });

  it('hide a taken-down pinned entry from players too', async () => {
    addEntry({ title: 'Pinned and removed', pinned: true, moderatedAt: new Date(store.clock++) });
    expect((await listJournal('ann', 'p1'))?.pinned).toBeNull();
    expect((await listJournal('gm', 'p1'))?.pinned).toMatchObject({ removed: true });
  });

  it('cannot be edited, but can be deleted to free a place', async () => {
    const e = addEntry({ moderatedAt: new Date(store.clock++) });
    expect(await updateJournalEntry('gm', 'p1', e.id, { title: 'again' })).toEqual({ ok: false, code: 'NOT_FOUND' });
    expect(rows()[0]?.title).toBe('T');
    expect(await deleteJournalEntry('gm', 'p1', e.id)).toEqual({ ok: true, value: true });
  });

  it('is stamped once by a takedown (a second decision keeps the first stamp) and cannot be reported again', async () => {
    const e = addEntry();
    expect(await journalReportAuthor(e.id)).toBe('gm');
    const first = new Date(1_900_000_000_000);
    expect(await takeDownJournalEntry(e.id, first)).toBe(true);
    expect(await takeDownJournalEntry(e.id, new Date(2_000_000_000_000))).toBe(false);
    expect(rows()[0]?.moderatedAt).toEqual(first);
    expect(await journalReportAuthor(e.id)).toBeNull();
    expect(await journalReadableBy(e.id, 'ann')).toBe(false);
    expect(await journalReportAuthor('missing')).toBeNull();
  });
});

describe('the cap', () => {
  it('refuses the 501st entry, with the cap in the refusal', async () => {
    for (let i = 0; i < JOURNAL_MAX_ENTRIES; i++) addEntry();
    expect(await createJournalEntry('gm', 'p1', input())).toEqual({ ok: false, code: 'PARTY_JOURNAL_LIMIT' });
    expect(rows()).toHaveLength(JOURNAL_MAX_ENTRIES);
    expect(notify).not.toHaveBeenCalled();
  });

  it('takes the party’s lock before it counts, in the same transaction as the write', async () => {
    await createJournalEntry('gm', 'p1', input({ pinned: true }));
    const at = (needle: string) => store.log.findIndex((l) => l.startsWith(needle));
    expect(store.log).toContain('lock:party-journal:p1');
    expect(at('tx')).toBeLessThan(at('lock:'));
    expect(at('lock:')).toBeLessThan(at('count'));
    expect(at('count')).toBeLessThan(at('updateMany'));
    expect(at('updateMany')).toBeLessThan(at('create'));
  });

  it('counts a taken-down entry against the cap, and only this party’s entries', async () => {
    store.parties.push({ id: 'p2', ownerId: 'gm', name: 'Other' });
    for (let i = 0; i < JOURNAL_MAX_ENTRIES; i++) addEntry({ partyId: 'p2' });
    // Another party being full does not stop this one.
    expect((await createJournalEntry('gm', 'p1', input())).ok).toBe(true);
    for (let i = 0; i < JOURNAL_MAX_ENTRIES - 2; i++) addEntry();
    addEntry({ moderatedAt: new Date(store.clock++) });
    expect(rows().filter((r) => r.partyId === 'p1')).toHaveLength(JOURNAL_MAX_ENTRIES);
    expect(await createJournalEntry('gm', 'p1', input())).toEqual({ ok: false, code: 'PARTY_JOURNAL_LIMIT' });
  });
});

describe('the pin', () => {
  const pinned = () =>
    rows()
      .filter((r) => r.pinned)
      .map((r) => r.id);

  it('keeps one pinned entry however it is set', async () => {
    const a = await createJournalEntry('gm', 'p1', input({ title: 'A', pinned: true }));
    const b = await createJournalEntry('gm', 'p1', input({ title: 'B', pinned: true }));
    if (!a.ok || !b.ok) throw new Error('create failed');
    expect(pinned()).toEqual([b.value.id]);
    const again = await updateJournalEntry('gm', 'p1', a.value.id, { pinned: true });
    expect(again.ok).toBe(true);
    expect(pinned()).toEqual([a.value.id]);
    await updateJournalEntry('gm', 'p1', a.value.id, { pinned: false });
    expect(pinned()).toEqual([]);
  });

  it('does not unpin another entry when the pinned entry does not exist', async () => {
    const a = addEntry({ pinned: true });
    expect(await updateJournalEntry('gm', 'p1', 'missing', { pinned: true })).toEqual({ ok: false, code: 'NOT_FOUND' });
    expect(pinned()).toEqual([a.id]);
  });

  it('leads the first page and is never repeated in the list', async () => {
    const a = addEntry({ title: 'Old', sessionOn: '2026-01-01', pinned: true });
    addEntry({ title: 'New', sessionOn: '2026-12-01' });
    const first = await listJournal('ann', 'p1');
    expect(first?.pinned?.id).toBe(a.id);
    expect(first?.entries.map((e) => e.title)).toEqual(['New']);
  });
});

describe('ordering and paging', () => {
  it('lists newest session first, undated last, and pages without a repeat or a gap', async () => {
    const total = JOURNAL_PAGE + 20;
    for (let i = 0; i < total; i++) {
      const day =
        i % 7 === 0 ? null : `2026-${String(1 + (i % 12)).padStart(2, '0')}-${String(1 + (i % 28)).padStart(2, '0')}`;
      addEntry({ title: `E${i}`, sessionOn: day });
    }
    const seen: string[] = [];
    let after: string | undefined;
    let pages = 0;
    do {
      const page = await listJournal('ann', 'p1', after);
      if (!page) throw new Error('no page');
      assertJsonSafe(page);
      seen.push(...page.entries.map((e) => e.id));
      after = page.next ?? undefined;
      pages++;
    } while (after);
    expect(pages).toBe(2);
    expect(new Set(seen).size).toBe(total);
    const order = seen.map((id) => rows().find((r) => r.id === id)!);
    for (let i = 1; i < order.length; i++) {
      const a = order[i - 1]!;
      const b = order[i]!;
      if (a.sessionOn === null) expect(b.sessionOn).toBeNull();
    }
    const dated = order.filter((r) => r.sessionOn !== null).map((r) => r.sessionOn!);
    expect(dated).toEqual([...dated].sort().reverse());
  });
});

describe('notices', () => {
  it('tells every other member once, keyed so a second unread entry refreshes the first', async () => {
    const made = await createJournalEntry('gm', 'p1', input({ title: 'The heist' }));
    expect(made.ok).toBe(true);
    const calls = notify.mock.calls.map((c) => c[0]);
    expect(calls.map((c) => c.userId).sort()).toEqual(['ann', 'bob']);
    for (const c of calls) {
      expect(c).toMatchObject({
        type: 'SYSTEM',
        entityType: 'party_journal',
        entityId: 'p1',
        dedupeUnread: true,
        link: '/rmhcharacters#p=p1&journal',
      });
      expect(c.preview).toMatchObject({
        key: 'party-journal-entry',
        params: { party: 'The Lost Mine', title: 'The heist' },
      });
    }
  });

  it('never tells anyone about an edit, a pin or a delete', async () => {
    const e = addEntry();
    await updateJournalEntry('gm', 'p1', e.id, { title: 'Edited', pinned: true });
    await deleteJournalEntry('gm', 'p1', e.id);
    expect(notify).not.toHaveBeenCalled();
  });

  it('keeps the entry when the notice fails', async () => {
    notify.mockRejectedValueOnce(new Error('push down'));
    const err = vi.spyOn(console, 'error').mockImplementation(() => undefined);
    expect((await createJournalEntry('gm', 'p1', input())).ok).toBe(true);
    expect(rows()).toHaveLength(1);
    err.mockRestore();
  });
});

describe('reports, previews and the export', () => {
  it('lets a member who may sit at the table read an entry to report it, and nobody else', async () => {
    const e = addEntry();
    expect(await journalReadableBy(e.id, 'ann')).toBe(true);
    expect(await journalReadableBy(e.id, 'stranger')).toBe(false);
    expect(await journalReadableBy('missing', 'ann')).toBe(false);
  });

  it('shows a moderator the words whatever the state, and a reporter only what they may still read', async () => {
    const live = addEntry({ title: 'Live', body: 'Hello' });
    const gone = addEntry({ title: 'Gone', body: 'Bye', moderatedAt: new Date(store.clock++) });
    const previews = await journalPreviews([live.id, gone.id]);
    expect(previews.get(gone.id)).toContain('Bye');
    expect(previews.get(live.id)).toContain('"The Lost Mine"');
    const targets = await journalTargets('ann', [live.id, gone.id], []);
    expect(targets).toEqual([{ id: live.id, title: 'Live', href: '/rmhcharacters#p=p1&journal' }]);
    expect(await journalTargets('ann', [live.id], ['gm'])).toEqual([]);
    expect(await journalTargets('stranger', [live.id], [])).toEqual([]);
  });

  it('exports the member’s own entries with the party’s name, and no one else’s', async () => {
    addEntry({ title: 'Mine', sessionOn: '2026-05-05' });
    addEntry({ title: 'Theirs', authorId: 'other' });
    const out = await exportPartyJournal('gm');
    assertJsonSafe(out);
    expect(out).toHaveLength(1);
    expect(out[0]).toMatchObject({ partyName: 'The Lost Mine', title: 'Mine', sessionOn: '2026-05-05', pinned: false });
  });
});

describe('the routes', () => {
  type Handler = (a: { request: Request; params: Record<string, string> }) => Promise<Response>;
  const handler = (r: unknown, m: string) => (r as { handlers: Record<string, Handler> }).handlers[m]!;
  let ip = 0;
  const req = (method: string, body?: unknown) =>
    new Request('https://rmhstudios.com/api/rmhcharacters/parties/p1/journal', {
      method,
      headers: {
        cookie: 'better-auth.session_token=x',
        'content-type': 'application/json',
        'cf-connecting-ip': `10.7.0.${ip++ % 250}`,
      },
      ...(body !== undefined ? { body: JSON.stringify(body) } : {}),
    });

  it('answers a read uncached, 404 to a stranger, and writes only for the game master', async () => {
    addEntry();
    session.userId = 'ann';
    const ok = await handler(listRoute, 'GET')({ request: req('GET'), params: { id: 'p1' } });
    expect(ok.status).toBe(200);
    expect(ok.headers.get('Cache-Control')).toBe('private, no-store');
    expect(assertJsonSafe(await ok.json())).toBeUndefined();

    const post = (userId: string) => {
      session.userId = userId;
      return handler(listRoute, 'POST')({ request: req('POST', { title: 'New', body: 'Text' }), params: { id: 'p1' } });
    };
    expect((await post('ann')).status).toBe(403);
    expect((await post('stranger')).status).toBe(404);
    const made = await post('gm');
    expect(made.status).toBe(201);
    expect(rows()).toHaveLength(2);
  });

  it('refuses a game master under a comment timeout before writing, on create and on edit', async () => {
    const e = addEntry({ title: 'Before' });
    restricted.response = Response.json(
      {
        error: 'This is restricted on your account until x. See Settings, Account status',
        code: 'FEATURE_RESTRICTED_UNTIL',
      },
      { status: 403 },
    );
    session.userId = 'gm';
    const created = await handler(
      listRoute,
      'POST',
    )({
      request: req('POST', { title: 'New', body: 'Text' }),
      params: { id: 'p1' },
    });
    expect(created.status).toBe(403);
    expect(((await created.json()) as { code: string }).code).toBe('FEATURE_RESTRICTED_UNTIL');
    const edited = await handler(
      oneRoute,
      'PATCH',
    )({
      request: req('PATCH', { title: 'After' }),
      params: { id: 'p1', entryId: e.id },
    });
    expect(edited.status).toBe(403);
    expect(rows()).toHaveLength(1);
    expect(rows()[0]?.title).toBe('Before');
    expect(notify).not.toHaveBeenCalled();
    // A timeout does not stop the game master deleting.
    const deleted = await handler(oneRoute, 'DELETE')({ request: req('DELETE'), params: { id: 'p1', entryId: e.id } });
    expect(deleted.status).toBe(200);
  });

  it('answers the cap with the journal-full code and the cap number', async () => {
    for (let i = 0; i < JOURNAL_MAX_ENTRIES; i++) addEntry();
    session.userId = 'gm';
    const res = await handler(
      listRoute,
      'POST',
    )({
      request: req('POST', { title: 'One more', body: 'Text' }),
      params: { id: 'p1' },
    });
    expect(res.status).toBe(409);
    expect(await res.json()).toMatchObject({
      code: 'PARTY_JOURNAL_LIMIT',
      error: 'This journal is full. Delete an entry to write another.',
      max: JOURNAL_MAX_ENTRIES,
    });
  });

  it('refuses an oversized or empty body without writing', async () => {
    session.userId = 'gm';
    const send = (body: unknown) => handler(listRoute, 'POST')({ request: req('POST', body), params: { id: 'p1' } });
    expect((await send({ title: '   ', body: 'x' })).status).toBe(400);
    expect((await send({ title: 'x', body: 'y'.repeat(8001) })).status).toBe(400);
    expect((await send({ title: 'x', body: 'y', sessionOn: '2026-02-30' })).status).toBe(400);
    expect(rows()).toHaveLength(0);
  });
});
