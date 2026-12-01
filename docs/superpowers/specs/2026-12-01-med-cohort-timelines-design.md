# RMH Med Schools: "people like you" cohorts and anonymized profiles (design)

Status: revised 2026-12-01 for the owner's decisions below; awaiting approval. Scope: `features/medschools/` (scrape,
prisma, engine, api, ui). Builds on `2026-11-30-med-interview-flows-design.md` (merged, PR 1937).

## Owner decisions (2026-12-01)

- Build BOTH the cohort aggregates (A) and browsable anonymized profiles (B).
- The nearest group is `COHORT_K = 30`; the minimum candidates is `COHORT_MIN = 5`.
- The Admit scraper captures all the per-member data it can safely hold (owner 2026-12-01: "capture all data"), stored against
  the hashed member id. The boundary on "all" is in "What the scraper may capture" below.
- Mobile friendliness is a hard requirement.

## Intent

The shipped flows section answers "where else did people who interviewed here interview" the same way for every
viewer. The owner wants it to be about the viewer: the Admit members closest to "you" (program, schools, interview
timing, GPA and MCAT), as aggregate timelines and averages and as browsable anonymized profiles ranked by closeness,
with the Sankey moved into that view and the long other-schools list in a scrollable card.

## Goals

- A "People like you" section on the school page's Interviews overview. Signed in with tracker data: the nearest 30
  members to the viewer. Otherwise: today's public cohort (everyone who interviewed at this school).
- A: aggregates over the group: median timing, a weekly timeline, the outcome mix, the Sankey, the other-schools list.
- B: a ranked list of anonymized profile cards for the same group, closest first.
- GPA and MCAT per member, from Admit, keyed by `personHash`, used to rank and to show as bands.
- Phone first: usable at 390px, as good at 1280px, Day and Night, mirrored in Arabic.

## Non-goals and anti-goals

- Never stored, logged, returned or fetched (these identify a person or link back to them): `user_id` and any other raw
  id, display name or username, avatar or any image, links or handles, `admit_score`, any free text, and any link back to
  the Admit profile. The hostile-fixture needles stay forbidden everywhere.
- Not stored even though Admit may hold them: sensitive personal categories (race or ethnicity, gender, sexual
  orientation, disability, immigration or citizenship, religion, family income). They add re-identification and harm risk
  to a ranked, browsable list and add little to a timeline match.
- No exact GPA or MCAT in any response; bands only. No exact dates in a profile card; cycle-relative weeks only.
- No stable profile id in any response and no endpoint that enumerates beyond the nearest 30.
- Not a failure to avoid: calling profiles "anonymous". They are pseudonymous at rest and coarsened in public.

## Re-identification risk, stated plainly

GPA band + MCAT band + program + a school list + interview weeks is a close fingerprint for anyone who can read the
member's public Admit profile, and the floor of 3 protects aggregates, not a card. The owner has chosen to build B, so the
design adds defences and the docs say what remains:

1. Cards show GPA in 0.1 bands and MCAT in 5-point bands, never the value.
2. A card's schools are named only when at least 3 members of the viewer's group also interviewed there; every other
   school shows as "another school" with its week. Timing is cycle-relative weeks, not dates.
3. A card is shown only if its generalized class (program, GPA band, MCAT band) has at least 3 members in the group.
4. Cards have no id; they are returned in rank order with no score, fixed at the nearest 30 whatever the query, and the
   response is `no-store`, signed-in only, rate limited. Nothing pages past 30.
5. Public (signed-out) viewers get aggregates only. Cards need a signed-in viewer.
6. The stats collection ships behind `MEDSCHOOLS_PERSON_STATS_ENABLED`, default off, and the owner should confirm that
   Admit.org's terms and robots allow reading these fields before turning it on.

What remains: someone who knows a person's school list and the right bands can still pick their card out of a group of
30, and an account farm can probe with many tracker inputs. The docs say so and do not claim more.

## Constraints

