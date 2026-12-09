/**
 * `locate`: whether a verified Discord user is in an Activity instance, and the voice channel Discord says the
 * instance runs in (RMHbox's auto-join keys lobbies on it, so it must be Discord's word, never the client's).
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createInstanceVerifier } from '../discord-instance';

const fetchMock = vi.fn();
const logger = { warn: vi.fn() };

beforeEach(() => {
  fetchMock.mockReset();
  vi.stubGlobal('fetch', fetchMock);
});
afterEach(() => vi.unstubAllGlobals());

const instance = (users: string[], location: unknown) => ({
  ok: true,
  status: 200,
  json: async () => ({ users, location }),
});

describe('createInstanceVerifier().locate', () => {
  it("returns Discord's channel and guild for a member", async () => {
    fetchMock.mockResolvedValue(instance(['d1'], { id: 'gc-1', kind: 'gc', channel_id: 'chan-9', guild_id: 'guild-9' }));
    const v = createInstanceVerifier({ appId: 'app', botToken: 'bot', logger });
    expect(await v.locate('d1', 'inst')).toEqual({ check: 'member', location: { channelId: 'chan-9', guildId: 'guild-9' } });
    // Cached: the member list and its location are reused.
    expect(await v.locate('d1', 'inst')).toEqual({ check: 'member', location: { channelId: 'chan-9', guildId: 'guild-9' } });
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(String(fetchMock.mock.calls[0][0])).toContain('/applications/app/activity-instances/inst');
  });

  it('gives no location to someone Discord does not list', async () => {
    fetchMock.mockResolvedValue(instance(['d1'], { channel_id: 'chan-9', guild_id: 'guild-9' }));
    const v = createInstanceVerifier({ appId: 'app', botToken: 'bot', logger });
    expect(await v.locate('intruder', 'inst')).toEqual({ check: 'not_member', location: null });
  });

  it('a DM call has no guild', async () => {
    fetchMock.mockResolvedValue(instance(['d1'], { channel_id: 'dm-chan' }));
    const v = createInstanceVerifier({ appId: 'app', botToken: 'bot', logger });
    expect((await v.locate('d1', 'inst')).location).toEqual({ channelId: 'dm-chan', guildId: null });
  });

  it('is skipped (no location) without a bot token, and says so once', async () => {
    const v = createInstanceVerifier({
      appId: 'app',
      botToken: '',
      logger,
      feature: { event: 'x_disabled', message: 'off' },
    });
    expect(await v.locate('d1', 'inst')).toEqual({ check: 'skipped', location: null });
    expect(fetchMock).not.toHaveBeenCalled();
    expect(logger.warn).toHaveBeenCalledWith({ event: 'x_disabled', message: 'off' });
  });
});
