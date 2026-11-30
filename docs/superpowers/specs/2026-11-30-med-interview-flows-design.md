# RMH Med Schools: interview flows and timing (design)

Status: draft for owner approval, 2026-11-30. Scope: `features/medschools/` (scrape, api, engine, ui, prisma).

## Intent

Applicants want to know "where do interviews come from, and when". Today the site shows per-school counts and waves, but
it cannot say "of people who interviewed at X, N% also interviewed at Y", because every Admit event key is per (member,
school, cycle, event type) and so cannot be joined across schools. The owner wants Sankey and "average" charts that
answer this, built by tracking each Admit member under one stable pseudonym.

## Goals

- A school-to-school Sankey: from a school page, "people who interviewed here also interviewed at ..." with percentages.
- Average timing charts: when interviews tend to land (by week of cycle), and typical gap between a school's interview
  invite and the member's other invites. (Builder picks the exact second chart; see "Left to the builder".)
- Backfill from Admit's profile histories, the same way `admit-history` does today.

## Non-goals and anti-goals

- No public per-person profile page, no per-person API, no per-person row in any DTO, cache body, log or export.
- No change to `med_cycle_event`, its `dedupeHash`, or "first report wins" per type. The existing public series stay
  byte-identical.
- Not a failure to avoid: calling this "anonymous" in copy. It is pseudonymous at rest and aggregate in public.
- Admit only. CycleTrack, SDN and RMH tracker data do not feed these charts (spec section 10: never sum sources).

## The anonymity claim, rewritten

The claim in `features/medschools/CLAUDE.md` ("What the anonymity claim is") must change in the same commit. Proposed
wording: public pages and `med_cycle_event` / `med_cycle_count` alone link to no one. A separate server-only table holds
one keyed pseudonym per Admit member and that member's dated interview and decision events; it is read only by the flow job and never
by a public reader. Someone with database access (and the secret) can read a pseudonym's school set, and a rare school
combination could identify a person to someone who already knows it. Do not write it stronger than that.

## Constraints

- Floor: a school pair, base, week or outcome is published only with at least 3 distinct people, the site's one `K_FLOOR`
  (owner's decision 2026-11-30; it was 4 in the first draft). `FLOW_K_FLOOR` is that constant, so they cannot drift.
- Public endpoints stay user-independent, `auth: 'optional'`, public cache, read rate limit (see the CLAUDE.md note on
  `medschools-private.test.ts`).
- Admit politeness unchanged: backfill spacing, daily budget, robots, three-strike halt (`http.ts`).
- Charts are full-screen app tier (`--app-*` tokens), Day/Night, 390px and 1280px, Arabic; chart server HTML with
  scripting off like the other tabs.
- Register new endpoints with `apiRoute`, run `pnpm api:routes`; new Prisma migration; erasure and export registry
  entries are NOT needed because no user account is involved, but the deletion doc gets a line.

## Approaches

- **A. Separate server-only person table (chosen).** New table
  `MedAdmitPersonEvent(personHash, schoolId, cycleYear, program, eventType, occurredAt)`, unique on
  `(personHash, schoolId, cycleYear, eventType)`. The Admit adapters write it beside the existing event commit.
  `personHash` is HMAC of `ADMIT:person:<user id>`, a different input from every existing key, preferably under its own
  secret (`MEDSCHOOLS_PERSON_SECRET`; if absent the job does not run). Public endpoints aggregate it.
- **B. Re-key the existing dedupe hash to be person-only.** Rejected: re-keys every stored event, breaks per-type
  first-report-wins, and puts the linkage in the table the public pages read.
- **C. Store only precomputed pair counts.** Rejected: no incremental dedupe, no timing, no re-floor when the floor
  changes.

Owner chose A, floor 4.

## Design (A)

1. **Schema.** `MedAdmitPersonEvent` as above, index `(schoolId, cycleYear, eventType)` and `(personHash)`. No relation
   to `MedCycleEvent`. Pruned with the same 400-day rule as `med_admit_member`? No: flows need whole cycles, so prune by
   cycle (keep the current and two prior cycle years).
2. **Write path.** `scrape/admit-events.ts` commit gains one extra upsert per mapped history entry (interviews and decisions: acceptance,
   waitlist, rejection, withdrawal; never a secondary or a hold). The id is hashed inside the existing key closure and
   dropped, as today (`admit-anonymization-boundary.test.ts` extends to cover it: no id in the new table, logs or
   returns).
3. **Backfill.** A new pass of `medschools.admit-history` (or a sibling job `medschools.admit-person-backfill`) re-walks
   members from `getAllCycleResults` and fetches each profile once under the daily quota, resumable by a new DONE state
   keyed by `personHash` (kept in a column of the new table family, not in `med_admit_member`). The builder chooses
   job vs pass; either way it is paged, polite and reports a `MedSourceRun`.
4. **Aggregation (engine, pure).** `engine/flows.ts`: given rows `(personHash, schoolId, cycleYear, program,
   occurredAt)` return, for a school X and cycle, `{ base: distinct people with an interview at X, edges: [{ to,
   people, pct }] }`, dropping any edge or base under `FLOW_K_FLOOR`. `pct` is `people / base`, shown rounded to whole
   percent, and `base` is shown rounded down to a multiple of 5 once above 20, so adding one member does not move
   the visible number by one.
5. **API.** `GET /api/medschools/schools/$slug/flows?cycle=&program=` (contract in `medschools.contract.ts`, loader
   in `api/read.server.ts`, registered `apiRoute`, public cache). Returns edges and timing buckets only: no ids, no
   hashes, no per-person order. A school with no qualifying data returns an empty, honest "not enough reports yet".
6. **UI.** A new "Flows" section on the school page (a `SCHOOL_TABS` entry or a section of Interviews; builder
   decides, following `ui/charts/`). Sankey from the school to its top destinations (at most 8, rest grouped as
   "Other" only when the group itself clears the floor), plus the timing chart. Copy states "Reported by Admit.org
   members, not all applicants", names the source, never says "applicants".
7. **Docs.** Update `features/medschools/CLAUDE.md` (claim, new table, endpoint, floor) in the same commit.

## Left to the builder

- Sankey implementation: reuse the in-repo chart primitives if they can lay out flows; otherwise a small hand-rolled SVG
  layout (no new dependency unless needed; if one is added, pin the version).
- Exact second "average" chart (week-of-cycle interview density vs median days between a school's invites).
- Job vs pass for the backfill; exact secret name and its Docker/deploy wiring.
- Whether the program filter (REG, PHD) applies to flows in v1.

## My calls (not discussed with the owner; check these)

- Owner change 2026-11-30: decisions are stored too, and the school's own outcome mix (accepted, waitlisted, rejected
  among members who interviewed there, each at 3 or more, latest decision per member) is shown. Edges and weeks stay
  interview-based; a decision at another school never makes an edge.
- Separate secret for the person hash.
- Rounding `base` and showing whole-percent figures.
- Keep person rows for the current and two prior cycles.
- Floor 3 means a pair of 3 is visible. With so few members a pair like "3 of 4" is revealing about a small group;
  the rounding in (4) softens differencing but does not remove the weakness. Raising the floor later is a constant.

## Verification

- Engine unit tests for flows (floor at 3, 4 and 5; rounding; empty).
- Boundary test: no raw id, no `personHash` in any DTO, log, cache body or export; public routes do not import the new
  model (like `privacy.server.test.ts`).
- API contract and read tests; `pnpm typecheck`, `pnpm lint`, `pnpm api:routes`, `pnpm check:consistency`.
- UI check at 390px and 1280px, Day and Night, Arabic.
