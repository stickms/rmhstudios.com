# RMH Med Schools: "people like you" cohort timelines (design)

Status: draft for owner approval, 2026-12-01. Approach A is my pick; the owner has not yet confirmed A over B.
Scope: `features/medschools/` (engine, api, ui). Builds on `2026-11-30-med-interview-flows-design.md` (merged, PR 1937).

## Intent

The shipped flows section answers "where else did people who interviewed here interview", the same for every viewer. The
owner wants it to be about the viewer: timelines and averages of the Admit members closest to "you" (program, schools,
interview timing, current standing), the Sankey moved into that view, and the long other-schools list put in a
scrollable card because it overlaps a lot. It must work well on a phone.

## Goals

- A "People like you" card on the school page's Interviews overview: the nearest Admit members to the signed-in viewer,
  shown as aggregates: median interview timing, a weekly timeline, the outcome mix, and the Sankey of where they also
  interviewed.
- Signed out, or with no tracker data, the card falls back to today's public cohort (everyone who interviewed at this
  school); the shipped public endpoint keeps its contract.
- The other-schools list becomes a bounded, scrollable card.
- Mobile first: usable at 390px, as good at 1280px, Day and Night, and mirrored in Arabic.

## Non-goals and anti-goals

- No individual timeline, row, rank position or "member #3" anywhere, public or private. Ranking is inside the server;
  only aggregates over the nearest group leave it.
- No ranking by GPA or MCAT: the Admit scraper deliberately never reads them (the profile query selects only the MD-PhD
  flag and dated history, and tests fail if a stat appears). The viewer's own stats stay private and are not compared.
- No new scraping and no new stored person fields. The person table (`med_admit_person_event`) is the only input.
- Failure even if it works: anything that lets a viewer narrow the group to one person (see "Probing" below).

## Constraints

- The viewer's tracker is private. The matching endpoint is a `me/` route: auth required, `Cache-Control: private,
  no-store`, never shared-cached; the public endpoints stay user-independent (`medschools-private.test.ts` pins that).
- The group is the nearest `COHORT_K = 20` members, not "everyone matching a filter", and is shown only when at least
  `COHORT_MIN = 10` candidates exist. Every number in it keeps the `FLOW_K_FLOOR = K_FLOOR = 3` floor and `shownCount`.
- Admit only, never summed with another source. Copy says "Admit.org members", never "applicants".
- UI follows the app tier (`--app-*` tokens), `design.md` and `docs/page-consistency.md`; new strings via
  `t("key", { defaultValue })` and `pnpm i18n:extract`.

## Approaches

- **A. Private cohort aggregates (chosen).** `GET /api/medschools/me/cohort?school=` reads the viewer's tracker, ranks
  members server-side with a pure similarity function, takes the nearest 20, and returns aggregates only. Fixed-size
  nearest neighbours resist probing; no row leaves the server.
- **B. Browsable individual timelines.** Coarsen each person to cycle-relative weeks and generalized schools and list
  them ranked. Rejected: a timeline of schools, dates and outcomes is the fingerprint that re-identifies a person to
  anyone who can see their public Admit profile, and the coarsening that would fix that removes the detail that makes the
  list useful. The floor of 3 protects aggregates, not a row.
- **C. Public query-string cohorts** (`?schools=a,b&program=PHD`). Rejected: anyone can type an exact school set and read
  back a very small group, which is the probe the fixed-size group is meant to stop.

## Design (A)

1. **Viewer profile (server, from the private tracker).** The signed-in member's current cycle: program (from their
   applications), the schools they applied to, and the day of cycle of their interview milestones. No tracker means the
   public fallback. Nothing from the profile is stored or logged.
2. **Similarity (`engine/similarity.ts`, pure).** `score(viewer, person)` in 0..1 from three parts: overlap of interview
   schools (Jaccard), same program, and how close their interview timing is on the schools they share (days of cycle
   apart, capped). Weights are the builder's call; ties break on a keyed hash of the person so the order is stable but
   reveals nothing. `nearest(viewer, people, K)` returns the K best with score above 0, or `null` under `COHORT_MIN`.
3. **Aggregation.** Reuse `buildFlows` on the chosen group's rows: base, edges (Sankey and list), weeks, outcomes. It
   already floors every cell at 3 and rounds shown counts.
4. **Endpoint.** `GET /api/medschools/me/cohort?school=<slug>&cycle=` via `implement()`, `auth: 'required'`, a write-tier
   rate limit (it is probe-shaped), no cache. Response is `MedSchoolFlowsRes` plus `{ mode: 'you', basis: string[] }`,
   where `basis` names the signals used ("program, 3 shared schools"), never members.
5. **UI.** One component, two modes:
   - Header: "People like you" (signed in with tracker data) or "Everyone who interviewed here" (fallback), with a one-line
     basis and "Admit.org members, not all applicants".
   - **Phone (under 600px):** a single column. The flow is a ranked list of rows (school, a proportional bar, share,
     members), each at least 44px tall; the Sankey is not drawn. The weekly timeline is a bar list as today. The
     other-schools card is bounded to `min(24rem, 60dvh)`, scrolls inside itself with `overscroll-behavior: contain`, a
     sticky header and a visible fade at the edge, is keyboard-focusable with a label, and page scroll never goes sideways.
   - **600px and up:** the Sankey (sized to its container, labels never below 12px) beside or above the same scrollable list.
   - Arabic: layout mirrored with logical properties; the Sankey flips with `dir`.
6. **Docs.** `features/medschools/CLAUDE.md`: a "Cohort timelines" section, the rule that a private endpoint is the only
   place the tracker meets the person table, and the probing notes below.

## Probing (the residual risk)

A viewer can type any tracker they like. Defences: a fixed group size of 20 (any tracker yields the same-size group, so
"fewer matches" is never a signal), a minimum of 10 candidates, the per-cell floor of 3 on every number, rounding above
20, no per-person output, no tie order exposed, and a rate limit. What remains: someone with many accounts could still run
many probes, and a rare school combination in a small cohort stays identifying to someone who already knows it. State it
in the docs and do not claim more.

## Left to the builder

- The exact similarity weights and the timing cap; start simple and keep it one pure, tested function.
- The Sankey sizing technique (container measurement vs a fixed breakpoint) and the scroll-card affordances.
- Whether the signed-in "you" view lives in the Interviews overview or as its own sub-tab (`?itab=`), keeping the public
  fallback where it is.
- The rate-limit tier name.

## My calls (not discussed with the owner)

- `COHORT_K = 20`, `COHORT_MIN = 10`.
- Viewer matching uses the tracker only (not saved lists or stats).
- Admit-only, current cycle only.
- Below 600px the Sankey is replaced by a ranked bar list because its labels cannot be legible at 390px.

## Verification

- Engine tests: similarity ordering, stable tie-break, `null` under `COHORT_MIN`, exactly K members chosen, no output
  field carries a person key.
- API tests: signed-out is refused; no tracker returns the fallback mode; response and logs contain no person key; the
  response is `no-store`.
- Privacy pins extended (`flows-privacy.server.test.ts`): only the cohort loader joins tracker and person table.
- UI tests at the component level, then screenshots with Playwright at 390px and 1280px, Day and Night, and Arabic, and a
  check that the page has no horizontal scroll at 390px. Also fix the shipped Sankey (its text is about 7px at 390px).
