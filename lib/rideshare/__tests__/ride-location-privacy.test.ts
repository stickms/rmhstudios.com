/**
 * The driver's live position and the trip ratings (security audit, lib n-z).
 *
 * - The position is one row per driver, overwritten on every later trip, so the sync snapshot shows it only to the
 *   rider of a trip that is under way, with nobody blocked, and only a point written after this trip was accepted.
 * - The heartbeat stores nothing unless the driver has a live trip, and completing or cancelling a trip forgets it.
 * - A rating is a compare-and-set: parallel requests that pass the "not rated yet" check add one rating, not many.
 *
 * Prisma and the block read are faked.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('@/lib/moderation/restrictions.server', () => ({
  restrictionResponse: async () => null,
  restrictionMessage: async () => null,
  isRestricted: async () => false,
}));
import { handlersOfModule } from '@/lib/__tests__/api-handlers-of';

const h = vi.hoisted(() => {
  const prisma = {
    ride: {
      findUnique: vi.fn(),
      findFirst: vi.fn(async (_args: unknown): Promise<{ id: string } | null> => null),
      updateMany: vi.fn(async (_args: unknown) => ({ count: 1 })),
    },
    rideshareDriver: {
      update: vi.fn(async (_args: unknown) => ({})),
      updateMany: vi.fn(async (_args: unknown) => ({ count: 1 })),
    },
    user: { findUnique: vi.fn(async () => ({ name: 'Driver', bannedUntil: null })) },
    $transaction: vi.fn(),
  };
  return {
    getSession: vi.fn(),
    blocked: vi.fn(async (_userId: string | null): Promise<string[]> => []),
    prisma,
  };
});

vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: h.getSession } } }));
vi.mock('@/lib/prisma.server', () => ({ prisma: h.prisma }));
vi.mock('@/lib/moderation.server', () => ({ getBlockedAuthorIds: h.blocked }));
vi.mock('@/lib/rideshare/notify.server', () => ({
  notifyRider: vi.fn(),
  notifyDriver: vi.fn(),
  notifyNewMessage: vi.fn(),
  notifyAvailableDrivers: vi.fn(),
}));

type Handler = (a: { request: Request; params: Record<string, string> }) => Promise<Response>;

async function handler(mod: string, method: string): Promise<Handler> {
  return handlersOfModule<Handler>(await import(/* @vite-ignore */ mod))[method]!;
}

function call(fn: Handler, method: string, body?: unknown, id = 'r1') {
  return fn({
    params: { id },
    request: new Request('https://rmhstudios.com/api/x', {
      method,
      headers: {
        cookie: 'better-auth.session_token=abc',
        'content-type': 'application/json',
        'cf-connecting-ip': `${Math.random()}`,
      },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    }),
  });
}

const SYNC = '@/lib/rideshare/api/rideshare.rides.$id.sync.server';
const LOCATION = '@/lib/rideshare/api/rideshare.location.server';
const ACTION = '@/lib/rideshare/api/rideshare.rides.$id.server';
const RATE = '@/lib/rideshare/api/rideshare.rides.$id.rate.server';

const ACCEPTED_AT = new Date('2026-12-01T10:00:00Z');

function syncRow(over: Record<string, unknown> = {}, located: Date | null = new Date('2026-12-01T10:05:00Z')) {
  return {
    id: 'r1',
    status: 'IN_PROGRESS',
    riderId: 'rider',
    driverId: 'driver',
    acceptedAt: ACCEPTED_AT,
    rider: { id: 'rider' },
    driver: {
      id: 'driver',
      rideshareDriver: {
        vehicleMake: 'Make',
        lastLat: 40.1,
        lastLng: -74.2,
        locationUpdatedAt: located,
        ratingCount: 0,
        ratingTotal: 0,
      },
    },
    messages: [],
    ...over,
  };
}

type SyncBody = {
  ride: {
    driver: {
      rideshareDriver: {
        lastLat: number | null;
        lastLng: number | null;
        locationUpdatedAt: string | null;
        vehicleMake: string;
      };
    };
  };
};

