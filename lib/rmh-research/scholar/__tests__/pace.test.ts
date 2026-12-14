import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PaceBusyError, resetPaceForTests, takeSlot } from '../net/pace.server';

beforeEach(() => resetPaceForTests());
afterEach(() => vi.unstubAllEnvs());

describe('takeSlot (in process, no Redis)', () => {
  it('spaces calls by the source gap', async () => {
    const start = Date.now();
    await (await takeSlot('openalex', { maxWaitMs: 2_000 }))();
    await (await takeSlot('openalex', { maxWaitMs: 2_000 }))();
    expect(Date.now() - start).toBeGreaterThanOrEqual(100);
  });
  it('holds a lease per call and refuses as busy past the max wait', async () => {
    const release = await takeSlot('crossref:list', { maxWaitMs: 2_000 });
    await expect(takeSlot('crossref:list', { maxWaitMs: 200 })).rejects.toBeInstanceOf(PaceBusyError);
    await release();
  });
  it('never waits for ROR', async () => {
    await (await takeSlot('ror', { maxWaitMs: 0 }))();
    await expect(takeSlot('ror', { maxWaitMs: 0 })).rejects.toBeInstanceOf(PaceBusyError);
  });
  it('refuses arXiv in production without Redis (one request at a time needs one shared clock)', async () => {
    vi.stubEnv('NODE_ENV', 'production');
    await expect(takeSlot('arxiv', { maxWaitMs: 10_000 })).rejects.toBeInstanceOf(PaceBusyError);
  });
});
