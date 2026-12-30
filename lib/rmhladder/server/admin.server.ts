import { db } from "@/lib/db.server";

/** The stored flag, read now, as the Ladder's server functions read it. */
export async function isLadderAdmin(userId: string): Promise<boolean> {
  const admin = await db.user.findUnique({
    where: { id: userId },
    select: { isAdmin: true },
  });
  return Boolean(admin?.isAdmin);
}
