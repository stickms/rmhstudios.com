import { db } from '@/lib/db.server';
import type { ModMacroDTO } from './macros';

const MAX_PER_SCOPE = 50;
const select = { id: true, title: true, body: true } as const;

/** `communityId` null = the site-wide (admin) set. */
export function listMacros(communityId: string | null): Promise<ModMacroDTO[]> {
  return db.modMacro.findMany({
    where: { communityId },
    orderBy: { createdAt: 'desc' },
    take: MAX_PER_SCOPE,
    select,
  });
}

export async function createMacro(
  communityId: string | null,
  createdById: string,
  input: { title: string; body: string },
): Promise<ModMacroDTO | null> {
  if ((await db.modMacro.count({ where: { communityId } })) >= MAX_PER_SCOPE) return null;
  return db.modMacro.create({ data: { communityId, createdById, ...input }, select });
}

export async function deleteMacro(communityId: string | null, id: string): Promise<boolean> {
  const { count } = await db.modMacro.deleteMany({ where: { id, communityId } });
  return count > 0;
}
