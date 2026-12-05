# Med cohort timelines and profile capture Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Capture Admit profiles server-side under the hashed member id, rank the nearest 30 members to a signed-in viewer for aggregate flows, let only admins read an individual stored profile, and make the section phone-friendly.

**Architecture:** The profile query's field list is configured (`MEDSCHOOLS_ADMIT_PROFILE_FIELDS`, empty by default, so the existing query is unchanged until the owner confirms real field names via a one-off schema job). The reply minus direct identifiers is stored in `med_admit_person_profile`. A pure `nearest()` picks 30 members; `buildFlows` aggregates them; a private `me/cohort` endpoint returns aggregates only; admin routes read profiles and write the audit log.

**Tech Stack:** Prisma, zod contracts via `implement()`, Vitest, React and inline SVG on `--app-*` tokens, Playwright for screenshots.

**Spec:** `docs/superpowers/specs/2026-12-01-med-cohort-timelines-design.md`

## Global Constraints

- Never stored, logged, returned or fetched: raw `user_id`/ids, display name or username, avatar or image, URLs, emails, `@handles`, `admit_score`. Hostile-fixture needles stay forbidden everywhere.
- `COHORT_K = 30`, `COHORT_MIN = 5`; every output number keeps `FLOW_K_FLOOR` (= `K_FLOOR` = 3) and `shownCount`.
- The default profile query must not change until `MEDSCHOOLS_ADMIT_PROFILE_FIELDS` is set (an unknown field would make every profile lookup a GraphQL error and halt the job).
- Capture needs `MEDSCHOOLS_PERSON_SECRET` and `MEDSCHOOLS_PERSON_PROFILE_ENABLED=true` (default off).
- `me/cohort` is `no-store`, auth required, write-tier rate limit; public flows endpoints keep their contracts. Admin routes use `auth: 'admin'`; a detail read calls `logAdminAction`; the list never returns a profile body; no export.
- Member UI: `--app-*` tokens, no hex, nothing fixed or animated at rest, Day and Night, 390px and 1280px, Arabic mirrored; page never scrolls sideways; touch targets at least 44px; Sankey text at least 12px. Strings via `t("key", { defaultValue })` then `pnpm i18n:extract`.
- Run `pnpm check:consistency` on staged files before every commit.

## Review Focus

- A reply containing a URL, email or handle value under an allowed key must drop that value, not the key's siblings.
- An unknown or malformed profile shape stores nothing (fails closed), never raw JSON.
- A viewer with no tracker, or fewer than 5 candidates, gets the public fallback or an empty state, not an error or a small group.
- Differing tracker inputs must always return a group of exactly 30 (or the empty state), never a variable size.
- A non-admin and a signed-out user are refused by both admin routes; the list route has no profile body.

---

### Task 1: Profile field list, query builder, identifier stripper (pure)

**Files:**
- Create: `features/medschools/scrape/adapters/admit/profile-fields.ts`, `profile-fields.test.ts`

**Interfaces:**
- Produces: `parseProfileFields(raw: string | undefined): string[]` (comma list; each `/^[a-z][a-z0-9_]{0,39}$/`; rejects the denylist and anything containing `user`, `name`, `avatar`, `image`, `url`, `email`, `handle`, `score`; at most 40; deduped, sorted); `buildProfileQuery(fields: readonly string[]): AdmitOperation` (the existing `PROFILE_FLAG` text with the fields added after `md_phd`, unchanged for `[]`); `stripIdentifiers(value: unknown): Record<string, unknown> | null` (deletes denylisted keys at any depth, drops any string that looks like a URL, email or `@handle`, caps depth 4, strings 2000 chars and total JSON 16 KB, returns null on a non-plain-object or when the cap is exceeded).

- [ ] **Step 1:** Tests: `parseProfileFields` accepts `gpa,mcat`, rejects `display_name`, `user_id`, `avatar_url`, `Gpa`, empty items and more than 40; `buildProfileQuery([])` equals `PROFILE_FLAG.query`; with `['gpa']` it contains `gpa` and still never `user_id`; `stripIdentifiers` removes `{user_id, display_name, avatar}` at depth, drops `'https://x.y'`, `'a@b.co'`, `'@jane'` values but keeps siblings, returns null for an array root and for a 20 KB object.
- [ ] **Step 2:** Run `pnpm test features/medschools/scrape/adapters/admit/profile-fields.test.ts`. Expected: FAIL, module missing.
- [ ] **Step 3:** Implement the three functions as specified.
- [ ] **Step 4:** Re-run. Expected: PASS. Commit.

