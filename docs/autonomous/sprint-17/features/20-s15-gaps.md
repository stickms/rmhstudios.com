# 20 — Sprint 15's open follow-ups: the House offline clear and chart review reports

Surface: The House Always Wins (`/house-always-wins`) keeps another member's local run when the account read fails
offline; Slice It's chart reviews gain "Report" and a takedown. Wave 5. Namespaces: the fixed files' own
(`c-house-always-wins` and Slice It's `slice-reports`); no new namespace. App tier (L8).

**Who, how often, what before:** members who share a browser and play The House offline stop losing each other's run;
Slice It players who read chart reviews before choosing a chart can report an abusive one; before, the first was a known
data-loss bug (sprint 15 follow-up S15-02) and chart reviews were the one piece of Slice It member text with no report
path (sprint 15's design follow-up).

## User story

As a member who plays The House on a shared laptop, I want my run to survive when someone else signs in while the network
is down. As a Slice It player, I want to report a review that insults a chart's author, and have a moderator remove it.

## Requirements elicitation

- **What exists (verified):**
  - **S15-02:** `lib/house-always-wins/cloud.ts` `resolve()` reads `readLocalRun(identity)` and `self.readCloud()`; when
    the local run is `foreign` and `cloud` is falsy it calls `clearLocal()` and `reload()`. `readCloud()` answers `null`
    both when the account has no save and when the read failed (offline, 5xx), so a failed read clears another
    member's run.
  - **Chart reviews:** `ChartReview` (`prisma/schema/games/slice-it.prisma`: `@@id([chartId, userId])`, `fit`, `fun`,
    `body?`, no `moderatedAt`), listed and aggregated in `features/slice-it/engine/library.server.ts` (`ChartReviewView`,
    `ChartReviewAgg`), served by `features/slice-it/api/slice-it.charts.$id.reviews.server.ts`. Song and song-comment
    reports exist (sprint 14: `features/slice-it/engine/song-reports.server.ts`).
  - The report path and reversible removals as in 02 and 16.
  - **Not taken:** "Who to follow" listing banned members and the deleted-user sentinel (`lib/explore.server.ts`) is in
    the Explore code the owner is redesigning; recorded as an owner follow-up instead.
- **Decisions:**
  - **S15-02:** `readCloud()` returns `{ kind: 'save', save } | { kind: 'none' } | { kind: 'unknown' }`; `resolve()` clears a
    foreign run only on `none` (the server said this account has no save). On `unknown` the foreign run is kept and not
    offered, the store starts empty for this member, and the status line says the account copy could not be read.
    Every caller of `readCloud` is updated.
  - **Chart review reports:** report type `chart-review`, a member-item type, removable; the report's entity id is
    `<chartId>:<userId>` (the composite key; parsed and validated in one helper, `chartReviewKey`), never exposing the
    author's account id to the reporter (the review view's existing author fields are what the client already has; the
    key is built on the server from the review row the client names by chart and author handle). A takedown stamps
    `ChartReview.moderatedAt`; taken-down reviews are excluded from the list **and** the aggregate (`fit`/`fun`
    averages), and the author sees "Removed by a moderator" on their own review. Reversible through removal reviews.
  - **Editing a taken-down review** is refused (`GONE`): replacing it would publish new text past the takedown.

## Functional requirements

1. FR-1 `lib/house-always-wins/cloud.ts`: the tri-state read and the `resolve()` rule; its callers.
2. FR-2 Schema `ChartReview.moderatedAt DateTime?`. Migration `20270125050100_s17_chart_review_takedown`.
3. FR-3 `features/slice-it/engine/chart-review-reports.server.ts` (`chartReviewKey`, target lookup, takedown, restore)
   and the filters in `library.server.ts` (list and aggregate) and the review write path (refuse on a taken-down row).
4. FR-4 The report path lines and `REVERSIBLE_REMOVAL_TYPES` under the anchors; "Report" on each review in Slice It's
   review list (`features/slice-it/ui/SongDetailsPanel.tsx` or the review component it renders).

## Non-functional requirements

- **Query shapes:** `moderatedAt` and `body` are optional; the aggregate's `where` repeats `moderatedAt: null`.
- **Island:** Slice It is an island: the report dialog is opened the way its song reports are
  (`features/slice-it/ui/ReportSongButtons.tsx`).

## Testing requirements

- Main suite `lib/house-always-wins/__tests__/cloud-offline.test.ts`: a failed read keeps a foreign run; a definite
  "none" clears it; the member's own run unaffected.
- Main suite `features/slice-it/engine/__tests__/chart-review-reports.test.ts` (`shapeChecked`, `assertJsonSafe`): key
  parsing (malformed refused), takedown hides from list and aggregate, the author's removed line, edit refused, restore.
- `lib/moderation/__tests__/music-reports.test.ts`, `removal-restore-coverage.test.ts`, the my-reports tests.

## Acceptance criteria

- [ ] With the network off, signing in as a second member no longer deletes the first member's House run.
- [ ] A reported chart review taken down by a moderator disappears and stops counting in the chart's averages.
- [ ] A removal review restores it.

## Out of scope

The Explore "Who to follow" fix (owner follow-up), S15-04 (CDN, an owner call), S15-11 (Hit Dice rules, an owner call).
