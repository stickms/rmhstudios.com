# RMH PMC Anduril-style Redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rebuild the `/rmh-pmc` microsite as a dark, cinematic, Anduril-style defence-contractor site written in the RMH PMC Department of Propaganda's voice, with full-screen video, scroll-driven motion, five capability umbrella pages, a Los Sueños operations page, and a Newsroom fed by real `rmh-pmc` blog posts.

**Architecture:** Everything stays under `components/rmh-pmc/` (rewritten) and `app/routes/rmh-pmc/` (thin routes). Motion is GSAP + ScrollTrigger (already a dependency) wrapped in a handful of React primitives in `components/rmh-pmc/motion/`. Newsroom data comes from `BlogPost.business = 'rmh-pmc'` through a new `getPostsByBusiness` in `lib/blog.ts`, read by `createServerFn` loaders (the same pattern as `app/routes/_site/blog/$slug.tsx`).

**Tech Stack:** TanStack Start + React 19, GSAP 3 / ScrollTrigger, `@fontsource-variable/archivo`, react-markdown (via `ArticleBody` or `markdownComponents`), i18next (`c-rmh-pmc` namespace), Prisma, vitest.

**Spec:** No separate design doc — the owner skipped it and approved building from the brainstorm. The decisions are recorded in **Design brief** below; that section is the spec.

---

## Design brief (the spec)

**Voice.** The Department of Propaganda (see `docs/announcements/2026-12-05-rmh-pmc-los-suenos-post-mortem.md`): swaggering, deadpan, absurd, saying the quiet part loud — on a site with Anduril's cold, expensive polish. The joke works because the site looks completely serious. Draw facts and lines from both Los Sueños posts (`docs/announcements/2026-12-04-…tasking…md`, `…2026-12-05-…post-mortem.md`). No exclamation marks. RMH PMC is fiction: keep the footer line "RMH PMC is a work of fiction." on every page.

**Company line (hero, footer, section breaks):** "Peace through lethality. Order through strength. RMH PMC."
Other approved lines to reuse: "Warriors, not apologies." · "We get the last word." · "Our posture is excellent." · "If you want to judge our warriors, pass selection first. Nobody has."

**Capability umbrellas** (each its own full-bleed page; capabilities scroll inside it):

| id (route slug) | Umbrella | Owner | Catchphrase | Capabilities |
|---|---|---|---|---|
| `special-operations` | Special Operations | the Special Operations Regiments | "Decisive by design." | Five regiments, each one SOF branch — 1st SOR: Direct Action (raids, high-risk entries; the Los Sueños regiment) · 2nd SOR: Hostage Rescue & Recovery · 3rd SOR: Counterterrorism · 4th SOR: Aviation (insertion; flies the others) · 5th SOR: Maritime (boarding, ports, coastline). All operators are elite; no regiment nicknames; no "most elite" regiment. |
| `intelligence` | Intelligence | Department of Internal Intelligence | "Total awareness." | Special Reconnaissance · All-source Analysis · Counter-surveillance |
| `influence` | Influence | Department of Propaganda | "The truth, finalised." | Information Operations · Civil Affairs ("Hearts and minds. Mostly minds.") |
| `protective-services` | Protective Services | — | "Quiet is the outcome." | Close Protection · Critical Site Security · Expeditionary Logistics |
| `sovereign-solutions` | Sovereign Solutions | — | "Governments change. Our clients don't." | Unconventional Warfare · Foreign Internal Defense (training militaries and police) · Strategic Advisory |

Existing copy in the old `CapabilitiesPage.tsx` (protective, guarding, training, logistics, ISR, advisory, sovereign) is source material — rewrite it in the Propaganda voice, keep the satire about the "cleared liaison architecture".