### Task 2: Client captures extras and stats

**Files:**
- Modify: `adapters/admit/client.ts` (`opts.profileFields?: readonly string[]`, query from `buildProfileQuery`, `lookupProfile` returns `personKey`, `extras`, `stats`), `types.ts` (`AdmitProfile`), `schemas.ts` (`profileFlagData` becomes `.passthrough()` on the profile object)
- Test: `adapters/admit/client.test.ts`

**Interfaces:**
- Consumes: `buildProfileQuery`, `stripIdentifiers`, `admitPersonKey`.
- Produces: `AdmitProfile.personKey: string | null`; `AdmitProfile.extras: Record<string, unknown> | null` (stripped reply fields other than `md_phd` and `history`; null when no fields configured); `AdmitProfile.stats: { gpa: number | null; mcat: number | null }` read from `extras.gpa`/`extras.mcat`, GPA 0 to 4.0 and MCAT 472 to 528 else null.

- [ ] **Step 1:** Tests: with `profileFields: ['gpa','mcat']` and a reply carrying `gpa: 3.9, mcat: 520, display_name: 'x', note: 'see https://a.b'`, `profileOf` returns `stats {3.9, 520}`, extras without `display_name` and with `note` dropped, `personKey` set; `gpa: 5` gives null; without `profileFields` the posted query equals the old one and `extras` is null; `JSON.stringify(profile)` has no user id; the hostile fixture still passes.
- [ ] **Step 2:** Run; expect FAIL. **Step 3:** Implement. **Step 4:** `pnpm test features/medschools/scrape/adapters/admit` passes. Commit.

### Task 3: Storage, writer, job wiring, flag

**Files:**
- Modify: `prisma/schema/medschools.prisma` (`MedAdmitPersonProfile`; `MedAdmitMember.personProfileAt DateTime?`), `scrape/types.ts` (`MedPrisma`, member row), `scrape/test-support.ts`, `scrape/admit-events.ts` (`memberSettled(..., needsProfile)`, `markMember(..., withProfile)`), `run-admit-history.ts`, `run-admit-live.ts`, `server/medschools-worker/index.ts`, `.env.example`
- Create: migration dated after `20270107090000` (name `..._medschools_person_profile`), `scrape/person-profiles.ts`, `person-profiles.test.ts`

**Interfaces:**
- Produces: model `MedAdmitPersonProfile { personHash String @id; program MedProgram?; cycleYear Int; gpa Float?; mcat Int?; profile Json; fetchedAt DateTime; @@map("med_admit_person_profile") }` (no relations); `commitPersonProfile(prisma: MedPrisma, row: { personHash: string; program: MedProgram | null; cycleYear: number; stats: { gpa: number | null; mcat: number | null }; profile: Record<string, unknown> }, now: Date): Promise<void>` (upsert by `personHash`); deps `personProfileEnabled?: boolean` and `profileFields?: readonly string[]` on the history and live runs.

- [ ] **Step 1:** Tests: `commitPersonProfile` upserts one row per hash and overwrites; the history run with the flag on, a secret and fields stores one profile whose JSON has no id and no `display_name`; flag off or fields empty stores nothing and does not refetch settled members; a member with `personAt` set and `personProfileAt` null is refetched once when the flag is on.
- [ ] **Step 2:** Run; expect FAIL. **Step 3:** Implement; pick the `cycleYear` from the newest history event; index name must satisfy Postgres's 63-byte limit (Prisma truncation: check with the schema-drift step). **Step 4:** `pnpm test features/medschools/scrape server/medschools-worker` passes. Commit.

### Task 4: Schema discovery job (owner-run, one request)

**Files:**
- Modify: `adapters/admit/queries.ts` (`INTROSPECT_PROFILE`), `client.ts` (`introspectProfile()`), `server/medschools-worker/index.ts` (run once at start when `MEDSCHOOLS_ADMIT_PROFILE_SCHEMA=1`)
- Create: `adapters/admit/introspect.ts`, `introspect.test.ts`, `scrape/run-admit-profile-schema.ts`, `run-admit-profile-schema.test.ts`

