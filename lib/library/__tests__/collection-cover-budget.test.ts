/**
 * A collection cover is a paid xAI image, so it spends from the site-wide daily image budget like every other image
 * path (`tryConsumeImageBudget`): when the day is spent, no image is generated. It used to skip the budget, so one
 * member could spend the whole xAI credit.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({
  budget: vi.fn(async () => true),
  generate: vi.fn(async (_input: unknown) => ({ data: [] as { url?: string }[] })),
  findUnique: vi.fn(async (_args: unknown) => ({
    id: 'col-1',
    ownerUserId: 'owner',
    title: 'Sea stories',
    description: '',
  })),
}));

vi.mock('@/lib/rmhark-ai/image-budget.server', () => ({ tryConsumeImageBudget: h.budget }));
vi.mock('@/lib/prisma.server', () => ({
  prisma: { libraryCollection: { findUnique: h.findUnique, update: vi.fn() } },
}));
vi.mock('@/lib/admin-audit.server', () => ({ logAdminAction: vi.fn() }));
vi.mock('@/lib/storage/s3.server', () => ({ putObject: vi.fn() }));
vi.mock('openai', () => ({
  default: class {
    images = { generate: h.generate };
  },
}));

import { generateCollectionCover } from '@/lib/library/collections.server';

const owner = { id: 'owner', isAdmin: false };

beforeEach(() => {
  vi.stubEnv('XAI_API_KEY', 'test-key');
  vi.stubEnv('XAI_IMAGE_ENABLED', 'true');
  h.budget.mockClear();
  h.generate.mockClear();
});

describe('generateCollectionCover and the daily image budget', () => {
  it('generates nothing once the day is spent', async () => {
    h.budget.mockResolvedValueOnce(false);
    const result = await generateCollectionCover(owner, 'col-1');
    expect(result).toMatchObject({ ok: false, status: 429 });
    expect(h.budget).toHaveBeenCalledTimes(1);
    expect(h.generate).not.toHaveBeenCalled();
  });

  it('reserves a slot before each paid call', async () => {
    await generateCollectionCover(owner, 'col-1');
    expect(h.budget).toHaveBeenCalledTimes(1);
    expect(h.generate).toHaveBeenCalledTimes(1);
  });

  it('spends no budget for someone who may not manage the collection', async () => {
    const result = await generateCollectionCover({ id: 'stranger', isAdmin: false }, 'col-1');
    expect(result).toMatchObject({ ok: false, status: 403 });
    expect(h.budget).not.toHaveBeenCalled();
    expect(h.generate).not.toHaveBeenCalled();
  });
});