**Pages:**
- **Home `/rmh-pmc`** — full-screen looping hero video, darkened, company line arriving; then a mission statement (redaction reveal); the five umbrellas as a horizontal drag/scroll rail of tall panels with muted footage on hover; a Los Sueños teaser with counters ("3 operations", "3 nights", "100% reduction"); latest 3 Newsroom posts; closing CTA.
- **Capabilities `/rmh-pmc/capabilities`** — overview: five large panels (Anduril product grid). Each links to `/rmh-pmc/capabilities/<id>`.
- **Umbrella pages `/rmh-pmc/capabilities/<id>`** — hero video + catchphrase; capabilities as a pinned scroll that steps through each one with its own media; Special Operations steps 1st→5th regiment and uses dark SWAT imagery throughout.
- **Operations `/rmh-pmc/operations`** (new) — Los Sueños as one cinematic scroll: the city under curfew (20:00–05:00), then Operation Overdrive (The Last Roadhouse), Operation No Reservations (Red Silk Lantern Court), Operation Exodus (Sabotka Fishing Co.), each a pinned chapter with its own footage, in the post-mortem's voice. End with "What happens now".
- **Newsroom `/rmh-pmc/newsroom`** — real blog posts with `business = 'rmh-pmc'`, newest first. Each opens at `/rmh-pmc/newsroom/<slug>` in PMC style.
- **Careers `/rmh-pmc/careers`** (was Operators) — the four selection stages (a real sequence: numbering allowed) and the roles, restyled, Propaganda voice. Applying is pretend (no backend).
- **Command `/rmh-pmc/command`** — mission, the six doctrine principles, the operations centre; Propaganda voice; "Lawful Force" becomes a dry joke, not removed.
- **Contact `/rmh-pmc/contact`** — restyled pretend inquiry form (no network request; shows a confirmation), keeps the `?type=` preselect.
- **Redirects:** `/rmh-pmc/intelligence` → `/rmh-pmc/newsroom` (301); `/rmh-pmc/operators` → `/rmh-pmc/careers` (301).

**Visual system (frontend-design pass).**
- Colour (dark only — ignore Day/Night editions):
  `--p-black #000000` (page) · `--p-white #F3F3F1` (ink) · `--p-concrete #8A8D8F` (secondary text) · `--p-gunmetal #16181A` (panels, overlay menu) · `--p-rule #2A2D30` (1px rules) · `--p-sodium #FFAA1F` (the only accent: curfew/live dots, counters, focus ring, active nav). Sodium is used sparingly — never for body text blocks or large fills.
- Type: one family, **Archivo variable** (`@fontsource-variable/archivo`, wdth axis 62–125). Display: `font-stretch: 125%`, weight 700, line-height 0.95, letter-spacing -0.02em, sentence case, `clamp(48px, 9vw, 152px)` for hero / `clamp(36px, 5.5vw, 88px)` for section statements. Heading: wdth 112, 600, `clamp(24px, 2.4vw, 36px)`. Body: wdth 100, 400, 17px/1.6, max 68ch. Small data (dates, counts, file refs): wdth 75, 500, 13px/1.3, `font-variant-numeric: tabular-nums`. **No monospace, no all-caps labels, no tracked eyebrows, no `→` appended to link text, no "A · B · C" meta strings.**
- Layout: full bleed; content grid 12 columns, max-width 1440px, side padding `clamp(20px, 4vw, 56px)`; left-aligned. Sections separated by space and 1px `--p-rule`, not boxes. Radius 0 on media, 2px on controls.
- Signature motion (the one memorable thing): **redaction reveal** — large statements render under solid black-on-white bars (`--p-white` bars over text) that slide off line by line as the statement enters (stagger 90ms, 600ms, `power3.out`). Used on: home mission statement, each umbrella catchphrase, operations chapter titles, command mission. Nowhere else.
- Supporting motion (Anduril-quiet): headlines rise 24px + fade once on enter; pinned scenes (ScrollTrigger `pin`, `scrub: true`) with crossfading media; horizontal capability rail (wheel/drag, `scroll-snap` fallback); counters tick to value once on enter (1.2s); nav transparent over hero → solid `--p-black` after 80px, hides on scroll down / returns on scroll up; full-screen menu overlay (gunmetal, links in display type); 450ms black page-wipe on route change; slow 1.0→1.06 scale on media inside frames while in view (scrubbed); link underline draws in on hover; fine-pointer-only custom cursor ring over video/rail ("Drag" over the rail).
- Video: `<video muted loop playsInline autoPlay preload="metadata" poster=…>`, darkened by a `rgba(0,0,0,.45)` overlay; paused when off-screen (IntersectionObserver); under `prefers-reduced-motion: reduce` show the poster only, skip GSAP scrubs/pins (content renders statically, redaction bars start removed), and the page wipe becomes a 120ms fade.
- Media files live in `public/rmh-pmc/media/` and are referenced only through the manifest `components/rmh-pmc/media.ts`. Missing files must degrade to the poster / a `--p-gunmetal` block, never a broken element.