**Interfaces:**
- Produces: `parseIntrospection(json: unknown): { name: string; type: string; kind: string; keep: boolean; reason: string | null }[]` (every field of the profile type; `keep` false with a reason for denylisted names; sorted by name); `runAdmitProfileSchema(deps)` sends ONE introspection request through the polite host (spacing, robots, daily budget) and writes the parsed list to `MedSourceRun.stats` (`job: 'admit-profile-schema'`), never throwing.

- [ ] **Step 1:** Tests: a fixture introspection reply parses to the field list with `display_name`, `user_id`, `avatar_url` marked not kept and `gpa` kept; a malformed reply gives `[]`; the run makes exactly one POST and stores the list; introspection disabled (GraphQL `errors`) ends the run FAILED with a clear note and one request.
- [ ] **Step 2:** Run; expect FAIL. **Step 3:** Implement. **Step 4:** Tests pass. Commit.

### Task 5: Similarity and nearest group (pure)

**Files:**
- Create: `features/medschools/engine/similarity.ts`, `similarity.test.ts`

**Interfaces:**
- Produces: `COHORT_K = 30`, `COHORT_MIN = 5`; `interface Viewer { program: MedProgram | null; schools: ReadonlySet<string>; interviewDays: ReadonlyMap<string, number>; gpa: number | null; mcat: number | null }`; `interface Candidate { personHash: string; program: MedProgram | null; interviewDays: ReadonlyMap<string, number>; gpa: number | null; mcat: number | null }`; `score(v: Viewer, c: Candidate): number` (0..1: interview-school overlap, program match, timing closeness on shared schools capped at 30 days, GPA and MCAT closeness only when both present); `nearest(v: Viewer, cs: Candidate[], secret: string): Candidate[] | null` (positive scores only, best 30, ties broken by `dedupeHash(secret,'ADMIT','cohort:'+personHash)`, null when fewer than `COHORT_MIN` have a positive score).

- [ ] **Step 1:** Tests: closer schools rank first; same program beats different; timing breaks near ties; missing stats neither help nor hurt; 40 candidates return exactly 30; 4 candidates return null; the tie order is stable across calls and independent of input order; result objects carry no field the Candidate did not have.
- [ ] **Step 2:** Run; expect FAIL. **Step 3:** Implement. **Step 4:** Pass. Commit.

### Task 6: Cohort endpoint

**Files:**
- Modify: `medschools.contract.ts` (`getMedCohortApi`, `MedCohortRes`), `read-schemas.ts` (`cohortQuery`), `medschools.queries.ts` (`cohortQuery` factory), `lib/api/route-table.server.ts` (via `pnpm api:routes`)
- Create: `api/cohort.server.ts`, `cohort.server.test.ts`, `api/medschools.me.cohort.server.ts`

**Interfaces:**
- Consumes: `getTracker(userId, cycle)`, `statsForBuilder(userId)`, `nearest`, `buildFlows`, `shownCount`, the person tables.
- Produces: `GET /api/medschools/me/cohort?school=&cycle=` returning `MedCohortRes = MedSchoolFlowsRes & { mode: 'you' | 'school'; basis: string[] }`; `getCohort(userId: string, slug: string, q: CohortQuery, now?: Date): Promise<MedCohortRes | null>` (null for an unknown school). `mode: 'school'` is the public cohort when the viewer has no tracker interviews or schools; `basis` is a list of signal names only.

- [ ] **Step 1:** Tests (mocked prisma and tracker): unknown school null; no tracker returns `mode: 'school'` equal to `getSchoolFlows`; under 5 candidates returns `base: null` empty; with 40 candidates the flows are built from exactly 30; response and logs contain no person key; route is `auth: 'required'`, `Cache-Control` has `no-store`.
- [ ] **Step 2:** Run; expect FAIL. **Step 3:** Implement; load candidates as members with an interview at any of the viewer's schools or the page school (chunked), their rows and stored profiles; build the `Viewer` from the tracker and private stats. **Step 4:** `pnpm api:routes`; tests pass. Commit.

### Task 7: Admin profile viewer

