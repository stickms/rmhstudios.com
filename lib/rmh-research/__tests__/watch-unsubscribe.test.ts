/**
 * The weekly watch email's one-click unsubscribe (`?list=research`): the GET only asks, the POST turns the email off
 * on every one of the member's watches and keeps the watches. A token is bound to its list, so a watch link cannot
 * unsubscribe from the site digest and a digest link cannot touch the watches. The tokens are really signed.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const m = vi.hoisted(() => ({ watchUpdateMany: vi.fn(), prefUpsert: vi.fn() }));
vi.mock('@/lib/prisma.server', () => ({
  prisma: { researchWatch: { updateMany: m.watchUpdateMany }, notificationPreference: { upsert: m.prefUpsert } },
}));
vi.mock('@/lib/notifications.server', () => ({ invalidateNotificationPrefs: vi.fn() }));
vi.mock('@tanstack/react-router', () => ({ createFileRoute: () => (cfg: unknown) => ({ options: cfg }) }));

vi.stubEnv('BETTER_AUTH_SECRET', 'test-secret-for-unsubscribe-tokens-0123456789');
const { signUnsubToken } = await import('@/lib/email/unsubscribe');
const { Route } = await import('../../../app/routes/api/email/unsubscribe');

type Handler = (a: { request: Request }) => Promise<Response>;
const { GET, POST } = (Route as unknown as { options: { server: { handlers: { GET: Handler; POST: Handler } } } }).options.server.handlers;

let ip = 0;
const req = (method: 'GET' | 'POST', token: string, list?: string) =>
  new Request(`https://rmhstudios.com/api/email/unsubscribe?token=${encodeURIComponent(token)}${list ? `&list=${list}` : ''}`, {
    method,
    headers: { 'cf-connecting-ip': `10.7.0.${ip++ % 250}`, 'content-type': 'application/x-www-form-urlencoded' },
    ...(method === 'POST' ? { body: 'List-Unsubscribe=One-Click' } : {}),
  });

beforeEach(() => {
  m.watchUpdateMany.mockReset().mockResolvedValue({ count: 2 });
  m.prefUpsert.mockReset().mockResolvedValue({});
});

describe('unsubscribe from the weekly watch email', () => {
  it('asks on GET and writes nothing', async () => {
    const res = await GET({ request: req('GET', signUnsubToken('user-1', undefined, 'research'), 'research') });
    const html = await res.text();
    expect(html).toContain('weekly RMH Research emails about the topics you watch');
    expect(html).toContain('&amp;list=research');
    expect(m.watchUpdateMany).not.toHaveBeenCalled();
  });

  it('turns the email off on every watch of the member on POST, and keeps the watches', async () => {
    const res = await POST({ request: req('POST', signUnsubToken('user-1', undefined, 'research'), 'research') });
    expect(res.status).toBe(200);
    expect(await res.text()).toContain('unsubscribed');
    expect(m.watchUpdateMany).toHaveBeenCalledWith({ where: { userId: 'user-1', email: true }, data: { email: false } });
    expect(m.prefUpsert).not.toHaveBeenCalled();
  });

  it('refuses a token signed for another list, either way round', async () => {
    await POST({ request: req('POST', signUnsubToken('user-1'), 'research') });
    await POST({ request: req('POST', signUnsubToken('user-1', undefined, 'research')) });
    expect(m.watchUpdateMany).not.toHaveBeenCalled();
    expect(m.prefUpsert).not.toHaveBeenCalled();
  });
});
