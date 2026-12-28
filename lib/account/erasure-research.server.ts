import { db } from '@/lib/db.server';

/**
 * RMH Research: the member's saved library of papers, the highlights and margin notes on those papers, and their
 * weekly watches on keywords and topics are erased with the account. Account deletion anonymises the `User` row in place, so the `onDelete: Cascade` on the user
 * relations never fires; the rows are deleted here by the member's id. Every row is the member's own and nothing else
 * refers to it. The highlights go first: they belong to saved papers, and deleting them by the member's id says so
 * rather than leaning on the cascade from `ResearchSavedWork`.
 */
export function researchErasureOps(userId: string) {
  return [
    db.researchHighlight.deleteMany({ where: { userId } }),
    db.researchSavedWork.deleteMany({ where: { userId } }),
    db.researchWatch.deleteMany({ where: { userId } }),
  ];
}
