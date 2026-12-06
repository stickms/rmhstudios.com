/**
 * Sprint 17 additions to the data export (`GET /api/account/export`), returned
 * under the payload's `sprint17` key. Wave 0 owns the wiring in
 * `account.export.server.ts`; each feature adds one property here, under its own
 * anchor line (a dynamic `import()` of its own module), so no feature edits the
 * route.
 */
export async function exportSprint17(userId: string): Promise<Record<string, unknown>> {
  void userId;
  return {
    // Sprint 17 exports (docs/autonomous/sprint-17/plan.md §Anchors)
    // s17-02 party-journal
    partyJournal: await (await import('@features/rmhcharacters/engine/journal.server')).exportPartyJournal(userId),

    // s17-05 tournament-series

    // s17-06 horn-tables

    // s17-10 game-nights
    eventInvites: await (await import('@/lib/events/invites.server')).exportEventInvites(userId),

    // s17-17 desk-streaks

    // s17-20 study-circles
  };
}
