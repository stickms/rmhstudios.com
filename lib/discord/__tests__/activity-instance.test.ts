/**
 * The bot posts only into the channel of the Activity instance the caller is in, as Discord reports it
 * (security audit: POST /api/discord/embed took a free-form channelId). Membership, unknown instances,
 * transient failures and the per-user lookup budget.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { clearActivityInstanceCache, resolveActivityLocation } from '@/lib/discord/activity-instance.server';

const fetchMock = vi.fn();
const instance = (users: string[], location: Record<string, unknown> = { channel_id: '111', guild_id: '222' }) => ({
  ok: true,
  status: 200,
  json: async () => ({ users, location }),
});

beforeEach(() => {
  clearActivityInstanceCache();
  fetchMock.mockReset();
  vi.stubGlobal('fetch', fetchMock);
  vi.stubEnv('DISCORD_ACTIVITY_CLIENT_ID', 'app-1');
  vi.stubEnv('DISCORD_ACTIVITY_BOT_TOKEN', 'bot-token');
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
});

describe('resolveActivityLocation', () => {
  it("returns Discord's channel and guild for a member, asking with the bot token", async () => {
    fetchMock.mockResolvedValue(instance(['555']));
    expect(await resolveActivityLocation('555', 'i-1-gc-2-3')).toEqual({
      kind: 'ok',
      location: { channelId: '111', guildId: '222' },
    });
    const [url, init] = fetchMock.mock.calls[0]!;
    expect(String(url)).toBe('https://discord.com/api/v10/applications/app-1/activity-instances/i-1-gc-2-3');
    expect((init as RequestInit).headers).toEqual({ Authorization: 'Bot bot-token' });
    // Cached: a second ask costs nothing.
    await resolveActivityLocation('555', 'i-1-gc-2-3');
    expect(fetchMock).toHaveBeenCalledTimes(1);
  });

  it('refuses a caller who is not in the instance', async () => {
    fetchMock.mockResolvedValue(instance(['999']));
    expect((await resolveActivityLocation('555', 'inst-a')).kind).toBe('refused');
  });

  it('a DM instance has no guild', async () => {
    fetchMock.mockResolvedValue(instance(['555'], { channel_id: '111' }));
    expect(await resolveActivityLocation('555', 'inst-dm')).toEqual({
      kind: 'ok',
      location: { channelId: '111', guildId: null },
    });
  });

  it('refuses a missing or malformed instance id without asking Discord', async () => {
    for (const id of [undefined, '', 42, '../../users/@me', 'a'.repeat(200)]) {
      expect((await resolveActivityLocation('555', id)).kind).toBe('refused');
    }
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('remembers an unknown instance and never remembers a transient failure', async () => {
    fetchMock.mockResolvedValue({ ok: false, status: 404, json: async () => ({}) });
    expect((await resolveActivityLocation('555', 'gone')).kind).toBe('refused');
    expect((await resolveActivityLocation('555', 'gone')).kind).toBe('refused');
    expect(fetchMock).toHaveBeenCalledTimes(1);

    fetchMock.mockReset();
    fetchMock.mockResolvedValueOnce({ ok: false, status: 503, json: async () => ({}) });
    expect((await resolveActivityLocation('555', 'flaky')).kind).toBe('unavailable');
    fetchMock.mockResolvedValueOnce(instance(['555']));
    expect((await resolveActivityLocation('555', 'flaky')).kind).toBe('ok');
  });

  it('is unconfigured without an application id or bot token', async () => {
    vi.stubEnv('DISCORD_ACTIVITY_BOT_TOKEN', '');
    vi.stubEnv('DISCORD_BOT_TOKEN', '');
    expect((await resolveActivityLocation('555', 'inst')).kind).toBe('unconfigured');
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('budgets lookups per Discord user', async () => {
    fetchMock.mockResolvedValue({ ok: false, status: 404, json: async () => ({}) });
    for (let i = 0; i < 25; i++) await resolveActivityLocation('budget-user', `made-up-${i}`);
    expect(fetchMock).toHaveBeenCalledTimes(20);
  });
});
