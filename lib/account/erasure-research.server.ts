import { prisma } from '@/lib/prisma.server';

/**
 * RMH Research: the member's saved library of papers is erased with the account. Account deletion anonymises the
 * `User` row in place, so the `onDelete: Cascade` on `ResearchSavedWork.user` never fires; the rows are deleted here by
 * the member's id. Each row is the member's own (tags, private note, reading status, last page) and nothing refers to
 * it, so one `deleteMany` takes it all.
 */
export function researchErasureOps(userId: string) {
  return [prisma.researchSavedWork.deleteMany({ where: { userId } })];
}
