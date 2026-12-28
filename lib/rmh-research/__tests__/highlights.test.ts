/**
 * The highlights routes (user data): marking a passage in an unsaved paper saves it first, a source that does not
 * answer writes nothing, the quotas hold, another member's highlight is out of reach, and the list is bounded. The
 * client and the paper sources are stand-ins; the handlers, schemas and database calls are the real ones.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { relationsOf } from '@/lib/db/schema-facts';

const db = vi.hoisted(() => ({
  savedFindUnique: vi.fn(),
  hlCount: vi.fn(),
  hlCreate: vi.fn(),
  hlFindMany: vi.fn(),
  hlUpdateMany: vi.fn(),
  hlFindFirst: vi.fn(),
  hlDeleteMany: vi.fn(),
  saveWork: vi.fn(),
  fullWork: vi.fn(),
}));

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    researchSavedWork: { findUnique: db.savedFindUnique },
    researchHighlight: {
      count: db.hlCount,
      create: db.hlCreate,
      findMany: db.hlFindMany,
      updateMany: db.hlUpdateMany,
      findFirst: db.hlFindFirst,
      deleteMany: db.hlDeleteMany,
    },
  },
}));
vi.mock('@/lib/auth', () => ({
  auth: { api: { getSession: vi.fn(async () => ({ user: { id: 'u1' }, session: { id: 's1', userId: 'u1' } })) } },
}));
vi.mock('@/lib/rmh-research/scholar/service.server', () => ({ fullWork: db.fullWork }));
vi.mock('@/lib/rmh-research/library/library.server', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/lib/rmh-research/library/library.server')>()),
  saveWork: db.saveWork,
}));

const { route } = await import('@/lib/rmh-research/api/research.highlights.server');
const { ScholarSourceError } = await import('@/lib/rmh-research/scholar/openalex.server');

const BODY = {
  work: 'W2045435533',
  page: 3,
  startOffset: 120,
  endPage: 3,
  endOffset: 160,
  exact: 'Cas9 can be programmed with a single RNA',
  prefix: 'we show that ',
  suffix: ' to cleave',
  origin: 'member',
};

const ROW = {
  id: 'clx0hl0000001',
  userId: 'u1',
  savedWorkId: 'saved-1',
  page: 3,
  startOffset: 120,
  endPage: 3,
  endOffset: 160,
  exact: BODY.exact,
  prefix: BODY.prefix,
  suffix: BODY.suffix,
  section: null,
  origin: 'member',
  tag: 'none',
  note: '',
  createdAt: new Date('2026-12-14T01:00:00Z'),
  updatedAt: new Date('2026-12-14T01:00:00Z'),
};

function req(method: string, body?: unknown, query = ''): Request {
  return new Request(`https://rmhstudios.com/api/research/highlights${query}`, {
    method,
    headers: { cookie: 'better-auth.session_token=t', 'x-forwarded-for': '203.0.113.40', 'content-type': 'application/json' },
    ...(body ? { body: JSON.stringify(body) } : {}),
  });
}

const call = (method: 'GET' | 'POST' | 'PATCH' | 'DELETE', body?: unknown, query?: string) =>
  route.handlers[method]!({ request: req(method, body, query), params: {} });

beforeEach(() => {
  for (const fn of Object.values(db)) fn.mockReset();
  db.hlCount.mockResolvedValue(0);
  db.hlCreate.mockResolvedValue(ROW);
});

describe('POST /api/research/highlights', () => {
  it('writes into a paper already saved, without asking the sources', async () => {
    db.savedFindUnique.mockResolvedValue({ id: 'saved-1', workId: 'W2045435533' });
    const res = await call('POST', BODY);
    expect(res.status).toBe(200);
    expect(res.headers.get('cache-control')).toBe('private, no-store');
    const body = (await res.json()) as { saved: boolean; item: { workId: string } };
    expect(body.saved).toBe(false);
    expect(body.item.workId).toBe('W2045435533');
    expect(db.fullWork).not.toHaveBeenCalled();
    expect(db.hlCreate).toHaveBeenCalledWith({
      data: expect.objectContaining({ userId: 'u1', savedWorkId: 'saved-1', origin: 'member', tag: 'none', note: '' }),
    });
  });

  it('saves an unsaved paper through the library first, and says so', async () => {
    db.savedFindUnique.mockResolvedValueOnce(null).mockResolvedValueOnce({ id: 'saved-2', workId: 'W2045435533' });
    db.fullWork.mockResolvedValue({ id: 'W2045435533' });
    db.saveWork.mockResolvedValue({ ok: true, item: { workId: 'W2045435533' } });
    const res = await call('POST', BODY);
    expect(res.status).toBe(200);
    expect(((await res.json()) as { saved: boolean }).saved).toBe(true);
    expect(db.saveWork).toHaveBeenCalledWith('u1', { id: 'W2045435533' });
    expect(db.hlCreate).toHaveBeenCalledWith({ data: expect.objectContaining({ savedWorkId: 'saved-2' }) });
  });

  it('writes nothing when the sources do not answer', async () => {
    db.savedFindUnique.mockResolvedValue(null);
    db.fullWork.mockRejectedValue(new ScholarSourceError('openalex', 503, 'down'));
    const res = await call('POST', BODY);
    expect(res.status).toBe(502);
    expect(res.headers.get('cache-control')).toBe('private, no-store');
    expect(db.saveWork).not.toHaveBeenCalled();
    expect(db.hlCreate).not.toHaveBeenCalled();
  });

  it('404 for a paper no index knows', async () => {
    db.savedFindUnique.mockResolvedValue(null);
    db.fullWork.mockResolvedValue(null);
    expect((await call('POST', BODY)).status).toBe(404);
    expect(db.hlCreate).not.toHaveBeenCalled();
  });

  it('413 at the paper and member quotas, and when the library is full', async () => {
    db.savedFindUnique.mockResolvedValue({ id: 'saved-1', workId: 'W2045435533' });
    db.hlCount.mockResolvedValueOnce(2000).mockResolvedValueOnce(2000);
    let res = await call('POST', BODY);
    expect(res.status).toBe(413);
    expect(await res.json()).toMatchObject({ code: 'QUOTA_EXCEEDED', scope: 'research-highlights-paper', limit: 2000 });

    db.hlCount.mockResolvedValueOnce(10).mockResolvedValueOnce(20_000);
    res = await call('POST', BODY);
    expect(res.status).toBe(413);
    expect(await res.json()).toMatchObject({ scope: 'research-highlights', limit: 20_000 });

    db.savedFindUnique.mockReset().mockResolvedValue(null);
    db.fullWork.mockResolvedValue({ id: 'W2045435533' });
    db.saveWork.mockResolvedValue({ ok: false, reason: 'full' });
    res = await call('POST', BODY);
    expect(res.status).toBe(413);
    expect(await res.json()).toMatchObject({ scope: 'research-library' });
    expect(db.hlCreate).not.toHaveBeenCalled();
  });

  it('refuses a malformed passage before touching the database', async () => {
    expect((await call('POST', { ...BODY, exact: 'ab' })).status).toBe(400);
    expect(db.savedFindUnique).not.toHaveBeenCalled();
  });
});

describe('the other methods', () => {
  it('lists a paper with a bounded read, by the member and the saved row', async () => {
    db.savedFindUnique.mockResolvedValue({ id: 'saved-1' });
    db.hlFindMany.mockResolvedValue([ROW]);
    const res = await call('GET', undefined, '?work=W2045435533');
    expect(res.status).toBe(200);
    expect(db.hlFindMany).toHaveBeenCalledWith(expect.objectContaining({ where: { userId: 'u1', savedWorkId: 'saved-1' }, take: 2000 }));
  });

  it('lists nothing for a paper the member has not saved', async () => {
    db.savedFindUnique.mockResolvedValue(null);
    const res = await call('GET', undefined, '?work=W2045435533');
    expect(await res.json()).toEqual({ items: [] });
    expect(db.hlFindMany).not.toHaveBeenCalled();
  });

  it('another member’s highlight: update 404, delete removes nothing', async () => {
    db.hlUpdateMany.mockResolvedValue({ count: 0 });
    const res = await call('PATCH', { id: 'clx0other00001', note: 'mine now' });
    expect(res.status).toBe(404);
    expect(db.hlUpdateMany).toHaveBeenCalledWith({ where: { id: 'clx0other00001', userId: 'u1' }, data: { note: 'mine now' } });

    db.hlDeleteMany.mockResolvedValue({ count: 0 });
    const del = await call('DELETE', undefined, '?id=clx0other00001');
    expect(await del.json()).toEqual({ removed: false });
    expect(db.hlDeleteMany).toHaveBeenCalledWith({ where: { id: 'clx0other00001', userId: 'u1' } });
  });
});

describe('schema', () => {
  it('a highlight is deleted with its saved paper and with the member (cascade)', () => {
    const relations = relationsOf('researchHighlight');
    expect(relations).toContainEqual({
      name: 'savedWork',
      target: 'researchSavedWork',
      many: false,
      fields: ['savedWorkId'],
      to: ['id'],
      onDelete: 'cascade',
    });
    expect(relations).toContainEqual({
      name: 'user',
      target: 'user',
      many: false,
      fields: ['userId'],
      to: ['id'],
      onDelete: 'cascade',
    });
  });
});
