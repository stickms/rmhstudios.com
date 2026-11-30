# Mobile Login Sheet Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Below `lg`, `/login` shows the painting full-page behind the sign-in, which becomes a bottom sheet.

**Architecture:** Only the layout of `app/routes/login.tsx` changes below `lg`: `<main>` becomes a positioned column, the painting wrapper stretches over it, and the form column becomes a bottom-anchored overlay surface. `LoginPainting` already fills its parent and develops preview, 320px, then sharp, so it needs at most a focal-point tweak. From `lg` up the markup and classes keep today's grid.

**Tech Stack:** TanStack Start, React 19, Tailwind with `--site-*` tokens, Steel surface roles, Vitest.

**Spec:** `docs/superpowers/specs/2026-11-30-login-mobile-sheet-design.md`

## Global Constraints

- Desktop (`lg` and up) is unchanged: 50/50 grid, painting on the start side with `border-e`.
- No `filter`, `backdrop-filter`, gradient or `position: fixed` full-viewport layer. The painting is `absolute` inside `<main>`.
- The sheet is `.surface-overlay` (1px border, the only shadow). Tokens and `ui/` primitives only; top corners use the site radius token (`rounded-site`), never `rounded-lg`/`-xl`/`-2xl`.
- The bottom padding keeps `env(safe-area-inset-bottom)`. The back pill is offset by the top safe-area inset.
- No new strings except through `t("key", { defaultValue })`; run `pnpm i18n:extract` if any are added. Reuse the existing `back-to-home` key.
- Every state inside the sheet keeps working unchanged: sign in, sign up with avatar, email code, two-step code, two-step offer and setup, forgot password, link notices.
- The final background is sharp. The only softness is the existing loading blur-up.

## Review Focus

- Sign-up (avatar, display name, email, password, bot check) is taller than a short phone: the page scrolls and every control stays reachable.
- The email-code and two-step screens (autofocus, on-screen keyboard) stay usable when the sheet is near full height.
- Arabic (`dir="rtl"`): the back pill and the sheet header flip to the correct side.
- Night mode: the logo and kicker on the painting stay readable over all four paintings (meadow, twilight, harvest, coast).
- Before the painting loads, or if it fails to, the page shows a flat fallback colour and the sheet is still usable.

---

### Task 1: Rework the mobile layout

**Files:**
- Modify: `app/routes/login.tsx` (the returned `<main>` block, roughly lines 740-1186, plus the back link at the end of the form column)
- Modify: `components/auth/LoginPainting.tsx:26` (the `LAYER` focal point, only if the tall crop needs it)

**Interfaces:**
- Consumes: `LoginPainting` (default props, fills its `relative` parent); `Link` from `@tanstack/react-router`; `cn` from `@/lib/utils`; `useArrival`.
- Produces: no new exports. `LoginPage` keeps its props and state.

- [ ] **Step 1: Capture "before" screenshots**

Run the dev server (`pnpm dev`, port 7005). With the pre-installed Playwright, take `/login` at 390x844 and 1280x800 in Day and Night, save them in the scratchpad directory. Expected: the band layout on 390 and the split on 1280, as a baseline.

- [ ] **Step 2: Make `<main>` and the painting wrapper positioned**

In `app/routes/login.tsx`, the `<main>` gets `relative` and, below `lg`, `justify-end`; the painting wrapper becomes `absolute inset-0` below `lg` and returns to `lg:relative lg:inset-auto` with the existing `lg:border-e` from `lg` up. Remove the band's fixed height, `max-h-*`, `min-h-40` and `border-b` below `lg`. Keep `bg-site-bg-subtle` as the flat fallback, `aria-hidden`, and `overflow-hidden`.

- [ ] **Step 3: Turn the form column into the sheet below `lg`**

Below `lg` the form column gets `surface-overlay`, `rounded-t-site rounded-b-none`, `relative z-10`, full width, `px-5 pt-3 pb-[max(1.5rem,env(safe-area-inset-bottom))]`, and a grab bar element (`aria-hidden`, a 36x4 token-coloured rule) above the heading. From `lg` up, it returns to today's classes: no surface, no border, no shadow, `max-w-sm`. A column that is taller than the screen must grow the page, not scroll inside itself.

- [ ] **Step 4: Move the brand onto the painting and left-align the heading**

Below `lg`, the logo and `site-kicker` render in an `absolute` block near the top of `<main>` (above the sheet, below the back pill), and the sheet header shows only the left-aligned `h1` and subheading. From `lg` up the brand block stays inside the form column, centred, as today. Render the brand once and reposition it with classes, so assistive tech does not read it twice. If a flat tint over the painting cannot give readable contrast for the kicker in either mode, keep the brand inside the sheet header instead.

- [ ] **Step 5: Replace the bottom "Back to home" link with a pill below `lg`**

Below `lg`, the existing `<Link to="/">` becomes an `absolute` pill at the top start corner (`start-4`, `top` offset by `env(safe-area-inset-top)`), styled as `surface-overlay` with the arrow icon and the existing `back-to-home` text, `min-h-11`. From `lg` up it stays at the bottom of the form as today. Use logical properties so Arabic flips it.

- [ ] **Step 6: Night tint**

Add one flat tint element over the painting wrapper below `lg`, using a Steel token with opacity in Night only (hidden from `lg` up). No gradient.

- [ ] **Step 7: Tune the crop if needed**

Check the four paintings at 390x844. If the focal subject (sun, moon or horizon) sits behind the sheet, adjust the `object-[...]` value in `LAYER` for the phone range in `components/auth/LoginPainting.tsx:26`; leave the `lg:` value alone. If 800px looks soft on a tall phone, add the 1600px `<source>` from a lower `min-width` in the `<picture>` there.

- [ ] **Step 8: Verify visually**

Re-take the screenshots from Step 1 plus: sign-up with the email form open (390x844, and 390x640 to force scrolling), the email-code screen, Arabic (`/login` with the locale set to `ar`), and each of the four paintings in Night. Expected: the painting fills the page behind a bottom sheet; the whole sheet is reachable by scrolling the page; the pill and header flip in Arabic; the desktop screenshots match the "before" ones.

- [ ] **Step 9: Run the gates and commit**

```bash
pnpm typecheck
pnpm lint
pnpm test lib/auth/__tests__/login-art.test.ts lib/__tests__/ios-edge-contract.test.ts lib/__tests__/design-consistency.test.ts
git add app/routes/login.tsx components/auth/LoginPainting.tsx
pnpm check:consistency
git commit -m "Show the login painting full-page on phones with the sign-in as a bottom sheet"
```

Expected: all pass. If `pnpm i18n:extract` is needed (new keys), run it and stage `locales/en/`.

### Task 2: Open the pull request

**Files:**
- None.

**Interfaces:**
- Consumes: the branch `claude/bold-mendel-krwccx` with Task 1 committed.
- Produces: a pull request that mirrors `.github/pull_request_template.md`.

- [ ] **Step 1: Run the branch gate**

```bash
pnpm check:consistency --base main
```

Expected: passes.

- [ ] **Step 2: Push and open the PR**

Push the branch, then create the PR as ready for review with the before/after screenshots described in its "Screenshots" section and the checklist items that were actually run ticked.
