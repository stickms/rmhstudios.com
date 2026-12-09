/**
 * Push endpoints are a URL the caller chooses, and web-push connects to it outside the SSRF guard. Only the browsers'
 * own push services may be stored or sent to, every send has a timeout and a hard deadline, and an account holds a
 * bounded number of subscriptions.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({
  sendNotification: vi.fn(),
  findMany: vi.fn(),
  deleteSub: vi.fn(),
  getSession: vi.fn(),
  tx: {
    upsert: vi.fn(),
    findMany: vi.fn(),
    deleteMany: vi.fn(),
  },
}));

vi.mock('web-push', () => ({
  sendNotification: h.sendNotification,
  setVapidDetails: vi.fn(),
}));
vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    pushSubscription: {
      findMany: h.findMany,
      delete: h.deleteSub,
    },
    $transaction: (fn: (tx: unknown) => Promise<unknown>) => fn({ pushSubscription: h.tx }),
  },
}));
vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: h.getSession } } }));

import { isAllowedPushEndpoint } from '@/lib/push/push-endpoint';
import { subscribePushBody, unsubscribePushBody } from '@/lib/push/push-schema';
import { sendPushToUser } from '@/lib/push/send.server';
import { handlersOfModule, type TestHandler } from '@/lib/__tests__/api-handlers-of';

const KEYS = { p256dh: 'BPk', auth: 'aXk' };

describe('isAllowedPushEndpoint', () => {
  it('accepts the browser push services', () => {
    for (const url of [
      'https://fcm.googleapis.com/fcm/send/abc:def',
      'https://fcm.googleapis.com/wp/abc',
      'https://updates.push.services.mozilla.com/wpush/v2/gAAAA',
      'https://web.push.apple.com/QGc2abc',
      'https://wns2-par02p.notify.windows.com/w/?token=BQYAAA',
      'https://fcm.googleapis.com:443/fcm/send/x',
    ]) {
      expect(isAllowedPushEndpoint(url), url).toBe(true);
    }
  });

  it('refuses anything else: other hosts, internal targets, ports, plain http, credentials, lookalikes', () => {
    for (const url of [
      'https://attacker.example/p1',
      'https://169.254.169.254/latest/meta-data/',
      'https://localhost/x',
      'https://redis:6379/',
      'https://fcm.googleapis.com:8443/fcm/send/x',
      'http://fcm.googleapis.com/fcm/send/x',
      'https://user:pass@fcm.googleapis.com/fcm/send/x',
      'https://fcm.googleapis.com.attacker.example/x',
      'https://evilnotify.windows.com/x',
      'https://push.apple.com.evil.example/x',
      'not a url',
    ]) {
      expect(isAllowedPushEndpoint(url), url).toBe(false);
    }
  });
});

describe('subscribe body', () => {
  it('refuses a subscription to a host that is not a push service', () => {
    expect(subscribePushBody.safeParse({ endpoint: 'https://attacker.example/p1', keys: KEYS }).success).toBe(false);
    expect(
      subscribePushBody.safeParse({ endpoint: 'https://fcm.googleapis.com/fcm/send/abc', keys: KEYS }).success,
    ).toBe(true);
  });

  it('still lets an owner remove a legacy row stored before the check', () => {
    expect(unsubscribePushBody.safeParse({ endpoint: 'https://attacker.example/p1' }).success).toBe(true);
  });
});

describe('sendPushToUser', () => {
  beforeEach(() => {
    process.env.VAPID_PUBLIC_KEY = 'pub';
    process.env.VAPID_PRIVATE_KEY = 'priv';
    h.sendNotification.mockReset();
    h.findMany.mockReset();
    h.deleteSub.mockReset();
  });

  it('never sends to a stored endpoint outside the allowlist, and sends to a push service with a timeout', async () => {
    h.findMany.mockResolvedValue([
      { id: 's1', endpoint: 'https://attacker.example/p1', p256dh: 'k', auth: 'a' },
      { id: 's2', endpoint: 'https://fcm.googleapis.com/fcm/send/ok', p256dh: 'k', auth: 'a' },
    ]);
    h.sendNotification.mockResolvedValue({ statusCode: 201 });

    await sendPushToUser('u1', { title: 'hi' });

    expect(h.sendNotification).toHaveBeenCalledTimes(1);
    const [subscription, , options] = h.sendNotification.mock.calls[0]!;
    expect(subscription.endpoint).toBe('https://fcm.googleapis.com/fcm/send/ok');
    expect(options).toMatchObject({ timeout: expect.any(Number) });
  });

  it('gives up on a send that never settles instead of holding the caller', async () => {
    vi.useFakeTimers();
    try {
      h.findMany.mockResolvedValue([
        { id: 's1', endpoint: 'https://fcm.googleapis.com/fcm/send/hang', p256dh: 'k', auth: 'a' },
      ]);
      h.sendNotification.mockReturnValue(new Promise(() => {}));
      const errors = vi.spyOn(console, 'error').mockImplementation(() => {});

      let done = false;
      const sending = sendPushToUser('u1', { title: 'hi' }).then(() => {
        done = true;
      });
      await vi.advanceTimersByTimeAsync(60_000);
      await sending;
      expect(done).toBe(true);
      expect(h.deleteSub).not.toHaveBeenCalled();
      errors.mockRestore();
    } finally {
      vi.useRealTimers();
    }
  });
});

describe('POST /api/push/subscribe', () => {
  const post = async (body: unknown, ip: string) => {
    const handlers = handlersOfModule<TestHandler>(await import('@/lib/push/api/push.subscribe.server'));
    return handlers.POST!({
      request: new Request('https://rmhstudios.com/api/push/subscribe', {
        method: 'POST',
        headers: {
          'content-type': 'application/json',
          'cf-connecting-ip': ip,
          cookie: 'better-auth.session_token=abc',
        },
        body: JSON.stringify(body),
      }),
      params: {},
    });
  };

  beforeEach(() => {
    h.getSession.mockResolvedValue({ user: { id: 'u1' }, session: { id: 's' } });
    h.tx.upsert.mockReset().mockResolvedValue({});
    h.tx.findMany.mockReset().mockResolvedValue([]);
    h.tx.deleteMany.mockReset().mockResolvedValue({ count: 0 });
  });

  it('refuses an endpoint that is not a push service and stores nothing', async () => {
    const res = await post({ endpoint: 'https://attacker.example/p1', keys: KEYS }, '203.0.113.10');
    expect(res.status).toBe(400);
    expect(h.tx.upsert).not.toHaveBeenCalled();
  });

  it('keeps the new subscription and drops the oldest past the per-account cap', async () => {
    h.tx.findMany.mockResolvedValue([{ id: 'old1' }, { id: 'old2' }]);
    const res = await post({ endpoint: 'https://fcm.googleapis.com/fcm/send/new', keys: KEYS }, '203.0.113.11');
    expect(res.status).toBe(200);
    expect(h.tx.upsert).toHaveBeenCalledTimes(1);
    const query = h.tx.findMany.mock.calls[0]![0];
    expect(query.where).toEqual({ userId: 'u1', endpoint: { not: 'https://fcm.googleapis.com/fcm/send/new' } });
    expect(query.orderBy).toEqual({ createdAt: 'desc' });
    expect(query.skip).toBeGreaterThan(0);
    expect(h.tx.deleteMany).toHaveBeenCalledWith({ where: { id: { in: ['old1', 'old2'] } } });
  });
});