**Files:**
- Modify: `medschools.contract.ts`, `lib/api/route-table.server.ts`, `components/admin/medschools/AdminMedSchoolsPage.tsx` and `engine/admin-search.ts` (`ADMIN_TABS`)
- Create: `api/admin.medschools.person-profiles.server.ts`, `api/admin.medschools.person-profiles.$hash.server.ts`, `api/person-profiles-admin.server.ts`, `.test.ts`, `components/admin/medschools/PersonProfilesPanel.tsx`

**Interfaces:**
- Produces: `GET /api/admin/medschools/person-profiles?cursor=` returning `{ rows: { hashPrefix: string; program; cycleYear; interviews: number; decisions: number }[]; next: string | null }` (never the profile body, never the full hash); `GET /api/admin/medschools/person-profiles/$hash` (the full 64-char hash only) returning `{ profile: unknown; events: { schoolSlug: string; eventType: string; occurredAt: string }[] }` and calling `logAdminAction(userId, 'medschools.person-profile.view', { targetType: 'med_person_profile', targetId: hashPrefix })`.

- [ ] **Step 1:** Tests: both routes refuse a non-admin and signed-out caller; the list JSON has no `profile` key and no full hash; the detail writes exactly one audit call with a hash prefix target; no export route exists.
- [ ] **Step 2:** Run; expect FAIL. **Step 3:** Implement the loader, routes and a Steel panel (a table of prefixes; clicking one loads the detail in a read-only pane). **Step 4:** Pass; `pnpm api:routes`. Commit.

### Task 8: Member UI and mobile verification

**Files:**
- Modify: `ui/FlowsSection.tsx`, `ui/charts/FlowSankey.tsx`, `ui/medschools/sections-charts.css`, `ui/InterviewsTab.tsx`, `charts.test.tsx` file list if a file is added
- Create: `ui/FlowList.tsx`, `ui/FlowList.test.tsx`, `ui/OtherSchoolsCard.tsx`, `scripts/medschools/shot-flows.ts`

**Interfaces:**
- Consumes: `cohortQuery`, `flowsQuery`, `MedCohortRes`.
- Produces: the "People like you" section: header with basis and source line; under 600px a ranked bar list (rows at least 44px) and no Sankey; from 600px the Sankey (viewBox from the container width, labels at least 12px) beside the same scrollable `OtherSchoolsCard` (`max-block-size: min(24rem, 60dvh)`, `overflow-y: auto`, `overscroll-behavior: contain`, sticky header, `tabIndex=0`, labelled); signed in with data uses `cohortQuery`, otherwise the public `flowsQuery`.

- [ ] **Step 1:** Tests: the list renders one 44px-min row per edge with name, share and members; the scroll card has a label and `tabindex=0`; the section uses the cohort heading only for `mode: 'you'`; no hex, no `position: fixed`; empty note when `base` is null.
- [ ] **Step 2:** Run; expect FAIL. **Step 3:** Implement; the Sankey chooses its width with `useMediaQuery` and a measured container; write `shot-flows.ts` to render the section to static HTML with `palette.css` and `sections-charts.css` and screenshot it with Playwright at 390x844 and 1280x900, Day and Night, and `dir="rtl"`.
- [ ] **Step 4:** Run the screenshots; open them; fix overflow, clipped text or sub-12px labels until none remain; assert in the script that `document.documentElement.scrollWidth <= innerWidth` at 390px. **Step 5:** `pnpm test features/medschools/ui`, `pnpm i18n:extract`. Commit.

### Task 9: Privacy pins and docs

**Files:**
- Modify: `api/flows-privacy.server.test.ts`, `engine/schema.test.ts` (new table pinned), `features/medschools/CLAUDE.md`

- [ ] **Step 1:** Extend the pins: only `person-profiles.ts`, the cohort loader and the admin loader name the profile table; no member-facing module returns `profile`; `stripIdentifiers` is the only writer path; the list route file has no `profile`. Pin the new table's columns.
- [ ] **Step 2:** Document the capture, denylist, flag, schema job, endpoints, admin audit, defences and what remains in a "Cohort timelines" section; update the anonymity paragraph.
- [ ] **Step 3:** `pnpm check:consistency --base main` (only `tsc -b` may be killed by memory), `pnpm docs:api && pnpm docs:site`, commit and push.
