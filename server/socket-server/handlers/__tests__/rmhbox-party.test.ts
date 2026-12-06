/**
 * Sprint 17 13: RMHBox in the party hub (`handlers/rmhbox-party.ts`).
 *
 * The RMHBox process is faked: `fetch` is stubbed, so these tests cover what the hub sends (URL, secret header, body),
 * how it reads the answer, that it never waits longer than 5 s, that a failure leaves nothing behind on this side, and
 * that it refuses to queue when the ticket key could not be shared between the two processes.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const log = vi.hoisted(() => ({ warn: vi.fn(), info: vi.fn(), error: vi.fn() }));
vi.mock('../../logger', () => ({ logger: log }));

const ENV_KEYS = ['PARTY_TICKET_SECRET', 'INTERNAL_API_SECRET', 'BETTER_AUTH_SECRET', 'RMHBOX_INTERNAL_URL'] as const;
const saved: Record<string, string | undefined> = {};

type Contract = typeof import('../../party-contract');
type Mod = typeof import('../rmhbox-party');
type Fetch = (url: string, init: RequestInit) => Promise<Response>;

/** Load the hub modules fresh under the given environment (the ticket key is read when party-contract loads). */
async function load(
  env: Partial<Record<(typeof ENV_KEYS)[number], string>>,
): Promise<{ contract: Contract; mod: Mod }> {
  for (const key of ENV_KEYS) {
    if (env[key] === undefined) delete process.env[key];
    else process.env[key] = env[key];
  }
  vi.resetModules();
  const contract = await import('../../party-contract');
  const mod = await import('../rmhbox-party');
  return { contract, mod };
}

const CONFIGURED = {
  PARTY_TICKET_SECRET: 'test-ticket-secret-1',
  INTERNAL_API_SECRET: 'test-internal-secret-1',
  RMHBOX_INTERNAL_URL: 'http://rmhbox.test:7676/',
};

function reply(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });
}

const members = [{ userId: 'm1', name: 'Mira' }, { userId: 'lead', name: 'Lee', isLeader: true }, { userId: 'm2' }];

