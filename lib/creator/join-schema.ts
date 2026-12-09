/** Client-safe request shape for /api/creators/$id/join. */
import { z } from 'zod';

export const joinTierBody = z.object({
  tierId: z.string().min(1).max(64),
  /**
   * The tier price the supporter was shown. The creator can reprice a tier in place, so a different current price
   * charges nothing (409 `PRICE_CHANGED` with the current `price`).
   */
  expectedPrice: z.number().int().min(1).max(1_000_000),
});
