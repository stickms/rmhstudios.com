/**
 * What a new trade offer is built from: the partner and what each side holds. The route loader
 * (`app/routes/games/trades.new.$id.tsx`) and GET /api/games/trades/composer/$id both call it.
 */
import { db } from '@/lib/db.server';
import { userDisplaySelect, resolveUserDisplay } from '@/lib/user-display';
import { getTradeInventories, TradeError } from '@/lib/cards/trades.server';

/** Null for a member who does not exist, for strangers and for yourself: there is no composer to show. */
export async function tradeComposer(viewerId: string, partnerId: string) {
  const user = await db.user.findUnique({
    where: { id: partnerId },
    select: userDisplaySelect,
  });
  if (!user) return null;
  try {
    const inventories = await getTradeInventories(viewerId, partnerId);
    const d = resolveUserDisplay(user as Parameters<typeof resolveUserDisplay>[0]);
    return {
      partner: {
        userId: partnerId,
        handle: (user as { handle?: string | null }).handle ?? null,
        name: d.name ?? 'Player',
        image: d.image ?? null,
      },
      inventories,
    };
  } catch (e) {
    if (e instanceof TradeError) return null;
    throw e;
  }
}