- The viewer's tracker is private; every endpoint that reads it is a `me/` route (auth required, `Cache-Control:
  private, no-store`). The public flows endpoints stay user-independent and keep their contracts.
- The group is the nearest `COHORT_K = 30` members, never a filter result, and is shown only with at least
  `COHORT_MIN = 5` candidates. Every number keeps `FLOW_K_FLOOR = K_FLOOR = 3` and `shownCount`.
- Admit only, never summed with another source. Copy says "Admit.org members", never "applicants".
- The scraper stays polite (backfill spacing, daily quota, robots, three-strike halt). The profile query may add only the
  allowlisted fields below, and the tests pin exactly that allowlist.
- App tier (`--app-*` tokens), `design.md`, `docs/page-consistency.md`; strings via `t("key", { defaultValue })` and
  `pnpm i18n:extract`.

## Approaches

- **A + B on one private cohort (chosen).** One server function picks the nearest 30; A returns aggregates over them, B
  returns coarsened cards of them. Both come from the same group, so they always agree.
- **B with exact detail** (exact dates, exact stats, full school lists). Rejected as the default: it makes the card a
  fingerprint. It can be a later owner switch if wanted.
- **Public query-string cohorts** (`?schools=a,b`). Rejected: typed inputs read back tiny groups, which the fixed group
  size is meant to stop.

## Design

1. **More data from Admit (scrape).**
   - **What the scraper may capture.** Every non-identifying, non-sensitive field a profile exposes: GPA (overall and
     science where given), MCAT (total and sections), home state or in-state status for the school, degree and program
     flags, graduation or gap year, major, research and clinical hours and other counts the profile carries, and the
     dated history it already reads. The exact field names are NOT known from here: the profile query today selects only
     `md_phd` and `history`. The owner (or an approved one-off run on the existing polite session and quota) captures one
     real, redacted profile response as a fixture, and the allowlist is written from that, field by field, each marked
     "kept" or "excluded: identifying or sensitive". The builder must not guess names or introspect the live site outside
     the job's quota.
   - `PROFILE_FLAG` (`scrape/adapters/admit/queries.ts`) selects only that allowlist. The query test changes from "no gpa or
     mcat" to an exact allowlist test (the kept fields, `md_phd`, `history`) that still forbids `user_id`,
     `display_name`, avatar, `admit_score`, the sensitive categories and every field not on the list.
   - `HistoryEvent` stays as is. `AdmitProfile` gains `stats` (one typed, range-validated field per kept column, else null; for example GPA 0 to 4.0 and
     MCAT 472 to 528).
   - New table `MedAdmitPersonProfile` (`med_admit_person_profile`): `personHash` (primary key), `program`,
     `cycleYear`, `gpa Decimal?`, `mcat Int?`, `fetchedAt`, plus one nullable typed column per kept field. No free text,
     no JSON blob of the raw reply (a blob would keep fields the allowlist excluded). No relation to any other table. Written by the same jobs that
     write person events, only when the flag is on and the person secret is set.
   - Backfill: a `MedAdmitMember.personProfileAt` stamp, same refetch-once pattern as `personAt`.
2. **Similarity (`engine/similarity.ts`, pure).** `score(viewer, person)` in 0..1 from: overlap of interview schools
   (Jaccard), program match, interview timing on shared schools (days of cycle apart, capped), and closeness of GPA and
   MCAT where both sides have them (the viewer's come from the private `MedApplicantProfile`). Weights are the builder's
   call. `nearest(viewer, people, K)` returns the K best, ties broken by a keyed hash, or `null` under `COHORT_MIN`.
3. **Viewer profile (server, private).** From the tracker (program, applied schools, interview milestone days of cycle)
   and `MedApplicantProfile` (GPA, MCAT) when present. Nothing from it is stored or logged.
4. **Aggregation.** `buildFlows` over the chosen group's rows gives base, edges, weeks and outcomes as today.
5. **Cards (`engine/cards.ts`, pure).** `cardsOf(group, viewerCohort)` returns coarsened cards: program, GPA band, MCAT
   band, the interview weeks, the outcomes, and schools by name only where the group has 3 or more, else "another
   school". Drops any card whose generalized class has fewer than 3 members.
6. **Endpoints.** `GET /api/medschools/me/cohort?school=&cycle=` returns `{ mode, basis, flows, cards }` (cards empty
   unless signed in and the flag is on). Both aggregates and cards are `no-store`, write-tier rate limited. The existing
   public `schools/$slug/flows` is unchanged.
7. **UI.** One "People like you" section, two views: a segmented control, "Summary" (A) and "Profiles" (B).
   - **Phone (under 600px):** one column. Summary: the flow as a ranked bar list (school, bar, share, members), rows at
     least 44px, no Sankey. Profiles: full-width cards, one per row, each card a short stack (program, bands, a compact
     week strip, outcomes). The other-schools card is bounded to `min(24rem, 60dvh)`, scrolls inside itself with
     `overscroll-behavior: contain`, a sticky header and an edge fade, and is keyboard-focusable and labelled. The page
     never scrolls sideways.
   - **600px and up:** the Sankey (sized to its container, labels never under 12px) beside the same scrollable list;
     cards in a two-column grid.
   - Arabic: logical properties throughout; the Sankey flips with `dir`.
8. **Docs.** `features/medschools/CLAUDE.md`: the revised anonymity claim, the stats allowlist, the table, the flag, the
   endpoints, the defences and what remains.

## Left to the builder

- Which kept fields also feed similarity beyond GPA and MCAT (state, hours); similarity weights and caps; the Sankey sizing technique; whether "People like you" is its own `?itab=` sub-tab; the
  rate-limit tier; the card layout details; the real field names (see 1).

## My calls (not discussed with the owner)

- Bands (GPA 0.1, MCAT 5), schools named only at 3 or more, cards need a signed-in viewer, flag default off.
- Cards show cycle-relative weeks, not dates.
- Viewer matching uses the tracker and the private stats profile, not saved lists.
- Current cycle only; below 600px the Sankey becomes a bar list.

## Verification

- Engine tests: similarity ordering, stable tie-break, `null` under `COHORT_MIN`, exactly K chosen, band rounding, class
  floor, school-name suppression, no person key in any output.
- Scrape tests: the allowlist test (exactly `md_phd`, history, `gpa`, `mcat`), range validation, nothing else stored,
  hostile fixtures still leak no id or name, flag off writes nothing.
- API tests: signed-out refused for cards; no tracker returns the fallback; `no-store`; no key in body or logs.
- Privacy pins extended: only the cohort loader joins the tracker, stats profile and person tables.
- UI: component tests, then Playwright screenshots at 390px and 1280px, Day and Night, Arabic; no horizontal scroll at
  390px. Fix the shipped Sankey (its labels render near 7px at 390px).
