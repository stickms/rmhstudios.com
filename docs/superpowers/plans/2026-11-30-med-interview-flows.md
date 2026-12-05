# Med interview flows Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** School-to-school interview flow (Sankey) and timing charts on the school page, from a server-only Admit person-pseudonym table, published only for 3 or more distinct people (the site's `K_FLOOR`).

**Architecture:** `HistoryEvent` gains a `personKey` (HMAC of the member id under a separate secret, computed inside the adapter closure like `keyFor`). A new writer stores `MedAdmitPersonEvent` rows beside the existing commit. A pure engine function turns rows into floored flows. One public endpoint returns only aggregates.

**Tech Stack:** Prisma (Postgres), zod contracts via `implement()`, Vitest, React + hand-rolled SVG on `--app-*` tokens.

**Spec:** `docs/superpowers/specs/2026-11-30-med-interview-flows-design.md`

## Global Constraints

- `FLOW_K_FLOOR = K_FLOOR = 3` distinct people (owner changed it from 4 on 2026-11-30).
- `med_cycle_event`, `dedupeHash` and per-type first-report-wins are not modified.
- Person id never stored, logged or returned; `personHash = dedupeHash(personSecret, 'ADMIT', 'person:<id>')`. No `MEDSCHOOLS_PERSON_SECRET` means no person rows and no job work.
- Public endpoint is user-independent, `auth: 'none'`, `rateLimit: 'read'`, public cache. No ids or hashes in any DTO.
- Shown counts: `n > 20 ? n - n % 5 : n`; percentages are whole numbers from true counts.
- Interview events only; Admit only; keep rows for the current and two prior cycle years.
- Copy says "Reported by Admit.org members", never "applicants". New strings use `t("key", { defaultValue })` then `pnpm i18n:extract`.
- Run `pnpm check:consistency` on staged files before every commit.

## Review Focus

- A school with fewer than 3 qualifying people returns an empty flow, not an error or a 3-person edge.
- An edge of 3 people is dropped even when the base is large; an "Other" group is shown only if it clears 4 itself.
- A person who interviewed at the same school twice (two cycles) counts once per cycle query.
- Rows with `personKey` null (no secret, or authorless feed row) write nothing.
- Raw id, `personHash`, or schoolId-per-person lists never appear in the response body or logs.

---

### Task 1: Schema, migration and test fakes

**Files:**
- Modify: `prisma/schema/medschools.prisma` (new model; `personAt` on `MedAdmitMember`)
- Create: `prisma/migrations/20270107090000_medschools_person_events/migration.sql`
- Modify: `features/medschools/scrape/types.ts` (`MedPrisma`, `MedAdmitMemberRow`), `features/medschools/scrape/test-support.ts` (fake tables)

**Interfaces:**
- Produces: model `MedAdmitPersonEvent { id String @id @default(cuid()); personHash String; schoolId String; cycleYear Int; program MedProgram?; eventType MedEventType; occurredAt DateTime; @@unique([personHash, schoolId, cycleYear, eventType]); @@index([schoolId, cycleYear, eventType]); @@map("med_admit_person_event") }` with a relation to `MedSchool` (cascade). `MedAdmitMember.personAt DateTime?`.

