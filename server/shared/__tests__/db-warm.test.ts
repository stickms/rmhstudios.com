import { describe, it, expect, vi } from 'vitest';
import type { Db } from '@/lib/db';
import { warmDb } from '../db-client';

const logger = {
  info: vi.fn(),
  warn: vi.fn(),
  error: vi.fn(),
  debug: vi.fn(),
};

describe('warmDb', () => {
  it('issues one trivial query and logs success', async () => {
    const queryRaw = vi.fn().mockResolvedValue([
      {
        '?column?': 1,
      },
    ]);
    await warmDb(
      {
        $queryRaw: queryRaw,
      } as unknown as Db.Database,
      logger,
    );
    expect(queryRaw).toHaveBeenCalledTimes(1);
    expect(logger.info).toHaveBeenCalledWith(
      expect.objectContaining({
        event: 'db_warmed',
      }),
    );
  });

  it('never throws: a failed warm-up only logs', async () => {
    const queryRaw = vi.fn().mockRejectedValue(new Error('db down'));
    await expect(
      warmDb(
        {
          $queryRaw: queryRaw,
        } as unknown as Db.Database,
        logger,
      ),
    ).resolves.toBeUndefined();
    expect(logger.warn).toHaveBeenCalledWith(
      expect.objectContaining({
        event: 'db_warm_failed',
      }),
    );
  });
});
