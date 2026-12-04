# 03 — Flyover: On / Off, before the first paint

Surface: Settings › Appearance › Motion (`/settings/appearance`), the desktop margin's dock (≥ 1280 px), the keyboard
(`Shift + ~`), the pre-paint script, the appearance sync. Wave 1 (slot C). Namespace `flyover-settings`. Schema: one
nullable column (`AppearancePreference.flyover`), migration `20270115010300_s16_flyover_pref`. Depends on Wave 0.

## User story

As a member who would rather read the flat page — because motion bothers me, my machine is slow, or I simply prefer it
— I want one setting that turns the flyover off everywhere, remembered on my account and on this device, applied before
the page paints so I never see it start and stop, and turned off for me automatically when my device asks for reduced
motion or I have stopped the globe's motion.

## Requirements elicitation

- **What exists (verified):** "Globe motion" (`JELLY_MOTION_LEVELS` `lively | still`, `lib/appearance/prefs.ts`) is the
  exact pattern: the constants and DOM applier in `prefs.ts` (`applyJellyMotion`, `JELLY_MOTION_KEY`
  `rmh-jelly-motion`, present only for the non-default value), the zod half in `lib/appearance/prefs-schema.ts`
  (`appearanceComfortSchema.jellyMotion`), the account column `AppearancePreference.jellyMotion`
  (`prisma/schema/profile.prisma`, `@@map("appearance_preference")`), the sync route
  (`lib/preferences/api/preferences.appearance.server.ts`, contract `lib/preferences/preferences.contract.ts`), the
  account seed that the pre-paint applies before first paint (`lib/appearance/account-seed.ts`,
  `lib/prepaint/account-seed.ts`), the "most recent wins" merge (`lib/appearance/sync-merge.ts`, `FIELDS`), the store
  (`stores/themeStore.ts` `jellyMotion`, `setJellyMotion`), `components/Providers.tsx` (reads storage on mount, applies,
  writes, takes the remote value), `components/settings/appearance-actions.ts` (reset and import), the row in
  `components/settings/AppearancePanel.tsx`'s Motion section (`SettingsSelectRow`), the pre-paint theme step
  (`lib/prepaint/theme.ts`, which already reads `rmh-jelly-motion`), and the test that holds all of them in agreement
  (`lib/__tests__/appearance-jelly-motion.test.ts`). Shortcuts are declared in `SITE_SHORTCUTS`
  (`lib/shortcuts/registry.ts`, `findShortcutConflicts`, `isTypingTarget`) and dispatched by
  `components/site/KeyboardShortcuts.tsx`. The desktop margin's dock is `components/shell/MarginActions.tsx`.
  `CLAUDE.md` says the retired reduced-motion *setting* must not return and M7 is the one reduced-motion rule; the
  retired `AppearancePreference.reduceMotion` column is still in the schema with stale values.
