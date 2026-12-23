/** Who may open and change a saved bingo set. */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const db = vi.hoisted(() => {
  const model = () => ({
    findUnique: vi.fn(),
    findFirst: vi.fn(),
    findMany: vi.fn(),
    count: vi.fn(),
    create: vi.fn(),
    updateMany: vi.fn(),
    updateManyAndReturn: vi.fn(),
    deleteMany: vi.fn(),
  });
  return { bingoSet: model(), bingoSetMember: model(), user: model(), $transaction: vi.fn() };
});
const blockedEitherWay = vi.hoisted(() => vi.fn());
const createNotification = vi.hoisted(() => vi.fn());
const getBlockedAuthorIds = vi.hoisted(() => vi.fn());
vi.mock('@/lib/prisma.server', () => ({ prisma: db }));
vi.mock('@/lib/db/advisory-lock.server', () => ({ lockKey: vi.fn() }));
vi.mock('@/lib/moderation/user-block.server', () => ({ blockedEitherWay }));
vi.mock('@/lib/moderation.server', () => ({ getBlockedAuthorIds }));
vi.mock('@/lib/notifications.server', () => ({ createNotification }));

import { DEFAULT_SETUP } from '@/lib/toolbox/bingo';
import type { BingoVisibility } from '@/lib/toolbox/bingo-sets.contract';
import {
  bingoSetReportAuthor,
  createBingoSet,
  endBingoSharing,
  inviteToBingoSet,
  listPublicBingoSets,
  readBingoSet,
  removeFromBingoSet,
  setBingoVisibility,
  updateBingoSet,
} from '@/lib/toolbox/bingo-sets.server';

const id = 'k3m9x2wqpa';
const at = new Date('2027-01-01T00:00:00.000Z');
const row = {
  id,
  userId: 'owner',
  title: 'Trip',
  visibility: 'PRIVATE' as BingoVisibility,
  hidden: false,
  setup: { seed: 'abcd2345' },
  updatedAt: at,
  people: [] as { editor: boolean }[],
  user: { id: 'owner', name: 'Owner Name', bannedUntil: null as Date | null },
  _count: { people: 0 },
};
const setup = { ...DEFAULT_SETUP, title: ' Trip ' };
const EDITOR = { people: [{ editor: true }] };
const VIEWER = { people: [{ editor: false }] };

beforeEach(() => {
  vi.resetAllMocks();
  db.$transaction.mockImplementation((run: (tx: typeof db) => unknown) => run(db));
  blockedEitherWay.mockResolvedValue(false);
  getBlockedAuthorIds.mockResolvedValue([]);
});

