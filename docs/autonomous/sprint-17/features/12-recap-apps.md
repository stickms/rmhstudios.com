# 12 — Games and apps in the weekly recap and Wrapped

Surface: the weekly recap on `/progress` gains a "Games and apps" section, and Wrapped gains the year's desk, Slice It,
RMHBox and arcade figures beside its play time. Wave 6. Namespace `recap-apps`. Site tier.

**Who, how often, what before:** every member who opens their weekly recap sees what they played as well as what they
posted; before, the recap (`generateWeeklyRecap`) counted only posts, likes and followers, so a member who spent the week
on the desk and in RMHBox got an empty recap.

## User story

As a member who mostly plays, I want my weekly recap to say "12 desk puzzles, a 9-day streak, 40 Slice It runs with a
best of 97.4 %, 6 RMHBox matches and 2 wins", so that the recap is about how I actually use the site.

## Requirements elicitation

- **What exists (verified):**
  - `lib/ai/recap.server.ts` (`WeeklyRecap`, `generateWeeklyRecap(userId)`: feed statistics and a narrative), cached by
    `lib/recap.server.ts`, shown on `app/routes/_site/progress.tsx`.
  - `lib/wrapped/wrapped.server.ts` (`WrappedStats`: "the fixed, reviewable set of facts the narrative model may see")
    and `lib/wrapped/play.ts` (`summarizePlay`: play time and titles from `GamePlaytimeDay`; deliberately outside
    `WrappedStats`).
  - Sources: `DailyPuzzleScore` (`userId`, `gameMode`, `dateKey`, `dnf`), `SliceRun` (`userId`, `accuracy`, `cleared`,
    `createdAt`; index `[userId, createdAt desc]`), `RMHboxMatchPlayer` (`userId`, `rank`, `wasWinner`, `createdAt`;
    index `[userId]`), `ArcadeSeedRun` (`userId`, `kind`, `score`, `finishedAt`), `GamePlaytimeDay` (`[userId, day]`).
  - The desk streak helper in `lib/daily-puzzles/stats.server.ts`.
- **Decisions:**
  - **One shared module** `lib/recap/apps.server.ts` `appActivity(userId, from, to)` returns counts only: desk solves
    and the best streak inside the window, Slice It cleared runs and best accuracy, RMHBox matches and wins, arcade daily
    runs finished, and the top three games by play time. Each source is one bounded aggregate (`count`, `aggregate`,
    `groupBy`), never a row list.
  - **The narrative model never sees these figures** (Wrapped's own rule for play): they render as a plain section
    beside the narrative. Nothing about apps is added to `WrappedStats` or the recap's model input.
  - **Empty sources are omitted;** a member with none sees no section.
  - **Privacy:** these are the member's own figures, shown only to them; nothing is added to any public profile.
  - **Wrapped:** the year's figures from the same function with the year's window, in the play section.

## Functional requirements

1. FR-1 `lib/recap/apps.server.ts` and `lib/recap/apps.ts` (pure: which lines to show, ordering).
2. FR-2 `lib/recap.server.ts` adds `apps` to the cached weekly payload (the cache key gains a version suffix so old
   entries are not read with the new shape); `lib/ai/recap.server.ts` is not changed.
3. FR-3 `lib/wrapped/wrapped.server.ts` adds `apps` beside `play` (outside `WrappedStats`).
4. FR-4 UI `components/feed/RecapApps.tsx` (new) rendered by `components/feed/RecapColumn.tsx` on `/progress`, and the
   new lines in `components/feed/WrappedColumn.tsx`'s play section (rows on rules, `t-meta` figures, R3).

## Non-functional requirements

- **Cost:** five aggregates, each on an index that leads with `userId`; the weekly payload is cached as the recap is.
- **Query shapes:** `finishedAt` and `score` on `ArcadeSeedRun` are optional; `dnf` is optional; `accuracy` is a
  required float (no `nulls` ordering).
- **Style tiers:** `components/feed/` is site tier; the new component imports nothing from an app-tier folder
  (`lib/__tests__/style-tiers.test.ts`).

## Testing requirements

- Main suite `lib/recap/__tests__/apps.test.ts` (`shapeChecked`, `assertJsonSafe`): each source's window, empty
  sources omitted, best streak inside the window, no row lists read.
- Product suite `lib/recap/__tests__/apps.product.test.ts`: line selection and order.
- A test that `generateWeeklyRecap`'s model input is unchanged (the apps figures never reach it).
- The recap and Wrapped tests that exist (`lib/wrapped/__tests__/`), snapshot updates named in the report.

## Acceptance criteria

- [ ] A member who played this week sees the games and apps section on `/progress` with correct counts.
- [ ] A member who only posted sees the recap as before.
- [ ] Wrapped shows the year's figures; the narrative text does not mention them.

## Out of scope

RMHType, RMHStudy and reading figures (their own sprints' summaries already show them), comparisons with friends.