beforeEach(() => {
  for (const key of ENV_KEYS) saved[key] = process.env[key];
  log.warn.mockReset();
});
afterEach(() => {
  for (const key of ENV_KEYS) {
    if (saved[key] === undefined) delete process.env[key];
    else process.env[key] = saved[key];
  }
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('RMHBox as a party game', () => {
  it('registers under the game id the party bar queues, sized to a lobby', async () => {
    const { contract } = await load(CONFIGURED);
    const impl = contract.partyGames.get('rmhbox');
    expect(impl).toBeDefined();
    expect(impl!.maxPartySize).toBe(8);
    expect(typeof impl!.reapIfEmpty).toBe('function');
  });

  it('asks RMHBox for a lobby with the secret, the leader and every member, and returns its code', async () => {
    const { contract } = await load(CONFIGURED);
    const fetchMock = vi.fn<Fetch>(async () => reply(200, { roomId: 'ABC234', refused: [] }));
    vi.stubGlobal('fetch', fetchMock);

    const ref = await contract.partyGames.get('rmhbox')!.createRoomForParty(members);

    expect(ref).toEqual({ game: 'rmhbox', roomId: 'ABC234' });
    expect(fetchMock).toHaveBeenCalledTimes(1);
    const [url, init] = fetchMock.mock.calls[0]!;
    expect(url).toBe('http://rmhbox.test:7676/internal/party-lobby');
    expect(init.method).toBe('POST');
    expect((init.headers as Record<string, string>)['x-internal-secret']).toBe('test-internal-secret-1');
    const body = JSON.parse(init.body as string) as {
      leader: { userId: string; name: string };
      members: Array<{ userId: string; name: string }>;
    };
    // The leader is the member who queued, not whoever happens to be first.
    expect(body.leader).toEqual({ userId: 'lead', name: 'Lee' });
    expect(body.members.map((m) => m.userId)).toEqual(['m1', 'lead', 'm2']);
    expect(body.members[2]).toEqual({ userId: 'm2', name: '' });
    expect(JSON.stringify(body)).not.toContain('test-internal-secret-1');
  });

  it('falls back to the first member when no one is marked leader (matchmaking has none)', async () => {
    const { contract } = await load(CONFIGURED);
    const fetchMock = vi.fn<Fetch>(async () => reply(200, { roomId: 'ABC234' }));
    vi.stubGlobal('fetch', fetchMock);
    await contract.partyGames.get('rmhbox')!.createRoomForParty([{ userId: 'a', name: 'A' }, { userId: 'b' }]);
    const body = JSON.parse(fetchMock.mock.calls[0]![1].body as string) as { leader: { userId: string } };
    expect(body.leader.userId).toBe('a');
  });

  it('defaults to the local RMHBox port when RMHBOX_INTERNAL_URL is unset', async () => {
    const { contract } = await load({ ...CONFIGURED, RMHBOX_INTERNAL_URL: undefined });
    const fetchMock = vi.fn<Fetch>(async () => reply(200, { roomId: 'ABC234' }));
    vi.stubGlobal('fetch', fetchMock);
    await contract.partyGames.get('rmhbox')!.createRoomForParty(members);
    expect(fetchMock.mock.calls[0]![0]).toBe('http://127.0.0.1:7676/internal/party-lobby');
  });

  it.each([
    ['RMHBox refuses (401)', () => reply(401, { error: 'Unauthorized' })],
    ['RMHBox is unavailable (503)', () => reply(503, { error: 'Unavailable' })],
    ['RMHBox refuses a banned leader (403)', () => reply(403, { error: 'Refused' })],
    ['the answer has no room code', () => reply(200, { nope: true })],
    ['the answer is not JSON', () => new Response('<html>', { status: 200 })],
  ])('fails (so the party sees "could not start") when %s', async (_name, answer) => {
    const { contract } = await load(CONFIGURED);
    vi.stubGlobal(
      'fetch',
      vi.fn<Fetch>(async () => answer()),
    );
    const err = await contract.partyGames
      .get('rmhbox')!
      .createRoomForParty(members)
      .then(
        () => null,
        (e: unknown) => e,
      );
    expect(err).toBeInstanceOf(Error);
    // Generic: the hub shows "Could not create the game room", never this error's text.
    expect(err).not.toBeInstanceOf(contract.PartyQueueRefusal);
  });

  it('tells the leader to leave their RMHBox lobby when they are already in one (409)', async () => {
    const { contract } = await load(CONFIGURED);
    vi.stubGlobal(
      'fetch',
      vi.fn<Fetch>(async () => reply(409, { error: 'Leader is already in a lobby' })),
    );
    const err = await contract.partyGames
      .get('rmhbox')!
      .createRoomForParty(members)
      .then(
        () => null,
        (e: unknown) => e,
      );
    expect(err).toBeInstanceOf(contract.PartyQueueRefusal);
    expect((err as Error).message).toBe('Leave your RMHBox lobby first, then queue again');
  });

  it('fails when RMHBox is down (the connection is refused)', async () => {
    const { contract } = await load(CONFIGURED);
    vi.stubGlobal(
      'fetch',
      vi.fn<Fetch>(async () => Promise.reject(new TypeError('fetch failed'))),
    );
    await expect(contract.partyGames.get('rmhbox')!.createRoomForParty(members)).rejects.toThrow('fetch failed');
  });

  it('never waits longer than 5 seconds, even for a peer that ignores the abort', async () => {
    const { contract } = await load(CONFIGURED);
    vi.useFakeTimers();
    let signal: AbortSignal | undefined;
    // Never answers, and never honours the signal.
    vi.stubGlobal(
      'fetch',
      vi.fn<Fetch>((_url, init) => {
        signal = init.signal as AbortSignal;
        return new Promise<Response>(() => undefined);
      }),
    );
    const pending = contract.partyGames.get('rmhbox')!.createRoomForParty(members);
    const settled = vi.fn();
    pending.then(settled, settled);

    await vi.advanceTimersByTimeAsync(4_999);
    expect(settled).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(2);
    expect(settled).toHaveBeenCalledTimes(1);
    await expect(pending).rejects.toThrow('timed out');
    expect(signal?.aborted).toBe(true);
  });

  it('refuses to queue, and says so once, when the ticket key is not a shared secret', async () => {
    const { contract, mod } = await load({
      INTERNAL_API_SECRET: undefined,
      RMHBOX_INTERNAL_URL: CONFIGURED.RMHBOX_INTERNAL_URL,
    });
    expect(contract.ticketSecretConfigured()).toBe(false);
    const fetchMock = vi.fn<Fetch>();
    vi.stubGlobal('fetch', fetchMock);
    mod.__resetRmhboxPartyWarnings();

    const impl = contract.partyGames.get('rmhbox')!;
    await expect(impl.createRoomForParty(members)).rejects.toThrow('ticket secret');
    await expect(impl.createRoomForParty(members)).rejects.toThrow('ticket secret');
    expect(fetchMock).not.toHaveBeenCalled();
    expect(
      log.warn.mock.calls.filter(([e]) => (e as { event: string }).event === 'rmhbox_party_no_ticket_secret'),
    ).toHaveLength(1);
  });

  it('refuses to queue when the internal secret is unset, without calling RMHBox', async () => {
    // A ticket key exists (BETTER_AUTH_SECRET) but the hub has no secret to authorise the call with.
    const { contract } = await load({ BETTER_AUTH_SECRET: 'test-auth-secret-1' });
    expect(contract.ticketSecretConfigured()).toBe(true);
    const fetchMock = vi.fn<Fetch>();
    vi.stubGlobal('fetch', fetchMock);
    await expect(contract.partyGames.get('rmhbox')!.createRoomForParty(members)).rejects.toThrow('internal api secret');
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('counts BETTER_AUTH_SECRET as the shared ticket key (production sets it in the shared env_file)', async () => {
    const { contract } = await load({ BETTER_AUTH_SECRET: 'test-auth-secret-1' });
    expect(contract.ticketSecretConfigured()).toBe(true);
  });
});

describe('reclaiming an unused RMHBox lobby', () => {
  it('asks RMHBox to release it, with the secret', async () => {
    const { contract } = await load(CONFIGURED);
    const fetchMock = vi.fn<Fetch>(async () => reply(200, { outcome: 'removed' }));
    vi.stubGlobal('fetch', fetchMock);
    contract.partyGames.get('rmhbox')!.reapIfEmpty!('ABC234');
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1));
    const [url, init] = fetchMock.mock.calls[0]!;
    expect(url).toBe('http://rmhbox.test:7676/internal/party-lobby/reap');
    expect((init.headers as Record<string, string>)['x-internal-secret']).toBe('test-internal-secret-1');
    expect(JSON.parse(init.body as string)).toEqual({ roomId: 'ABC234' });
  });

  it('logs and carries on when RMHBox cannot be reached (it releases the reservation itself)', async () => {
    const { contract } = await load(CONFIGURED);
    vi.stubGlobal(
      'fetch',
      vi.fn<Fetch>(async () => Promise.reject(new TypeError('fetch failed'))),
    );
    expect(() => contract.partyGames.get('rmhbox')!.reapIfEmpty!('ABC234')).not.toThrow();
    await vi.waitFor(() =>
      expect(log.warn.mock.calls.some(([e]) => (e as { event: string }).event === 'rmhbox_party_reap_failed')).toBe(
        true,
      ),
    );
  });

  it('does nothing without the internal secret', async () => {
    const { contract } = await load({
      ...CONFIGURED,
      INTERNAL_API_SECRET: undefined,
      BETTER_AUTH_SECRET: 'test-auth-secret-1',
    });
    const fetchMock = vi.fn<Fetch>();
    vi.stubGlobal('fetch', fetchMock);
    contract.partyGames.get('rmhbox')!.reapIfEmpty!('ABC234');
    expect(fetchMock).not.toHaveBeenCalled();
  });
});