describe('opening a set', () => {
  const role = async (patch: Partial<typeof row>, viewer: string | null = 'other') => {
    db.bingoSet.findUnique.mockResolvedValue({ ...row, ...patch });
    const seen = await readBingoSet(id, viewer);
    return seen && seen !== 'unchanged' ? seen.role : null;
  };

  it.each<[BingoVisibility, string | null, string | null, string | null]>([
    // visibility, an invited editor, an invited viewer, anyone
    ['PRIVATE', 'editor', null, null],
    ['INVITED', 'editor', 'viewer', null],
    ['UNLISTED', 'editor', 'viewer', 'viewer'],
    ['PUBLIC', 'editor', 'viewer', 'viewer'],
  ])('%s', async (visibility, editor, viewer, anyone) => {
    expect(await role({ visibility }, 'owner')).toBe('owner');
    expect(await role({ visibility, ...EDITOR })).toBe(editor);
    expect(await role({ visibility, ...VIEWER })).toBe(viewer);
    expect(await role({ visibility })).toBe(anyone);
    expect(await role({ visibility }, null)).toBe(anyone);
  });

  it('closes a removed set, and a banned owner’s, to everyone but the owner', async () => {
    const banned = { ...row.user, bannedUntil: new Date(Date.now() + 1000) };
    for (const patch of [{ hidden: true }, { user: banned }]) {
      expect(await role({ visibility: 'PUBLIC', ...EDITOR, ...patch })).toBeNull();
      expect(await role({ visibility: 'PUBLIC', ...patch }, 'owner')).toBe('owner');
    }
  });

  it('closes a set between two people with a block', async () => {
    blockedEitherWay.mockResolvedValue(true);
    expect(await role({ visibility: 'PUBLIC' })).toBeNull();
    expect(await role({ visibility: 'PUBLIC' }, null)).toBe('viewer');
  });

  it('does not say whose set an unlisted link opens', async () => {
    db.bingoSet.findUnique.mockResolvedValue({ ...row, visibility: 'UNLISTED' });
    expect(await readBingoSet(id, null)).toMatchObject({ role: 'viewer', owner: null });
    db.bingoSet.findUnique.mockResolvedValue({ ...row, visibility: 'PUBLIC' });
    expect(await readBingoSet(id, null)).toMatchObject({ owner: { name: 'Owner Name' } });
  });

  it('answers unchanged until the set, the role or the people change', async () => {
    db.bingoSet.findUnique.mockResolvedValue({ ...row, visibility: 'INVITED', ...VIEWER });
    const seen = await readBingoSet(id, 'other');
    const tag = seen && seen !== 'unchanged' ? seen.tag : '';
    expect(await readBingoSet(id, 'other', tag)).toBe('unchanged');
    db.bingoSet.findUnique.mockResolvedValue({ ...row, visibility: 'INVITED', ...EDITOR });
    expect(await readBingoSet(id, 'other', tag)).toMatchObject({ role: 'editor' });
  });
});

describe('changing a set', () => {
  it('saves within the owner and the editors, over the version it was made from', async () => {
    db.bingoSet.updateMany.mockResolvedValue({ count: 1 });
    const version = await updateBingoSet(id, 'me', setup, at.toISOString());
    expect(Date.parse(version ?? '')).toBeGreaterThan(at.getTime());
    const { where, data } = db.bingoSet.updateMany.mock.calls[0]![0];
    expect(where).toMatchObject({ id, updatedAt: at, OR: [{ userId: 'me' }, { hidden: false }] });
    expect(where.OR[1].people).toEqual({ some: { userId: 'me', editor: true } });
    // Only what differs from the defaults is stored.
    expect(data).toMatchObject({ title: 'Trip', setup: { seed: 'start' } });
  });

  it('tells a save that came second from one that is not allowed', async () => {
    db.bingoSet.updateMany.mockResolvedValue({ count: 0 });
    db.bingoSet.findFirst.mockResolvedValueOnce({ id }).mockResolvedValueOnce(null);
    expect(await updateBingoSet(id, 'me', setup, at.toISOString())).toBe('stale');
    expect(await updateBingoSet(id, 'me', setup, at.toISOString())).toBeNull();
  });

  it('lets only the owner of a set that was not removed choose who opens it', async () => {
    db.bingoSet.updateManyAndReturn.mockResolvedValue([]);
    expect(await setBingoVisibility(id, 'editor', 'PUBLIC')).toBeNull();
    expect(db.bingoSet.updateManyAndReturn.mock.calls[0]![0].where).toEqual({ id, userId: 'editor', hidden: false });
  });

  it('makes no set on a full account', async () => {
    db.bingoSet.count.mockResolvedValue(100);
    expect(await createBingoSet('me', setup)).toBeNull();
    expect(db.bingoSet.create).not.toHaveBeenCalled();
  });
});

