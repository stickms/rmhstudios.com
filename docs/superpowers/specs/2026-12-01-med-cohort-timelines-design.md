# RMH Med Schools: "people like you" cohorts and server-side profile capture (design)

Status: revised 2026-12-01 for the owner's latest decisions; awaiting approval. Scope: `features/medschools/` (scrape,
prisma, engine, api, ui) and `components/admin/medschools/`. Builds on `2026-11-30-med-interview-flows-design.md`
(merged, PR 1937).

## Owner decisions (2026-12-01)

- Admit.org permits this collection. Capture everything a profile exposes, assigned to the hashed member id, kept
  server-side for future use.
- Members see only aggregates over "the closest members to you": `COHORT_K = 30`, `COHORT_MIN = 5`. The captured data is
  used for that matching and nothing else for now.
- Only admins can view an individual captured profile. Members never see one (this replaces the earlier plan for
  member-facing profile cards).
- Mobile friendliness is a hard requirement.

## Intent

The shipped flows section answers "where else did people who interviewed here interview" the same way for every viewer.
The owner wants it to be about the viewer: the Admit members closest to "you" (program, schools, interview timing, GPA and
MCAT), shown as aggregate timelines and averages, with the Sankey moved into that view and the long other-schools list in a
scrollable card. To rank by closeness the scraper must capture more of each member's profile, which is stored for later and
reviewable only by admins.

## Goals

- A "People like you" section on the school page's Interviews overview. Signed in with tracker data: the nearest 30
  members to the viewer. Otherwise: today's public cohort (everyone who interviewed at this school).
- Aggregates only: median timing, a weekly timeline, the outcome mix, the Sankey, the other-schools list.
- The scraper captures the whole profile reply (minus the direct identifiers below) into a server-only table keyed by
  `personHash`; the matching uses only the fields it needs (GPA, MCAT, program, state, hours; builder confirms).
- An admin-only viewer for one captured profile, with every view written to an access log.
- Phone first: usable at 390px, as good at 1280px, Day and Night, mirrored in Arabic.

## Non-goals and anti-goals

- Never stored, logged, returned or fetched, by anyone including admins (they identify a person, serve no stated use, and
  would turn the table from pseudonymous into a named list): the raw `user_id` or any other raw id, display name or
  username, avatar or any image, links, emails and handles. Values that look like a URL, email or `@handle` are dropped
  wherever they appear. The hostile-fixture needles stay forbidden everywhere. (This is the one place I am not following
  "everything"; the owner can override it explicitly. See "My calls".)
- Stored but never leaving the server except through the admin viewer: every other captured field, including free text and
  sensitive categories (race or ethnicity, gender, disability, citizenship, religion, income) if the profile has them.
  None of those feed matching. They are not in any member-facing response, export or log.
- No member-facing individual profile, card, rank position or stable profile id, and nothing that pages past the nearest 30.
- Not a failure to avoid: calling the stored profiles "anonymous". They are pseudonymous at rest.

## Re-identification and internal-access risk

- Members see only aggregates over 30 or more, each cell floored at 3 and rounded above 20, so the member-facing risk is
  the one already documented for the flows (a rare school combination in a small group).
- The stored profile (stats, timeline, free text, possibly sensitive categories) is far more identifying than the
  aggregates, and an admin reading it could recognise a person. So: admin-only, every read logged with who and when,
  no export, no bulk listing of full profiles (a list shows hash prefix, program, cycle and counts only), and the docs say
  that "assigned to a hash" is a pseudonym, not anonymity. Free text can contain names; the viewer shows it as stored.
- Probing: a member can type any tracker. Defences are a fixed group of 30 whatever the input, a minimum of 5 candidates,
  the floor of 3 and rounding on every number, no per-person output, no tie order exposed, and a rate limit. Remaining: many
  accounts could still run many probes.

## Constraints

