import { beforeEach, describe, expect, it, vi } from 'vitest';

// Redis is configured but every call fails (a timeout, a failover): the helpers answer null.
vi.mock('@/lib/redis.server', () => ({
  redisEnabled: () => true,
  redisStateConfigured: () => true,
  redisPaceSlot: vi.fn(async () => null),
  redisLeaseAcquire: vi.fn(async () => null),
  redisLeaseRelease: vi.fn(async () => undefined),
}));

import { redisLeaseAcquire, redisPaceSlot } from '@/lib/redis.server';
import { PACE, PaceBusyError, resetPaceForTests, takeSlot } from '../net/pace.server';

beforeEach(() => resetPaceForTests());

describe('takeSlot when Redis is configured but failing', () => {
  it('refuses the sources with a site-wide rate rather than pacing per process', async () => {
    for (const key of ['arxiv', 'pubmed', 'crossref:list', 'crossref:single']) {
      await expect(takeSlot(key, { maxWaitMs: 1_000 })).rejects.toBeInstanceOf(PaceBusyError);
    }
  });
  it('paces the others in this process', async () => {
    await (await takeSlot('openalex', { maxWaitMs: 1_000 }))();
    await (await takeSlot('datacite', { maxWaitMs: 1_000 }))();
  });
});

describe('a shared lease', () => {
  it('lives through the slot wait and the whole request', async () => {
    vi.mocked(redisLeaseAcquire).mockResolvedValueOnce(true);
    vi.mocked(redisPaceSlot).mockResolvedValueOnce(0);
    const release = await takeSlot('opencitations', { maxWaitMs: 2_000 });
    await release();
    const ttl = vi.mocked(redisLeaseAcquire).mock.calls.at(-1)?.[3] ?? 0;
    expect(ttl).toBeGreaterThanOrEqual(PACE.opencitations!.timeoutMs + 2_000 + 1_900);
  });
});

