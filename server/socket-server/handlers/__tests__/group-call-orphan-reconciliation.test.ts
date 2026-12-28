import { beforeEach, describe, expect, it, vi } from 'vitest';
import { reconcileOrphanedGroupCalls } from '../group-call';

const mocks = vi.hoisted(() => ({
  db: {
    groupCall: {
      findMany: vi.fn(),
      updateMany: vi.fn(),
    },
    groupCallParticipant: {
      updateMany: vi.fn(),
    },
    $transaction: vi.fn(),
  },
  logger: {
    info: vi.fn(),
    warn: vi.fn(),
  },
}));

vi.mock('../../db-client', () => ({
  getDb: () => mocks.db,
}));

vi.mock('../../logger', () => ({
  logger: mocks.logger,
}));

vi.mock('../../rate-limit', () => ({
  checkRateLimit: () => true,
}));

vi.mock('../party', () => ({
  isPartyMember: vi.fn(),
  onPartyMemberRemoved: vi.fn(),
}));

describe('orphaned group-call reconciliation', () => {
  beforeEach(() => {
    mocks.db.groupCall.findMany.mockReset();
    mocks.db.groupCall.updateMany.mockReset().mockResolvedValue({
      count: 1,
    });
    mocks.db.groupCallParticipant.updateMany.mockReset().mockResolvedValue({
      count: 1,
    });
    mocks.db.$transaction.mockReset().mockImplementation(async (work) => work(mocks.db));
    mocks.logger.info.mockReset();
  });

  it('closes active and ringing rooms and settles their participant rows transactionally', async () => {
    mocks.db.groupCall.findMany.mockResolvedValue([
      {
        id: 'active-room',
        status: 'ACTIVE',
        title: null,
        participants: [
          {
            userId: 'host',
            joinedAt: new Date(Date.now() - 30_000),
          },
        ],
      },
      {
        id: 'ringing-room',
        status: 'RINGING',
        title: null,
        participants: [],
      },
      // A titled live room (a Space) outlives the hub: only its voice seat
      // is settled, the room itself stays live for its host to end.
      {
        id: 'space-room',
        status: 'ACTIVE',
        title: 'Office hours',
        participants: [
          {
            userId: 'guest',
            joinedAt: new Date(Date.now() - 10_000),
          },
        ],
      },
    ]);

    const bootedAt = new Date();
    await reconcileOrphanedGroupCalls(bootedAt);

    // Rooms this process opened after booting are live, not orphaned.
    expect(mocks.db.groupCall.findMany).toHaveBeenCalledWith(
      expect.objectContaining({
        where: expect.objectContaining({
          createdAt: {
            lt: bootedAt,
          },
        }),
      }),
    );
    expect(mocks.db.$transaction).toHaveBeenCalledOnce();
    expect(mocks.db.groupCallParticipant.updateMany).toHaveBeenCalledWith(
      expect.objectContaining({
        where: {
          callId: 'active-room',
          userId: 'host',
          status: 'JOINED',
        },
        data: expect.objectContaining({
          status: 'LEFT',
          durationSec: expect.any(Number),
        }),
      }),
    );
    expect(mocks.db.groupCallParticipant.updateMany).toHaveBeenCalledWith(
      expect.objectContaining({
        where: {
          callId: {
            in: ['active-room', 'ringing-room', 'space-room'],
          },
          status: 'INVITED',
        },
        data: expect.objectContaining({
          status: 'MISSED',
        }),
      }),
    );
    expect(mocks.db.groupCall.updateMany).toHaveBeenCalledWith(
      expect.objectContaining({
        where: {
          id: {
            in: ['ringing-room'],
          },
          endedAt: null,
          status: 'RINGING',
        },
        data: expect.objectContaining({
          status: 'MISSED',
        }),
      }),
    );
    expect(mocks.db.groupCall.updateMany).toHaveBeenCalledWith(
      expect.objectContaining({
        where: {
          // Not 'space-room'.
          id: {
            in: ['active-room'],
          },
          endedAt: null,
          status: 'ACTIVE',
        },
        data: expect.objectContaining({
          status: 'ENDED',
        }),
      }),
    );
  });

  it('does not open a transaction when there are no orphaned rooms', async () => {
    mocks.db.groupCall.findMany.mockResolvedValue([]);

    await reconcileOrphanedGroupCalls(new Date());

    expect(mocks.db.$transaction).not.toHaveBeenCalled();
  });
});
