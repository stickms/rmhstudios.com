import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { db } from '@/lib/db.server';
import { z } from 'zod';
import { getShopItem } from '@/lib/shop/catalog';
import { invalidateUserDisplay } from '@/lib/user-display.server';
import { equipShopItemApi } from '@/lib/shop/shop.contract';

/**
 * POST /api/shop/equip — equip or unequip an owned cosmetic.
 * Body: { itemId, equipped }. Equipping one item unequips others of the same kind.
 */
const schema = z.object({ itemId: z.string().min(1).max(64), equipped: z.boolean() });

export const route = apiRoute('/api/shop/equip', {
  POST: implement(
    equipShopItemApi,
    { body: schema, allowEmptyBody: true },
    async ({ session, body }) => {
      const item = getShopItem(body.itemId);
      if (!item) return Response.json({ error: 'Item not found' }, { status: 404 });
      const userId = session.user.id;

      const owned = await db.userInventory.findUnique({
        where: { userId_itemId: { userId, itemId: item.id } },
        select: { id: true },
      });
      if (!owned) return Response.json({ error: 'You do not own this item' }, { status: 403 });

      if (body.equipped) {
        // Only one item per kind may be equipped.
        await db.$transaction([
          db.userInventory.updateMany({
            where: { userId, kind: item.kind, equipped: true },
            data: { equipped: false },
          }),
          db.userInventory.update({
            where: { userId_itemId: { userId, itemId: item.id } },
            data: { equipped: true },
          }),
        ]);
      } else {
        await db.userInventory.update({
          where: { userId_itemId: { userId, itemId: item.id } },
          data: { equipped: false },
        });
      }

      // The equipped-cosmetics set feeds the cached feed author display —
      // drop it so the user's own next feed read reflects the change now.
      invalidateUserDisplay(userId);

      return Response.json({ success: true, equipped: body.equipped });
    },
  ),
});