async function sync(viewer: string): Promise<SyncBody['ride']['driver']['rideshareDriver']> {
  h.getSession.mockResolvedValue({ user: { id: viewer, isAdmin: false } });
  const res = await call(await handler(SYNC, 'GET'), 'GET');
  expect(res.status).toBe(200);
  return ((await res.json()) as SyncBody).ride.driver.rideshareDriver;
}

beforeEach(() => {
  vi.clearAllMocks();
  h.blocked.mockImplementation(async () => []);
  h.prisma.ride.findFirst.mockResolvedValue(null);
  h.prisma.ride.updateMany.mockResolvedValue({ count: 1 });
  h.prisma.$transaction.mockImplementation(async (fn: (tx: typeof h.prisma) => unknown) => fn(h.prisma));
});

describe("the sync snapshot and the driver's position", () => {
  it('shows the rider a fresh position while the trip is under way', async () => {
    h.prisma.ride.findUnique.mockResolvedValue(syncRow());
    const v = await sync('rider');
    expect(v.lastLat).toBe(40.1);
    expect(v.lastLng).toBe(-74.2);
    expect(v.locationUpdatedAt).not.toBeNull();
  });

  for (const status of ['COMPLETED', 'CANCELLED', 'REQUESTED']) {
    it(`withholds it once the trip is ${status}`, async () => {
      h.prisma.ride.findUnique.mockResolvedValue(syncRow({ status }));
      const v = await sync('rider');
      expect(v).toMatchObject({ lastLat: null, lastLng: null, locationUpdatedAt: null });
      // The rest of the vehicle still arrives.
      expect(v.vehicleMake).toBe('Make');
    });
  }

  it('withholds it when either party has blocked the other', async () => {
    h.prisma.ride.findUnique.mockResolvedValue(syncRow());
    h.blocked.mockResolvedValue(['driver']);
    expect(await sync('rider')).toMatchObject({ lastLat: null, lastLng: null, locationUpdatedAt: null });
  });

  it('never sends it to the driver', async () => {
    h.prisma.ride.findUnique.mockResolvedValue(syncRow());
    expect(await sync('driver')).toMatchObject({ lastLat: null, lastLng: null, locationUpdatedAt: null });
  });

  it('withholds a point written before this trip was accepted', async () => {
    h.prisma.ride.findUnique.mockResolvedValue(syncRow({}, new Date('2026-12-01T09:59:00Z')));
    expect(await sync('rider')).toMatchObject({ lastLat: null, lastLng: null, locationUpdatedAt: null });
  });
});

describe('the location heartbeat', () => {
  beforeEach(() => h.getSession.mockResolvedValue({ user: { id: 'driver', isAdmin: false } }));

  it('stores nothing without a live trip', async () => {
    const res = await call(await handler(LOCATION, 'POST'), 'POST', { lat: 40, lng: -74 });
    expect(res.status).toBe(409);
    expect(await res.json()).toMatchObject({ code: 'RIDE_NOT_READY' });
    expect(h.prisma.rideshareDriver.updateMany).not.toHaveBeenCalled();
  });

  it('stores the point during a live trip', async () => {
    h.prisma.ride.findFirst.mockResolvedValue({ id: 'r1' });
    const res = await call(await handler(LOCATION, 'POST'), 'POST', { lat: 40, lng: -74 });
    expect(res.status).toBe(200);
    expect(h.prisma.ride.findFirst.mock.calls[0]![0]).toMatchObject({
      where: { driverId: 'driver', status: { in: ['ACCEPTED', 'IN_PROGRESS'] } },
    });
    expect(h.prisma.rideshareDriver.updateMany).toHaveBeenCalledTimes(1);
  });
});