## Global Constraints

- Dark only: `.rmhp-root` sets its own palette; no `.style-graphite`/`.style-default` branches.
- Every user-facing string through `t('key', { defaultValue })` in namespace `c-rmh-pmc` (already in `NAMESPACES`); new wording = new keys; no `{/* */}` comment immediately before a `t()` call; run `pnpm i18n:extract` at the end and check `locales/en/c-rmh-pmc.json`.
- Owner override (2026-12-05): site-tier design rules may be broken where they conflict with this brief. `rmh-pmc` is already in the design-scope exemption list. When a repo gate conflicts, change the gate (allowlist entry/comment) in the same commit and say why in the message — never bypass the commit gate.
- No new dependencies. GSAP via `import { gsap } from 'gsap'; import { ScrollTrigger } from 'gsap/ScrollTrigger';`, registered once, client-only (inside `useEffect`/`useLayoutEffect`; SSR must render all content statically and readable).
- Keep `overflow-x:clip` and `env(safe-area-inset-top,0px)` in `rmh-pmc.css` (asserted by `lib/__tests__/responsive-layout-contract.test.ts`).
- SEO: per-route `head()` with `buildMeta`/`buildCanonical` from `@/lib/seo`; every new route resolves an OG card (`lib/__tests__/og-page-coverage.test.ts`).
- Do not touch unrelated working-tree changes (`lib/rmhark-ai/*`, `docs/announcements/*`, `cli/`, `docs/superpowers/plans/*.local.md`). Subagents do **not** commit; the controller commits each wave with explicit paths.

## Review Focus

1. **No JavaScript / SSR first paint** — every page's text, links and the contact form must be present and readable in server HTML with motion not yet attached (redaction bars must not hide text before hydration: bars are added by JS, or CSS-hidden until `.is-armed`). Test: render-to-string check in Task 1.
2. **Reduced motion** — `prefers-reduced-motion: reduce` gets no pins, scrubs, autoplay or wipes, and nothing is left invisible. Test: `motion/prefers.ts` unit test + manual check in Task 7.
3. **Missing media file** — a 404 on a video/image leaves a gunmetal block with the poster/alt, not a broken icon or a blank hero with unreadable text. Covered by `BackgroundVideo` behaviour and Task 7 check.
4. **Newsroom empty / unknown slug** — zero `rmh-pmc` posts shows an empty state ("No statements cleared for release yet."); an unknown or non-PMC slug at `/rmh-pmc/newsroom/<slug>` is a 404, not another business's post. Test in Task 2.
5. **Route-change cleanup** — ScrollTriggers and pins are killed on unmount so navigating Home → Operations → Home does not stack pins or leave the page wipe stuck. Test: `useGsapScope` cleanup unit test (Task 1) + manual nav loop in Task 7.

---

### Task 1: Foundation — tokens, fonts, layout, nav, footer, page wipe, motion primitives, media manifest