- [ ] **Step 1:** Add the model and column; run `pnpm prisma migrate diff` (or the repo's migration script from `package.json`) to produce `migration.sql`; confirm it is purely additive.
- [ ] **Step 2:** Extend `MedPrisma` with `medAdmitPersonEvent` (`createMany`, `findMany`, `deleteMany`) and the fake in `test-support.ts` (`medAdmitPersonEvent: ['personHash','schoolId','cycleYear','eventType']` unique-key list, copying the `medAdmitMember` line's shape).
- [ ] **Step 3:** `pnpm prisma generate && pnpm typecheck`. Expected: passes.
- [ ] **Step 4:** Commit `feat(medschools): person event table`.

### Task 2: Person key in the adapter

**Files:**
- Modify: `features/medschools/scrape/adapters/admit/member-key.ts`, `types.ts` (`HistoryEvent.personKey: string | null`), `client.ts` (`opts.personSecret?: string`; set `personKey` in `mapHistory` at the `history.push`)
- Test: `features/medschools/scrape/adapters/admit/person-key.test.ts`

**Interfaces:**
- Produces: `admitPersonKey(secret: string, userId: string): string` in `member-key.ts`; `HistoryEvent.personKey`.

- [ ] **Step 1:** Test `admitPersonKey`: same id gives the same hash; differs from `admitMemberKey(...)` and from `dedupeHash(secret,'ADMIT','member:'+id)`; differs per secret; output contains no substring of the id.
- [ ] **Step 2:** Test via a hostile profile fixture (reuse `adapters/admit/__fixtures__`): `profileOf` history entries carry equal `personKey` across schools for one member when `personSecret` is set, and `null` when it is not; `JSON.stringify(profile)` contains no user id.
- [ ] **Step 3:** Implement. Run `pnpm test features/medschools/scrape/adapters/admit`. Expected: PASS including existing fixtures.
- [ ] **Step 4:** Commit.

### Task 3: Person-event writer and backfill wiring

**Files:**
- Create: `features/medschools/scrape/person-events.ts`, `person-events.test.ts`
- Modify: `scrape/admit-events.ts` (`memberSettled(row, now, needsPerson)`, `markMember` sets `personAt`), `run-admit-history.ts`, `run-admit-live.ts`, `run-admit-school-results.ts` (call the writer wherever `commitAdmitEvents` is called with `HistoryEvent`s), `server/medschools-worker/index.ts` (pass `personSecret` from `MEDSCHOOLS_PERSON_SECRET`), `docker-compose.yml` / `deploy.sh` (env wiring beside `MEDSCHOOLS_DEDUPE_SECRET`)
- Test: extend `admit-anonymization-boundary.test.ts`

**Interfaces:**
- Produces: `interface PersonCandidate { personHash: string; schoolId: string; cycleYear: number; program: MedProgram | null; eventType: MedEventType; occurredAt: Date }`; `commitPersonEvents(prisma: MedPrisma, rows: PersonCandidate[]): Promise<number>` (INTERVIEW only; earliest date per unique key wins; `createMany skipDuplicates` plus update of an earlier date); `prunePersonEvents(prisma, now): Promise<number>` (cycle years older than the two prior).

- [ ] **Step 1:** Tests: writes only INTERVIEW; duplicate key keeps the earliest day; a second call is a no-op; prune keeps current and two prior cycle years; no `personKey` null rows written.
- [ ] **Step 2:** Implement writer and prune. In each job, map `HistoryEvent` with a non-null `personKey` to `PersonCandidate` and call `commitPersonEvents` right after `commitAdmitEvents`. Prune once per history run.
- [ ] **Step 3:** Backfill: when `personSecret` is set, `memberSettled` treats a DONE member with `personAt === null` as unsettled; `markMember` stamps `personAt = now` on DONE. Test: an existing DONE member with null `personAt` is re-fetched exactly once.
- [ ] **Step 4:** Extend the boundary test: after a hostile run, nothing in the person table, logs or summaries contains the user id or the plain member hash.
- [ ] **Step 5:** `pnpm test features/medschools/scrape`. Expected: PASS. Commit.

### Task 4: Flow engine (pure)

**Files:**
- Create: `features/medschools/engine/flows.ts`, `flows.test.ts`

**Interfaces:**
- Produces: `FLOW_K_FLOOR = 4`; `shownCount(n: number): number`; `interface FlowRow { personHash: string; schoolId: string; occurredAt: Date }`; `interface FlowEdge { schoolId: string; people: number; pct: number; medianGapDays: number | null }`; `interface FlowResult { base: number; edges: FlowEdge[]; weeks: { weekStart: string; people: number }[] }`; `buildFlows(rows: FlowRow[], schoolId: string): FlowResult`.

- [ ] **Step 1:** Tests: base 3 gives `{ base: 0, edges: [], weeks: [] }`; edge with 3 people dropped, 4 kept; `pct = round(people/trueBase*100)`; `shownCount(20)=20`, `(21)=20`, `(27)=25`; a person's two interviews at X count once; `medianGapDays` is the median of (other school's day minus X's day) over people, null if no pair has dates; weeks bucket by ISO Monday and drop buckets under 4.
- [ ] **Step 2:** Implement `buildFlows` (base = distinct persons with a row at `schoolId`; edges from the same persons' rows at other schools).
- [ ] **Step 3:** `pnpm test features/medschools/engine/flows.test.ts`. Expected: PASS. Commit.

### Task 5: Endpoint

**Files:**
- Modify: `medschools.contract.ts` (`getMedSchoolFlowsApi`, `MedSchoolFlowsDto`), `api/read-schemas.ts` (`flowsQuery`: `cycle` optional int, bounded), `api/read.server.ts` (`getSchoolFlows`), `medschools.queries.ts` (`flowsQuery` factory), `lib/api/route-table.server.ts` (via `pnpm api:routes`)
- Create: `api/medschools.schools.$slug.flows.server.ts` (copy the shape of `...arrivals.server.ts`)
- Test: extend `api/read.server.test.ts`

**Interfaces:**
- Consumes: `buildFlows`, `shownCount`.
- Produces: `GET /api/medschools/schools/$slug/flows?cycle=` returning `{ cycleYear: number; base: number | null; edges: { slug: string; name: string; people: number; pct: number; medianGapDays: number | null }[]; weeks: { weekStart: string; people: number }[] }`; `base` and `people` are `shownCount` values; `base: null` when under the floor.

- [ ] **Step 1:** Tests in `read.server.test.ts -t getSchoolFlows`: unknown slug is a 404 like siblings; under-floor school returns `base: null, edges: []`; response JSON contains no `personHash` key or value; default cycle is the current cycle (`engine/cycle.ts`).
- [ ] **Step 2:** Implement loader: fetch persons with INTERVIEW at the school and cycle, then their rows at other schools in the same cycle (chunked), map school ids to slug and name, call `buildFlows`.
- [ ] **Step 3:** `pnpm api:routes`, `pnpm test features/medschools/api`, `pnpm typecheck`. Expected: PASS. Commit.

### Task 6: UI

**Files:**
- Create: `features/medschools/ui/charts/FlowSankey.tsx`, `ui/FlowsSection.tsx`, tests in `ui/charts/charts.test.tsx`
- Modify: `ui/InterviewsTab.tsx` (render `FlowsSection`), `ui/medschools.css` (`.medapp-flow*`, tokens only), locale catalogs via `pnpm i18n:extract`

**Interfaces:**
- Consumes: `flowsQuery(slug, { cycle })`, `MedSchoolFlowsDto`.

- [ ] **Step 1:** Tests: renders one link band per edge with width proportional to `people`; renders the empty note ("Not enough reports yet") for `base: null`; labels carry text alternatives (a `<table>` of school, percent, median gap under the chart for screen readers); no fixed positioning or hex colors (`ui-rules.test.ts`).
- [ ] **Step 2:** Implement `FlowSankey` as inline SVG: source node left, up to 8 destination nodes right, bands sized by `people`, colors from `--app-med-series-n` tokens. Weekly timing as the existing `DailyBars` style bars (reuse, do not add a library).
- [ ] **Step 3:** Copy: "Reported by Admit.org members, not all applicants." and "{{pct}}% of the {{base}} members who reported an interview here also reported one at {{school}}." Run `pnpm i18n:extract`.
- [ ] **Step 4:** `pnpm test features/medschools/ui`, `pnpm typecheck`, `pnpm lint`. Expected: PASS. Commit.

### Task 7: Privacy test and docs

**Files:**
- Create: `features/medschools/api/flows-privacy.server.test.ts`
- Modify: `features/medschools/CLAUDE.md` (anonymity paragraph, new table, endpoint, floor, secret)

- [ ] **Step 1:** Test (modelled on `api/builder/privacy.server.test.ts`): only `person-events.ts`, `read.server.ts`'s flows loader, the run jobs and erasure-free `prisma` files reference `medAdmitPersonEvent`; no public reader module other than the flows loader imports it.
- [ ] **Step 2:** Rewrite the "What the anonymity claim is" paragraph and add a "Interview flows" section as in the spec. Run `rg -n '^##' features/medschools/CLAUDE.md` to place it.
- [ ] **Step 3:** `pnpm check:consistency --base main`. Expected: passes. Commit and push.