describe('inviting', () => {
  beforeEach(() => {
    db.bingoSet.findFirst.mockResolvedValue({ id });
    db.user.findFirst.mockResolvedValue({ id: 'friend' });
    db.user.findUnique.mockResolvedValue({ id: 'owner', name: 'Owner Name' });
    db.bingoSetMember.updateMany.mockResolvedValue({ count: 0 });
    db.bingoSetMember.count.mockResolvedValue(0);
  });

  it('adds an editor, tells them, and leaves the set private', async () => {
    expect(await inviteToBingoSet(id, 'owner', 'friend', true)).toBe('ok');
    expect(db.bingoSetMember.create).toHaveBeenCalledWith({ data: { setId: id, userId: 'friend', editor: true } });
    expect(db.bingoSet.updateMany).not.toHaveBeenCalled();
    expect(createNotification).toHaveBeenCalledWith(
      expect.objectContaining({ userId: 'friend', actorId: 'owner', link: `/tools/bingo/${id}` }),
    );
  });

  it('opens a private set to invited people for its first viewer', async () => {
    await inviteToBingoSet(id, 'owner', 'friend', false);
    expect(db.bingoSet.updateMany).toHaveBeenCalledWith({
      where: { id, userId: 'owner', hidden: false, visibility: 'PRIVATE' },
      data: { visibility: 'INVITED' },
    });
  });

  it('changes what someone may do without telling them again', async () => {
    db.bingoSetMember.updateMany.mockResolvedValue({ count: 1 });
    expect(await inviteToBingoSet(id, 'owner', 'friend', true)).toBe('ok');
    expect(db.bingoSetMember.create).not.toHaveBeenCalled();
    expect(createNotification).not.toHaveBeenCalled();
  });

  it('refuses the owner, a missing or banned member, a block and a full list', async () => {
    expect(await inviteToBingoSet(id, 'owner', 'owner', true)).toBe('unavailable');
    blockedEitherWay.mockResolvedValueOnce(true);
    expect(await inviteToBingoSet(id, 'owner', 'friend', true)).toBe('unavailable');
    db.user.findFirst.mockResolvedValueOnce(null);
    expect(await inviteToBingoSet(id, 'owner', 'friend', true)).toBe('unavailable');
    db.bingoSetMember.count.mockResolvedValue(30);
    expect(await inviteToBingoSet(id, 'owner', 'friend', true)).toBe('full');
    db.bingoSet.findFirst.mockResolvedValue(null);
    expect(await inviteToBingoSet(id, 'editor', 'friend', true)).toBe('missing');
    expect(createNotification).not.toHaveBeenCalled();
  });

  it('lets people take themselves off, and only the owner take off others', async () => {
    await removeFromBingoSet(id, 'friend', 'friend');
    expect(db.bingoSetMember.deleteMany).toHaveBeenLastCalledWith({ where: { setId: id, userId: 'friend' } });
    await removeFromBingoSet(id, 'friend', 'third');
    expect(db.bingoSetMember.deleteMany).toHaveBeenLastCalledWith({
      where: { setId: id, userId: 'third', set: { userId: 'friend' } },
    });
  });

  it('ends sharing both ways on a block', async () => {
    await endBingoSharing(db as never, 'a', 'b');
    expect(db.bingoSetMember.deleteMany.mock.calls[0]![0].where.OR).toEqual([
      { userId: 'a', set: { userId: 'b' } },
      { userId: 'b', set: { userId: 'a' } },
    ]);
  });
});

describe('the public list', () => {
  it('holds public sets that deal a card, without removed ones or blocked people’s', async () => {
    getBlockedAuthorIds.mockResolvedValue(['foe']);
    db.bingoSet.findMany.mockResolvedValue([
      { ...row, visibility: 'PUBLIC', setup: { kind: 'balls75', seed: 'abcd2345' } },
      { ...row, id: 'empty22222', visibility: 'PUBLIC' },
    ]);
    const { sets, next } = await listPublicBingoSets('me', undefined);
    expect(sets.map((set) => set.id)).toEqual([id]);
    expect(next).toBeNull();
    expect(db.bingoSet.findMany.mock.calls[0]![0].where).toMatchObject({
      visibility: 'PUBLIC',
      hidden: false,
      userId: { notIn: ['foe'] },
    });
  });

  it('takes reports only about a set anyone can open', async () => {
    db.bingoSet.findFirst.mockResolvedValue({ userId: 'owner' });
    expect(await bingoSetReportAuthor(id)).toBe('owner');
    expect(db.bingoSet.findFirst.mock.calls[0]![0].where).toEqual({
      id,
      hidden: false,
      visibility: { in: ['UNLISTED', 'PUBLIC'] },
    });
  });
});