**Files:**
- Rewrite: `components/rmh-pmc/rmh-pmc.css` (new token system per brief; keep `overflow-x:clip` and `env(safe-area-inset-top,0px)`)
- Rewrite: `components/rmh-pmc/Layout.tsx`, `components/rmh-pmc/shared.tsx` (Nav, MenuOverlay, Footer, PageWipe, Cta, SectionRule)
- Create: `components/rmh-pmc/motion/gsap.ts`, `motion/prefers.ts`, `motion/useGsapScope.ts`, `motion/RedactReveal.tsx`, `motion/Rise.tsx`, `motion/Counter.tsx`, `motion/PinnedSteps.tsx`, `motion/Rail.tsx`, `motion/BackgroundVideo.tsx`, `motion/Cursor.tsx`
- Create: `components/rmh-pmc/media.ts`
- Delete: `components/rmh-pmc/Mercury.tsx`, `components/rmh-pmc/mercury-renderer.ts` (and their imports — temporarily stub Mercury usages in old pages by removing the element)
- Modify: `app/routes/rmh-pmc.tsx` (import `@fontsource-variable/archivo/wdth.css` or the package's width-axis CSS — check which file the package ships)
- Modify: `lib/__tests__/raf-loop-allowlist.test.ts` (remove `mercury-renderer.ts`; remove/adjust `rmh-pmc/shared.tsx` and `ContactPage.tsx` entries to match reality — entries come out; if a new file must call rAF, add it with a settle-condition comment)
- Test: `components/rmh-pmc/__tests__/foundation.test.tsx`

**Interfaces (Produces):**
- `media.ts`: `export type PmcMediaId = 'hero' | 'special-operations' | 'aviation' | 'maritime' | 'intelligence' | 'influence' | 'protective' | 'sovereign' | 'operations' | 'overdrive' | 'no-reservations' | 'exodus' | 'careers' | 'command' | 'swat-1' … 'swat-6'`; `export interface PmcMedia { video?: string; poster: string; alt: string }` (alt is an i18n key + default, e.g. `{ key: 'media-hero-alt', default: '…' }`); `export const MEDIA: Record<PmcMediaId, PmcMedia>` with paths `/rmh-pmc/media/<id>.mp4` / `.jpg` (files may not exist yet).
- `prefers.ts`: `export function prefersReducedMotion(): boolean` (false on server).
- `useGsapScope.ts`: `export function useGsapScope(setup: (ctx: { gsap; ScrollTrigger; reduced: boolean }) => void, deps?: unknown[]): React.RefObject<HTMLElement>` — runs `gsap.context(setup, ref)` client-side, `ctx.revert()` on unmount.
- `<RedactReveal as?="h2" className? text: string />` — splits on explicit `\n` into lines; server HTML is plain readable text; client adds bars and animates them off on enter; reduced → no bars.
- `<Rise>{children}</Rise>`, `<Counter value: number suffix?: string prefix?: string />`.
- `<PinnedSteps steps: Array<{ id: string; media: PmcMediaId; content: ReactNode }> />` — pins the section, crossfades media and content per step; reduced/no-JS → steps stacked vertically.
- `<Rail items: Array<{ href: string; media: PmcMediaId; title: string; line: string }> />` — horizontal rail of tall panels, wheel/drag + scroll-snap, hover plays panel video (fine pointer only).
- `<BackgroundVideo media: PmcMediaId priority?: boolean dim?: number />` — the video rules from the brief; on `error` falls back to poster, poster error → gunmetal block.
- `shared.tsx`: `Nav`, `Footer`, `PageWipe`, `Cta({ to, children, variant: 'ink' | 'line' })`, `PageHero({ media, title, line, redact?: boolean })`.
- Nav links (in order): Capabilities, Operations, Newsroom, Careers, Command; CTA "Request a briefing" → `/rmh-pmc/contact`. Footer: company line in display type, link columns (Capabilities: five umbrellas; Company: Operations, Newsroom, Careers, Command, Contact), "© 2026 RMH PMC LLC · An RMH Studios company" (existing key), fiction disclaimer.

- [ ] **Step 1: Write failing tests** in `foundation.test.tsx`: (a) `renderToString(<RedactReveal text={'Peace through lethality.\nOrder through strength.'} />)` contains both lines as text and no element with class `rx-bar`; (b) `prefersReducedMotion()` returns `false` when `window` is undefined and mirrors a mocked `matchMedia('(prefers-reduced-motion: reduce)')`; (c) `useGsapScope` calls `revert()` on unmount (mock `gsap.context`); (d) every `MEDIA` entry has a `poster` under `/rmh-pmc/media/` and an `alt` key; (e) `renderToString(<Footer/>)` (wrapped in a router/i18n test harness used elsewhere in the repo — find one with `grep -r "renderToString" components/**/__tests__`) contains "Peace through lethality." and "RMH PMC is a work of fiction."
- [ ] **Step 2:** `pnpm vitest run components/rmh-pmc/__tests__/foundation.test.tsx` → FAIL (modules missing).
- [ ] **Step 3:** Implement the files above per the brief. Layout renders `<Nav/>`, `<PageWipe/>` (keyed on pathname from `useRouterState`), `<main id="main">`, `<Footer/>`, `<Cursor/>`; keep a skip link.
- [ ] **Step 4:** Tests PASS; `pnpm typecheck` clean for these files; `pnpm vitest run lib/__tests__/raf-loop-allowlist.test.ts lib/__tests__/responsive-layout-contract.test.ts` PASS.

### Task 2: Newsroom — data, index, article, intelligence redirect

**Files:**
- Modify: `lib/blog.ts` — add `export async function getPostsByBusiness(business: string, fields: string[] = [], limit?: number)` (orderBy `date desc`, `where: { business }`, same field-selection behaviour as `getAllPosts`); `getPostBySlug` unchanged.
- Create: `lib/rmh-pmc/newsroom.ts` — `createServerFn` wrappers: `fetchPmcPosts({ data: { limit?: number } })` → `Array<{ slug, title, date, description, image? }>`; `fetchPmcPost({ data: slug })` → post with `content`, throws `notFound()` unless `business === 'rmh-pmc'`.
- Create: `app/routes/rmh-pmc/newsroom/index.tsx`, `app/routes/rmh-pmc/newsroom/$slug.tsx`, `components/rmh-pmc/NewsroomPage.tsx`, `components/rmh-pmc/ArticlePage.tsx`
- Rewrite: `app/routes/rmh-pmc/intelligence.tsx` → `beforeLoad` throws `redirect({ to: '/rmh-pmc/newsroom', statusCode: 301 })`
- Delete: `components/rmh-pmc/IntelligencePage.tsx`
- Test: `lib/__tests__/blog-by-business.test.ts`, `components/rmh-pmc/__tests__/newsroom.test.tsx`

**Interfaces:** Consumes Task 1 (`PageHero`, `Rise`, `media.ts`). Produces `fetchPmcPosts` (used by Home, Task 4).

Article page: PMC hero (title in display type, date in small-data style, description), body via `ArticleBody` from `@/components/reading/ArticleBody` with `kind="blog"` — or `ReactMarkdown` + `markdownComponents` if `ArticleBody`'s site styling fights the dark palette; restyle with `.rmhp-article` scoped CSS (prose 17px/1.6, max 68ch, blockquote as large display-type pull quote, links underlined in `--p-white`). Canonical points to `/blog/<slug>` (my call: avoids duplicate content); OG image `ogCardPath('blog', slug)` unless the post has an image.

- [ ] **Step 1: Failing tests:** `getPostsByBusiness('rmh-pmc')` calls `prisma.blogPost.findMany` with `where: { business: 'rmh-pmc' }`, `orderBy: { date: 'desc' }` and `take` when limit given (mock `@/lib/prisma.server` the way existing lib tests do); NewsroomPage with `posts=[]` renders "No statements cleared for release yet."; with two posts renders both titles linking to `/rmh-pmc/newsroom/<slug>`; `fetchPmcPost` logic (extract the check into `assertPmcPost(post)` and test it) throws for `business: 'rmh-studios'`.
- [ ] **Step 2:** Run → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Tests PASS; typecheck clean.

### Task 3: Capabilities — overview + five umbrella pages

**Files:**
- Create: `components/rmh-pmc/capabilities.ts` — `export type UmbrellaId = 'special-operations' | 'intelligence' | 'influence' | 'protective-services' | 'sovereign-solutions'`; `export const UMBRELLA_IDS: readonly UmbrellaId[]`; `export function useUmbrellas(): Umbrella[]` returning translated `{ id, name, owner?, catchphrase, summary, media: PmcMediaId, capabilities: Array<{ id, name, line, body, media: PmcMediaId }> }` (strings via `t()` here so Home and the overview share them).
- Rewrite: `components/rmh-pmc/CapabilitiesPage.tsx` (overview, five large panels).
- Create: `components/rmh-pmc/UmbrellaPage.tsx` (`{ id: UmbrellaId }`: `PageHero` with `RedactReveal` catchphrase → intro → `PinnedSteps` over capabilities → company-line break → CTA).
- Create routes: `app/routes/rmh-pmc/capabilities/index.tsx` (move from `capabilities.tsx`, delete the old file) and `app/routes/rmh-pmc/capabilities/$id.tsx` (`params.id` validated against `UMBRELLA_IDS`, else `notFound()`; head title "<Name> — RMH PMC", description = summary).
- Test: `components/rmh-pmc/__tests__/capabilities.test.tsx`

**Interfaces:** Consumes Task 1. Produces `useUmbrellas`, `UMBRELLA_IDS` (used by Home rail and Footer links — Footer may switch to these in Task 4).

Copy per the brief's umbrella table. Special Operations: five regiment steps 1st→5th, media `swat-1`…`swat-4`/`aviation`/`maritime`, plus a dark SWAT image strip; mention all operators are elite and each regiment owns one branch. Intelligence keeps the "cleared liaison architecture" satire. Write 2–3 sentence bodies per capability in the Propaganda voice, grounded in the old copy and the posts.

- [ ] **Step 1: Failing tests:** `UMBRELLA_IDS` has exactly the five ids in order; each umbrella's catchphrase equals the brief's exact string; special-operations has five capabilities named "1st Special Operations Regiment" … "5th Special Operations Regiment" with Direct Action / Hostage Rescue & Recovery / Counterterrorism / Aviation / Maritime; overview renders five links to `/rmh-pmc/capabilities/<id>`.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** PASS + typecheck.

### Task 4: Home

**Files:** Rewrite `components/rmh-pmc/HomePage.tsx`; modify `app/routes/rmh-pmc/index.tsx` (new TITLE/DESC in the new voice; add `loader: () => fetchPmcPosts({ data: { limit: 3 } })`); Test `components/rmh-pmc/__tests__/home.test.tsx`.

**Interfaces:** Consumes `BackgroundVideo`, `RedactReveal`, `Rail`, `Counter`, `Rise`, `Cta` (Task 1); `useUmbrellas` (Task 3); `fetchPmcPosts` (Task 2).

Sections in order: hero (100svh `BackgroundVideo media="hero" priority`, company line on three lines arriving word by word, a small sodium live dot + "Los Sueños: curfew in force, 20:00–05:00" status line, scroll cue) · mission (`RedactReveal`, e.g. "We were asked to make a difficult situation quieter.\nWe made it silent." — write your own in voice) · capabilities `Rail` (five umbrellas, catchphrase as line) · Los Sueños teaser (counters 3 / 3 / 100%, link to Operations) · Newsroom (3 latest, empty state as Task 2) · closing CTA band ("Warriors, not apologies." + Request a briefing).

- [ ] **Step 1: Failing tests:** SSR of HomePage (posts prop/loader mocked) contains "Peace through lethality.", "Order through strength.", five umbrella links, a link to `/rmh-pmc/operations`, and the posts' titles.
- [ ] **Steps 2–4:** FAIL → implement → PASS + typecheck.

### Task 5: Operations — Los Sueños

**Files:** Create `components/rmh-pmc/OperationsPage.tsx`, `app/routes/rmh-pmc/operations.tsx`; Test `components/rmh-pmc/__tests__/operations.test.tsx`.

Structure: hero (`media="operations"`, "Los Sueños: order restored", curfew line) · "The bottom line" (Three nights. Three operations. Three wins. — counters) · three chapters, each a full-viewport pinned scene with its own media (`overdrive`, `no-reservations`, `exodus`): chapter title via `RedactReveal` ("Operation Overdrive" / "Operation No Reservations" / "Operation Exodus"), location (The Last Roadhouse / Red Silk Lantern Court / Sabotka Fishing Co.), a short retelling in the post-mortem voice (paraphrase and tighten; keep the best lines: "Building secured in under an hour. A company record.", "That is a 100% reduction.", "We delivered finality, and we have invoiced accordingly.") · "Our warriors" · "What happens now" (resident instructions list) · link to the full statement in the Newsroom (`/rmh-pmc/newsroom/los-suenos-order-restored`).

- [ ] **Step 1: Failing test:** SSR contains all three operation names, all three locations, and the newsroom link. **Steps 2–4:** FAIL → implement → PASS.

### Task 6: Careers, Command, Contact + operators redirect

**Files:** Create `components/rmh-pmc/CareersPage.tsx` + `app/routes/rmh-pmc/careers.tsx`; rewrite `app/routes/rmh-pmc/operators.tsx` → 301 redirect to `/rmh-pmc/careers`; delete `components/rmh-pmc/OperatorsPage.tsx`; rewrite `components/rmh-pmc/CommandPage.tsx`, `components/rmh-pmc/ContactPage.tsx` (routes keep paths; update head copy); Test `components/rmh-pmc/__tests__/company-pages.test.tsx`.

- Careers: hero (`media="careers"`), "Pass selection first. Nobody has." · four stages as a numbered sequence (Application & Records, Vetting & Clearance, Assessment & Selection, Badging & Deployment) · roles (from old OperatorsPage, restyled) · pretend "Begin application" → `/rmh-pmc/contact?type=Selection` (check `INQUIRY_TYPES` keeps a matching value).
- Command: hero (`media="command"`), mission statement `RedactReveal`, six doctrine principles as rows on rules (not cards), operations centre section, ethics ("We follow the rules of engagement. All of them." stays), CTA.
- Contact: dark form, fields as before, `?type=` preselect retained, submit shows confirmation with no network request; inputs 44px tall on touch, labels visible, focus ring sodium.

- [ ] **Step 1: Failing tests:** Careers SSR has the four stage names in order; Command SSR has all six doctrine titles; Contact SSR has a `<form>` and preselects the type from the search param; submitting (testing-library) shows the confirmation and calls no `fetch` (spy).
- [ ] **Steps 2–4:** FAIL → implement → PASS.

### Task 7: Integration — media, SEO/OG, i18n, gates, browser verification

- [ ] Media: once the owner approves the download list, save files to `public/rmh-pmc/media/<id>.(mp4|jpg)` (transcode nothing; pick ≤ 1080p renditions; target ≤ 6 MB per video) and confirm every `MEDIA` id resolves.
- [ ] SEO/OG: every new route has `head()`; run `pnpm vitest run lib/__tests__/og-page-coverage.test.ts`; if `/rmh-pmc/*` sub-routes need their own section cards, add them to `lib/og/static-cards.ts` (+ `static-card-index.ts` if required by its test) and regenerate per `docs/open-graph.md`.
- [ ] `pnpm i18n:extract`; confirm new keys in `locales/en/c-rmh-pmc.json`; `pnpm vitest run lib/__tests__/i18n-default-drift.test.ts`.
- [ ] `pnpm api:routes` not needed (no API routes). `pnpm typecheck`, `pnpm lint` on changed files, `pnpm check:consistency --base main` scoped to this work; fix or adjust gates per Global Constraints.
- [ ] Browser: `pnpm dev`, visit every page at 1280px and 390px; check hero video, redaction reveal, pins, rail, counters, nav hide/show, menu overlay, page wipe, Home→Operations→Home with no stacked pins, a missing-media case (rename one file temporarily), reduced-motion emulation, and JS-disabled readability of Home.
