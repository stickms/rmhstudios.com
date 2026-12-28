import { describe, it, expect, vi, beforeEach } from 'vitest';

const dbMock = vi.hoisted(() => ({
  playlist: {
    findFirst: vi.fn(),
    findUnique: vi.fn(),
    findMany: vi.fn(),
    update: vi.fn(),
  },
  playlistItem: {
    findFirst: vi.fn(),
    create: vi.fn(),
    deleteMany: vi.fn(),
  },
  playlistCollaborator: {
    count: vi.fn(),
    upsert: vi.fn(),
    findMany: vi.fn(),
    deleteMany: vi.fn(),
  },
  user: {
    findUnique: vi.fn(),
  },
  $transaction: vi.fn(),
}));
vi.mock('@/lib/db.server', () => ({
  db: dbMock,
}));

import {
  addCollaborator,
  addItem,
  canEditPlaylist,
  isPlaylistOwner,
  listPlaylists,
  MAX_COLLABORATORS,
  removeCollaborator,
  removeItem,
} from '@/lib/playlists.server';

beforeEach(() => {
  vi.resetAllMocks();
});

describe('canEditPlaylist', () => {
  it('queries for owner OR collaborator and is true when a row matches', async () => {
    dbMock.playlist.findFirst.mockResolvedValue({
      id: 'p1',
    });
    expect(await canEditPlaylist('u1', 'p1')).toBe(true);
    expect(dbMock.playlist.findFirst).toHaveBeenCalledWith({
      where: {
        id: 'p1',
        kind: 'video',
        OR: [
          {
            userId: 'u1',
          },
          {
            collaborators: {
              some: {
                userId: 'u1',
              },
            },
          },
        ],
      },
      select: {
        id: true,
      },
    });
  });

  it('is false for strangers and unknown playlists', async () => {
    dbMock.playlist.findFirst.mockResolvedValue(null);
    expect(await canEditPlaylist('u2', 'p1')).toBe(false);
  });
});

describe('legacy music playlists are dead data', () => {
  // Only the retired RMHMusic listening-party app filled `music` playlists, so
  // the list is scoped to video playlists and those rows are never shown.
  it('listPlaylists only lists video playlists', async () => {
    dbMock.playlist.findMany.mockResolvedValue([]);
    await listPlaylists('u1');
    expect(dbMock.playlist.findMany).toHaveBeenCalledWith(
      expect.objectContaining({
        where: expect.objectContaining({
          kind: 'video',
        }),
      }),
    );
  });
});

describe('item edits go through canEditPlaylist', () => {
  it('addItem 404s when the caller cannot edit', async () => {
    dbMock.playlist.findFirst.mockResolvedValue(null);
    const r = await addItem('p1', 'stranger', {
      externalId: 'x',
      title: 't',
    });
    expect(r).toEqual({
      ok: false,
      error: 'Playlist not found',
      status: 404,
    });
    expect(dbMock.$transaction).not.toHaveBeenCalled();
  });

  it('addItem succeeds for a collaborator', async () => {
    dbMock.playlist.findFirst.mockResolvedValue({
      id: 'p1',
    });
    dbMock.playlist.findUnique.mockResolvedValue({
      id: 'p1',
      itemCount: 0,
    });
    dbMock.playlistItem.findFirst.mockResolvedValue(null);
    dbMock.$transaction.mockResolvedValue([]);
    const r = await addItem('p1', 'collab', {
      externalId: 'x',
      title: 't',
    });
    expect(r).toEqual({
      ok: true,
      duplicate: false,
    });
  });

  it('removeItem is refused for non-editors', async () => {
    dbMock.playlist.findFirst.mockResolvedValue(null);
    expect(await removeItem('p1', 'i1', 'stranger')).toBe(false);
    expect(dbMock.playlistItem.deleteMany).not.toHaveBeenCalled();
  });
});

describe('collaborator management is owner-only', () => {
  it('isPlaylistOwner checks Playlist.userId only (on a live video playlist)', async () => {
    dbMock.playlist.findFirst.mockResolvedValue(null);
    expect(await isPlaylistOwner('collab', 'p1')).toBe(false);
    expect(dbMock.playlist.findFirst).toHaveBeenCalledWith({
      where: {
        id: 'p1',
        userId: 'collab',
        kind: 'video',
      },
      select: {
        id: true,
      },
    });
  });

  it('a non-owner cannot add or remove collaborators', async () => {
    dbMock.playlist.findFirst.mockResolvedValue(null);
    expect(await addCollaborator('p1', 'collab', 'bob')).toMatchObject({
      ok: false,
      status: 404,
    });
    expect(await removeCollaborator('p1', 'collab', 'u3')).toBe(false);
    expect(dbMock.playlistCollaborator.upsert).not.toHaveBeenCalled();
    expect(dbMock.playlistCollaborator.deleteMany).not.toHaveBeenCalled();
  });

  it('owner can add by handle', async () => {
    dbMock.playlist.findFirst.mockResolvedValue({
      id: 'p1',
    });
    dbMock.user.findUnique.mockResolvedValue({
      id: 'u3',
    });
    dbMock.playlistCollaborator.count.mockResolvedValue(2);
    expect(await addCollaborator('p1', 'owner', 'bob')).toEqual({
      ok: true,
    });
    expect(dbMock.playlistCollaborator.upsert).toHaveBeenCalled();
  });

  it('rejects unknown handles and adding yourself', async () => {
    dbMock.playlist.findFirst.mockResolvedValue({
      id: 'p1',
    });
    dbMock.user.findUnique.mockResolvedValueOnce(null);
    expect(await addCollaborator('p1', 'owner', 'nobody')).toMatchObject({
      status: 404,
    });
    dbMock.user.findUnique.mockResolvedValueOnce({
      id: 'owner',
    });
    expect(await addCollaborator('p1', 'owner', 'me')).toMatchObject({
      status: 400,
    });
  });

  it('enforces the collaborator cap', async () => {
    dbMock.playlist.findFirst.mockResolvedValue({
      id: 'p1',
    });
    dbMock.user.findUnique.mockResolvedValue({
      id: 'u9',
    });
    dbMock.playlistCollaborator.count.mockResolvedValue(MAX_COLLABORATORS);
    expect(await addCollaborator('p1', 'owner', 'bob')).toMatchObject({
      ok: false,
      status: 400,
    });
    expect(dbMock.playlistCollaborator.upsert).not.toHaveBeenCalled();
  });
});
