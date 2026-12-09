/**
 * Homes AI listing photos spend the member's own daily allowance before the
 * global image budget (money / availability criterion).
 *
 * The global daily cap is shared with the RMHark bot and the avatar
 * generators. With only a per-IP per-minute limit in front of it, one account
 * could drain the day's cap in under two minutes and switch AI images off for
 * everyone. The per-member allowance is checked first, and a member's unit is
 * given back when the global cap then refuses.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => {
  process.env.XAI_API_KEY = 'test-key';
  return {
    user: vi.fn(async (_userId: string) => true),
    global: vi.fn(async () => true),
    release: vi.fn(async (_userId: string) => {}),
    generate: vi.fn(async () => ({ data: [{ url: 'https://x.ai/img.png' }] })),
  };
});

vi.mock('@/lib/rmhark-ai/image-budget.server', () => ({
  tryConsumeUserImageBudget: h.user,
  tryConsumeImageBudget: h.global,
  releaseUserImageBudget: h.release,
}));
vi.mock('openai', () => ({
  default: class {
    images = { generate: h.generate };
  },
}));
vi.mock('@/lib/ai/timed-fetch.server', () => ({ timedAiFetch: fetch }));
vi.mock('@features/slice-it/engine/upload-validation', () => ({ validateImageBuffer: () => ({ ok: true }) }));
vi.mock('@/lib/image-optimize', () => ({
  optimizeImage: async () => ({ buffer: Buffer.from('x'), contentType: 'image/webp', width: 1024, height: 768 }),
}));
vi.mock('@/lib/storage/s3.server', () => ({ putObject: async () => {} }));

const { generateListingImage } = await import('@/lib/homes/ai-image.server');

beforeEach(() => {
  h.user.mockReset().mockResolvedValue(true);
  h.global.mockReset().mockResolvedValue(true);
  h.release.mockReset().mockResolvedValue(undefined);
  h.generate.mockClear();
  vi.stubGlobal(
    'fetch',
    vi.fn(async () => new Response(new Uint8Array([137, 80, 78, 71]))),
  );
});

describe('generateListingImage budget order', () => {
  it('refuses without touching the global budget once the member allowance is spent', async () => {
    h.user.mockResolvedValue(false);
    const res = await generateListingImage('u1', 'a bright kitchen');
    expect('error' in res).toBe(true);
    expect(h.global).not.toHaveBeenCalled();
    expect(h.generate).not.toHaveBeenCalled();
  });

  it('gives the member unit back when the global budget refuses', async () => {
    h.global.mockResolvedValue(false);
    const res = await generateListingImage('u1', 'a bright kitchen');
    expect('error' in res).toBe(true);
    expect(h.user).toHaveBeenCalledWith('u1');
    expect(h.release).toHaveBeenCalledWith('u1');
    expect(h.generate).not.toHaveBeenCalled();
  });

  it('generates when both budgets allow it', async () => {
    const res = await generateListingImage('u1', 'a bright kitchen');
    expect('url' in res).toBe(true);
    expect(h.release).not.toHaveBeenCalled();
    expect(h.generate).toHaveBeenCalledTimes(1);
  });
});