- The viewer's tracker is private; every endpoint that reads it is a `me/` route (auth required, `Cache-Control: private,
  no-store`). The public flows endpoints stay user-independent and keep their contracts.
- Admin routes use the existing admin auth and are never cached.
- Admit only, never summed with another source. Copy says "Admit.org members", never "applicants".
- The scraper stays polite (backfill spacing, daily quota, robots, three-strike halt). The profile query may add only
  fields confirmed from a captured real response (below); tests pin that list.
- App tier (`--app-*` tokens) for member UI; the admin viewer is Steel like the rest of `components/admin/medschools/`.
  Strings via `t("key", { defaultValue })` and `pnpm i18n:extract`.

## Approaches

- **Aggregates for members plus an admin-only viewer (chosen).** One server function picks the nearest 30 for aggregates;
  profiles are a separate admin path.
- **Member-facing profile cards.** Dropped by the owner.
- **Public query-string cohorts** (`?schools=a,b`). Rejected: typed inputs read back tiny groups.

## Design

1. **Capturing the profile (scrape).**
   - **Schema discovery first.** A GraphQL query must name its fields and the profile query today selects only `md_phd`
     and `history`, so "everything" is unknown from here. Add `scripts/medschools/admit-profile-schema.ts`, a one-off that
     sends ONE introspection request for the profile type through the polite session (spacing, robots, daily budget) and
     writes the field list to a file for the owner to review. If introspection is off, the owner supplies one redacted real
     response instead. The query is then written from that list, field by field, each marked "keep" or "drop: identifying".
     The builder must not guess field names or probe the live site outside that one request.
   - `PROFILE_FLAG` selects the confirmed list. Its test changes from "no gpa or mcat" to an exact list test that still
     forbids `user_id`, `display_name`, avatar, `admit_score` and the dropped fields.
   - `AdmitProfile` gains `stats` (typed, range-validated fields used for matching: GPA, MCAT and the others the builder
     confirms) and `profileJson` (the rest of the reply after `stripIdentifiers`, a pure function that deletes denylisted
     keys at any depth and any string value that looks like a URL, email or handle, and fails closed on unknown shapes).
   - Table `MedAdmitPersonProfile` (`med_admit_person_profile`): `personHash` (primary key), `program`, `cycleYear`,
     the typed matching columns, `profile Json`, `fetchedAt`. No relation to any other table. Written by the jobs that
     write person events, only when the person secret is set and `MEDSCHOOLS_PERSON_PROFILE_ENABLED` is on (default off).
   - Backfill: a `MedAdmitMember.personProfileAt` stamp, same refetch-once pattern as `personAt`.
2. **Similarity (`engine/similarity.ts`, pure).** `score(viewer, person)` in 0..1 from interview-school overlap (Jaccard),
   program match, interview timing on shared schools (days of cycle apart, capped) and closeness of GPA and MCAT where both
   sides have them (the viewer's come from the private `MedApplicantProfile`). `nearest(viewer, people, K)` returns the K
   best, ties broken by a keyed hash, or `null` under `COHORT_MIN`. Weights are the builder's call.
3. **Viewer profile (server, private).** From the tracker (program, applied schools, interview milestone days of cycle)
   and `MedApplicantProfile` when present. Nothing is stored or logged.
4. **Aggregation.** `buildFlows` over the chosen group's rows: base, edges, weeks, outcomes.
5. **Endpoint.** `GET /api/medschools/me/cohort?school=&cycle=` returns `{ mode, basis, flows }`; `no-store`, write-tier
   rate limit. `basis` names the signals used ("program, 3 shared schools"), never members.
6. **Admin viewer.** `GET /api/admin/medschools/person-profiles` (list: hash prefix, program, cycle, counts) and
   `GET /api/admin/medschools/person-profiles/$personHash` (the stored profile and that person's events), admin auth,
   `no-store`, each detail read written to the existing admin audit log. A small Steel page under
   `components/admin/medschools/`.
7. **Member UI.** One "People like you" section.
   - **Phone (under 600px):** one column; the flow is a ranked bar list (school, bar, share, members), rows at least 44px,
     no Sankey. The other-schools card is bounded to `min(24rem, 60dvh)`, scrolls inside itself with
     `overscroll-behavior: contain`, a sticky header and an edge fade, is keyboard-focusable and labelled. The page never
     scrolls sideways.
   - **600px and up:** the Sankey, sized to its container with labels never under 12px, beside the same scrollable list.
   - Arabic: logical properties; the Sankey flips with `dir`.
8. **Docs.** `features/medschools/CLAUDE.md`: the revised anonymity claim, the capture list and denylist, the table, the
   flag, the endpoints, the admin audit, the defences and what remains.

## Left to the builder

- The confirmed field list and which typed fields feed similarity; similarity weights; the Sankey sizing technique;
  whether the section is its own `?itab=`; the rate-limit tier; the admin page layout and the audit-log call.

## My calls (not discussed with the owner)

- Direct identifiers (raw ids, names, avatars, links) are not stored even though "everything" was asked for. Reasons: they
  make the table a named list, they serve no use the owner named, and admins identifying a person never needs them since
  the hash is the key. If the owner wants them anyway, that is a separate, explicit decision.
- Sensitive categories and free text are stored as asked, never used for matching, and visible only to admins.
- Detail reads by admins are audit-logged and there is no export or bulk full-profile listing.
- Capture flag default off. Viewer matching uses the tracker and private stats profile, not saved lists. Current cycle
  only. Below 600px the Sankey becomes a bar list.

## Verification

- Scrape: the list test; `stripIdentifiers` tests (denylist at depth, URL, email and handle values, unknown shape fails
  closed); hostile fixtures still leak no id or name; flag off writes nothing; nothing stored beyond the list.
- Engine: similarity ordering, stable tie-break, `null` under `COHORT_MIN`, exactly K chosen, no person key in any output.
- API: `me/cohort` signed-out refused, no-tracker fallback, `no-store`, no key in body or logs; admin routes refuse
  non-admins and write the audit log; the list route returns no profile body.
- Privacy pins extended: only the cohort loader joins tracker, stats and person tables; only the admin module reads the
  stored profile JSON.
- UI: component tests, then Playwright screenshots at 390px and 1280px, Day and Night, Arabic; no horizontal scroll at
  390px. Fix the shipped Sankey (its labels render near 7px at 390px).
