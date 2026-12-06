import { describe, expect, it, vi } from 'vitest';
import { assertJsonSafe } from '@/lib/db/query-shape';

/**
 * Account deletion anonymises the user row in place, so the cascade on `EventInvite` never fires: the erasure deletes
 * every invite the member sent and every invite they received (s17-10). The export lists both, naming the event.
 */

interface Op {
  model: string;
  method: string;
  args: unknown;
}

const prismaMock = vi.hoisted(() => {
  const model = (name: string) =>
    new Proxy(
      {},
      {
        get: (_t, method: string) => (args: unknown) => ({ model: name, method, args }),
      },
    );
  return new Proxy({ $transaction: vi.fn(async (ops: unknown[]) => ops) } as Record<string, unknown>, {
    get: (t, key: string) => (key in t ? t[key] : model(key)),
  });
});
vi.mock('@/lib/prisma.server', async () => {
  const { shapeChecked } = await import('@/lib/db/query-shape');
  return { prisma: shapeChecked(prismaMock as never) };
});

import { anonymizeAccount } from '@/lib/account/deletion.server';
import { exportEventInvites } from '@/lib/events/invites.server';
import { ERASURE_REGISTRY } from '@/lib/account/erasure-registry';

describe('anonymizeAccount (event invites)', () => {
  it('deletes the invites the account sent and received, and nothing else of them', async () => {
    await anonymizeAccount('user-1');
    const tx = (prismaMock.$transaction as ReturnType<typeof vi.fn>).mock.calls[0]![0] as Op[];
    expect(tx.filter((o) => o.model === 'eventInvite')).toEqual([
      {
        model: 'eventInvite',
        method: 'deleteMany',
        args: { where: { OR: [{ inviterId: 'user-1' }, { inviteeId: 'user-1' }] } },
      },
    ]);
  });

  it('classifies the model as erased', () => {
    expect(ERASURE_REGISTRY.EventInvite).toMatchObject({ decision: 'erase' });
  });
});

describe('exportEventInvites', () => {
  it('reports each direction with the event and is JSON safe', async () => {
    const rows = [
      {
        eventId: 'e1',
        inviterId: 'user-1',
        inviteeId: 'ann',
        createdAt: new Date('2027-01-01T10:00:00Z'),
        event: { title: 'Thursday games', startsAt: new Date('2027-02-04T20:00:00Z') },
      },
      {
        eventId: 'e2',
        inviterId: 'bo',
        inviteeId: 'user-1',
        createdAt: new Date('2027-01-02T10:00:00Z'),
        event: { title: 'Chess night', startsAt: new Date('2027-02-05T20:00:00Z') },
      },
    ];
    const findMany = vi.fn(async () => rows);
    (prismaMock as Record<string, unknown>).eventInvite = { findMany };
    const out = await exportEventInvites('user-1');
    assertJsonSafe({ eventInvites: out });
    expect(out).toEqual([
      {
        eventId: 'e1',
        title: 'Thursday games',
        startsAt: '2027-02-04T20:00:00.000Z',
        direction: 'sent',
        invitedAt: '2027-01-01T10:00:00.000Z',
      },
      {
        eventId: 'e2',
        title: 'Chess night',
        startsAt: '2027-02-05T20:00:00.000Z',
        direction: 'received',
        invitedAt: '2027-01-02T10:00:00.000Z',
      },
    ]);
    expect(findMany).toHaveBeenCalledWith(
      expect.objectContaining({ where: { OR: [{ inviterId: 'user-1' }, { inviteeId: 'user-1' }] }, take: 1000 }),
    );
  });
});