- **Reference (traced):** REF-F02 (keybind with its guards), F03 (a visible control on desktop fine pointers), F04
  (URL entry), F05 (exit by key, control, navigation), F45 (the icon morph), F46 (the control's arrival), N07
  (persistence, reversed by the owner), N09 (reduced motion, strengthened by the owner); E-§2.6 (the corner button).
- **Owner decisions:** O-16-2 (opt-out by a setting, signed in and signed out, before first paint; a keybind only as a
  convenience), O-16-3 (OS reduced motion and Globe motion Still turn it off, live), O-16-1 (on by default).
- **Decisions:**
  - **This is a feature setting, not the retired reduced-motion setting.** It names one presentation ("Flyover"),
    defaults On, and turning it Off returns the original experience; it does not change any other motion on the site
    (M1–M9 are untouched, M7 still governs the globe and the chrome), and it is not consulted by anything but the
    flyover. Reduced motion is honoured *in addition* through the OS signal, which is what M7 already uses. A new
    column (`flyover`) on purpose: the retired `reduceMotion` holds stale values with different semantics, as
    `jellyMotion`'s own comment says of itself.
  - **Values** `on | off`, default `on`. The attribute `html[data-flyover='off']` is present only when the *effective
    pre-paint* state is off: the setting is Off, or `prefers-reduced-motion: reduce`, or
    `html[data-jelly-motion='still']`. The stored key `rmh-flyover` holds the setting only: `off`, or absent for On
    (it is never written because of reduced motion or Still, so turning those back restores the member's own choice).
  - **The page toggle** (`Shift + ~`, the dock button, `?flyover=on|off`): changes this page view only, never the
    stored value (Q9); announced. Under reduced motion or Still it does nothing but announce why.
  - **The dock toggle** sits in the desktop margin's action row (≥ 1280 px, fine pointer; the margin is not displayed
    below), as an icon button with `FlyoverIcon` and a tooltip "Flat page" (when on) / "Flyover" (when off). The phone
    gets no button: the pill lane is closed to new controls (L1a), and the setting is the phone's control.
  - **No `Escape` exit** (REF-F05 adapted): `Escape` closes menus, dialogs and the globe site-wide.

## Functional requirements

- FR-1 `lib/appearance/prefs.ts`: `FLYOVER_LEVELS = ['on', 'off'] as const`, `FlyoverSetting`, `DEFAULT_FLYOVER = 'on'`,
  `FLYOVER_KEY` (re-exported from `lib/flyover/constants.ts`, Wave 0), `isFlyoverSetting`, `resolveFlyoverSetting`, `flyoverOffBeforePaint({ setting,
  reducedMotion, still })`, `applyFlyover(html, offBeforePaint)` (sets or removes `data-flyover='off'`), each with the
  jelly-motion functions' contract comments.
- FR-2 Schema: `flyover String? @db.VarChar(8)` on `AppearancePreference` after `jellyMotion`, documented the way
  `jellyMotion` is; migration `20270115010300_s16_flyover_pref`:
  `ALTER TABLE "appearance_preference" ADD COLUMN "flyover" VARCHAR(8);` (nullable, no backfill: null means On).
- FR-3 Sync: `appearanceComfortSchema.flyover = z.enum(FLYOVER_LEVELS).nullable().optional()`; the route reads and
  writes it beside `jellyMotion` (GET returns `flyover: row?.flyover ?? null`; PUT sets it when not `undefined`); the
  contract's response type gains `flyover: string | null`; `sync-merge.ts`'s `FIELDS` gains `'flyover'`;
  `account-seed.ts` seeds `rmh-flyover` (`'off'` or `null`) so the pre-paint applies a member's choice on every device
  before first paint.
- FR-4 Store and runtime: `themeStore` gains `flyover` and `setFlyover`; `Providers.tsx` reads `FLYOVER_KEY` on mount,
  writes it only for `off`, applies `applyFlyover(html, …)` whenever the setting, the jelly motion or the OS
  reduced-motion `change` event changes (a `matchMedia` listener added beside the existing ones), raises
  `emitFlyover('setting')` on each change and `emitFlyover('theme')` when the edition or a bought theme changes, and
  takes `remote.flyover` from the account like `remote.jellyMotion`. `appearance-actions.ts` resets and imports it.
- FR-5 `lib/prepaint/flyover.ts` (`flyoverStep`), registered in `PREPAINT_STEPS` after `theme` (which reads the jelly
  level first) with `discord: true`: reads `rmh-flyover`, `matchMedia('(prefers-reduced-motion: reduce)')` and
  `html[data-jelly-motion]`, and stamps `data-flyover='off'` when any says off. ≤ 300 B minified. Regenerate with
  `pnpm prepaint:build` (the generated file is not tracked).
- FR-6 `lib/flyover/eligibility.ts`: `resolveFlyover(input): { on: boolean; reason: FlyoverOffReason | null }` in plan
  §Eligibility's order, pure; `readEligibilityInput(doc, win)` gathers the input in the browser (attributes, media
  queries, `sessionStorage['rmh-flyover-failed']`, the page override, `?flyover=on|off` parsed with
  `URLSearchParams`, the surfaces table).
- FR-7 Appearance row: in the Motion section, after "Globe motion", a `SettingsSelectRow` "Flyover" with options "On" /
  "Off" and the hint "Long pages and feeds lift into a moving 3D drawing. Off shows the flat page." When the setting is
  On but the flyover is off for another reason, a second line in `t-meta`: "Off on this device: it asks for reduced
  motion" or "Off while Globe motion is Still". Beside the label, `FlyoverIcon` (FR-9) as a small illustration whose
  morph follows the option's hover and focus. Persisted with `persistIfSynced({ flyover })` like the globe row.