describe('ending a trip forgets the position', () => {
  const ride = {
    id: 'r1',
    riderId: 'rider',
    driverId: 'driver',
    status: 'IN_PROGRESS',
    rideClass: 'RMH_X',
    tipCents: 0,
  };
  const cleared = { where: { userId: 'driver' }, data: { lastLat: null, lastLng: null, locationUpdatedAt: null } };

  it('on complete', async () => {
    h.getSession.mockResolvedValue({ user: { id: 'driver', isAdmin: false } });
    h.prisma.ride.findUnique.mockResolvedValueOnce(ride).mockResolvedValue({ id: 'r1', status: 'COMPLETED' });
    const res = await call(await handler(ACTION, 'POST'), 'POST', { action: 'complete' });
    expect(res.status).toBe(200);
    expect(h.prisma.rideshareDriver.updateMany).toHaveBeenCalledWith(cleared);
  });

  it("on the rider's cancel", async () => {
    h.getSession.mockResolvedValue({ user: { id: 'rider', isAdmin: false } });
    h.prisma.ride.findUnique.mockResolvedValueOnce(ride).mockResolvedValue({ id: 'r1', status: 'CANCELLED' });
    const res = await call(await handler(ACTION, 'POST'), 'POST', { action: 'cancel' });
    expect(res.status).toBe(200);
    expect(h.prisma.rideshareDriver.updateMany).toHaveBeenCalledWith(cleared);
  });

  it('keeps it while the driver has another live trip', async () => {
    h.getSession.mockResolvedValue({ user: { id: 'driver', isAdmin: false } });
    h.prisma.ride.findUnique.mockResolvedValueOnce(ride).mockResolvedValue({ id: 'r1', status: 'COMPLETED' });
    h.prisma.ride.findFirst.mockResolvedValue({ id: 'r2' });
    await call(await handler(ACTION, 'POST'), 'POST', { action: 'complete' });
    expect(h.prisma.rideshareDriver.updateMany).not.toHaveBeenCalled();
  });
});

describe('rating a trip', () => {
  const ride = {
    id: 'r1',
    riderId: 'rider',
    driverId: 'driver',
    status: 'COMPLETED',
    ratingByRider: null,
    ratingByDriver: null,
  };

  it("the rider's rating is a compare-and-set on the unrated ride", async () => {
    h.getSession.mockResolvedValue({ user: { id: 'rider', isAdmin: false } });
    h.prisma.ride.findUnique.mockResolvedValue(ride);
    const res = await call(await handler(RATE, 'POST'), 'POST', { rating: 5 });
    expect(res.status).toBe(200);
    expect(h.prisma.ride.updateMany.mock.calls[0]![0]).toMatchObject({
      where: { id: 'r1', riderId: 'rider', status: 'COMPLETED', ratingByRider: null },
      data: { ratingByRider: 5 },
    });
    expect(h.prisma.rideshareDriver.update).toHaveBeenCalledTimes(1);
  });

  it('a request that lost the race adds nothing to the driver aggregate', async () => {
    h.getSession.mockResolvedValue({ user: { id: 'rider', isAdmin: false } });
    h.prisma.ride.findUnique.mockResolvedValue(ride);
    h.prisma.ride.updateMany.mockResolvedValue({ count: 0 });
    const res = await call(await handler(RATE, 'POST'), 'POST', { rating: 1 });
    expect(res.status).toBe(409);
    expect(await res.json()).toMatchObject({ code: 'CONFLICT' });
    expect(h.prisma.rideshareDriver.update).not.toHaveBeenCalled();
  });

  it("the driver's rating is a compare-and-set too", async () => {
    h.getSession.mockResolvedValue({ user: { id: 'driver', isAdmin: false } });
    h.prisma.ride.findUnique.mockResolvedValue(ride);
    h.prisma.ride.updateMany.mockResolvedValue({ count: 0 });
    const res = await call(await handler(RATE, 'POST'), 'POST', { rating: 4 });
    expect(res.status).toBe(409);
    expect(h.prisma.ride.updateMany.mock.calls[0]![0]).toMatchObject({
      where: { id: 'r1', driverId: 'driver', status: 'COMPLETED', ratingByDriver: null },
    });
  });
});