- FR-8 Keybind: a `SITE_SHORTCUTS` entry `site.flyover-page` with keys `['~']`, scope `global`, label "Flyover on this
  page" (`ns: 'flyover-settings'`), whose `run` raises `emitFlyover('toggle-page')`, and a `when` guard that is true
  only while a `[data-flyover-surface]` is on the page and `html.app-route` is absent (a `global` shortcut is otherwise
  live in games too; with the guard it is inert and unlisted off the flyover's surfaces, V-28); ignored when `isTypingTarget`, with modifiers other than
  Shift, on `repeat`, during IME composition, inside a dialog, menu, listbox, combobox, `[aria-modal=true]` or
  `[popover]` (REF-F02's guard list); `findShortcutConflicts()` stays empty.
- FR-9 `components/flyover/FlyoverIcon.tsx`: a 24×24 SVG line icon (1px stroke, round caps, `currentColor`) whose
  `amount` 0..1 morphs a flat square into an isometric cube (rotation up to 24° about x and 30° about y, depth 19 → 13
  units, back edges at the muted token instead of 35 % opacity), with a floor line and an exponential curve
  `(e^(3.2x) − 1)/(e^3.2 − 1)` of 40 samples ending in a 1px dot (§2.6); hover and focus-visible drive `amount` to 1 at
  1/600 per ms and back (the scheduler is not involved: a WAAPI animation of a CSS custom property, or 12 discrete
  steps on `:hover`, chosen by the implementer and tested); `amount` follows the transition's progress while one runs
  (04 raises it on the bridge).
- FR-10 Dock toggle: `MarginActions` renders a third icon button (only where the margin is displayed and the pointer is
  fine, and only when the page has a flyover surface) with `FlyoverIcon`, `aria-pressed` reflecting the page state,
  and the label "Flat page" / "Flyover"; it arrives once the page is scrolled past the first screen (`past`, already
  computed by `MarginColumn`), revealed by drawing the icon's strokes (`stroke-dashoffset`, 450 ms after a 550 ms delay)
  and its tooltip clipped in from the start edge (`clip-path: inset`, 350 ms, 80 ms delay) — no `mask` (B2). Its focus
  ring is the global K10 ring.
- FR-11 Announcements for the page toggle: "Flyover on for this page", "Flat page for this page", and under reduced
  motion "Flyover is off: your device asks for reduced motion" (through the engine's live region, via labels).

## Non-functional requirements

- **Before first paint:** a member with Off sees no flyover chunk requested, ever (checked in the browser: no request
  for the boot chunk); the attribute is on `<html>` in the first frame (the FOUC harness, `testing/e2e/fouc.mjs`).
- **Signed out and signed in:** the setting persists in `localStorage` for everyone and on the account when sync is on
  (the existing "Sync appearance" switch governs it, as every other appearance field).
- **Live:** toggling the OS reduced-motion setting while a surface is open stops the flyover within one frame, with no
  transition (it is off for motion's sake); turning Globe motion to Still likewise.
- **Critical path:** the pre-paint step ≤ 300 B minified; `prefs.ts` stays zod-free (its header explains why).
- **Accessibility:** the row is the existing `SettingsSelectRow` (labelled, keyboard operable); the dock button has a
  name and `aria-pressed`; the icon is `aria-hidden`.
- **Steel:** the row uses existing primitives and utilities only; the dock button reuses `.site-margin__top`'s styles
  and adds its own rules to `components/shell/site-shell.css` only if the byte count of the built site sheet does not
  grow (otherwise to `components/flyover/flyover-dock.css`, imported by `MarginActions` lazily with the button).

## Testing requirements

- Main suite: extend `lib/__tests__/appearance-jelly-motion.test.ts`'s pattern as a new
  `lib/__tests__/appearance-flyover.test.ts`: the PUT handler (auth and Prisma mocked, fakes through `shapeChecked`)
  stores and returns `flyover`; the zod schema, the account seed, the store, the DOM applier and the pre-paint agree;
  the attribute and key exist only for off.
- Product suite `lib/flyover/__tests__/eligibility.product.test.ts`: every reason in order; overrides; the URL
  parameter.
- `lib/prepaint/__tests__/steps.test.ts` (extended) and `lib/__tests__/fouc-contract.test.ts`: the step runs, in order,
  and never throws with storage blocked.
- `lib/appearance/__tests__/sync-merge.test.ts` (extended): `flyover` merges most-recent-wins.
- `lib/__tests__/shortcut-registry.test.ts`: no conflict; a render test of the guard (`isTypingTarget`, dialog, menu).
- Render test `components/flyover/__tests__/flyover-icon.test.tsx`: amount 0 is a square, 1 is the cube with the curve
  (path counts and endpoints).
- Migration: `lib/__tests__/migration-safety.test.ts`, `.github/scripts/check-migrations-additive.mjs`; `prisma
  validate`.
- Browser (`--case flyover-setting`): `/settings/appearance` at 390 and 1280, Day and Night, `ar`; choose Off, reload
  `/?flyover=on`… then plain `/`: no boot chunk requested and `data-flyover='off'` in the first frame; emulate
  `prefers-reduced-motion: reduce` mid-page: the scene stops at once; the dock toggle at 1280 arrives after scrolling
  and toggles the page; `Shift + ~` toggles, is ignored inside the composer.

## Acceptance criteria

- [ ] Appearance has "Flyover: On / Off", default On, remembered on the device and, with sync on, on the account.
- [ ] Off applies before the first paint on every device the member uses; no flyover code is downloaded.
- [ ] Reduced motion (OS) and Globe motion Still turn it off at once and say so in the row.
- [ ] `Shift + ~` and the desktop dock button switch the current page only, and are ignored while typing.
- [ ] The migration is additive and the retired `reduceMotion` column is untouched.
- [ ] Account deletion erases the value with its row (`AppearancePreference` is `erase` in
      `lib/account/erasure-registry.ts`; `lib/account/erasure-coverage.server.ts` removes the row with `deleteMany`), and the data export is
      unchanged (it carries no `AppearancePreference` field today, like `jellyMotion`; validation V-16).

## Out of scope

The engine (01), the transition (04), telemetry of opt-outs (23).
