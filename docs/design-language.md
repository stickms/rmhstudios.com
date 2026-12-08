# Design language: the working reference

> Audience: humans and coding agents. The statement is [`design.md`](../design.md) at the repo root: there is no house
> style, every page owes the reader the same things, and design work starts from
> [`design-sources.md`](./design-sources.md). This file is the working reference: the definition of done, the shared
> kit, what the pages ship today, and the gates. For the step-by-step "build a page that fits" checklist see
> [`page-consistency.md`](./page-consistency.md).
>
> **Direction, 2026-12-06 (owner).** "We've moved on from Steel": the company is design-forward. Steel's style rules
> were retired that day with every gate that held them (section 13 lists them). Its plan is kept for the record in
> [`archive/2026/plans/2026-11-11-steel-design-implementation.md`](./archive/2026/plans/2026-11-11-steel-design-implementation.md),
> beside Radial Plasmatic Jelly
> ([`archive/2026/plasmatic-jelly-design-language.md`](./archive/2026/plasmatic-jelly-design-language.md)). Nothing in
> the archive is current. Code comments still cite the plan's rule IDs (`K3`, `G7`, `L2`, `M9`): they say what a
> component was built to, not what a new one must do.

## 0. Definition of done for a UI commit

A change is done when all of this is true, in Day and Night, at 390px and at 1280px:

1. **Designed for what it is.** A small change to a page follows that page: it uses what the page already uses. A
   redesign, a new page pattern or a new visual treatment starts from references (SR1), may use anything on the shelf
   (SR3), and is put to the owner in its pull request. No look is required and none is forbidden.
2. **Tokens.** Colours and radii come from the `--site-*` utilities (`bg-site-bg`, `text-site-text-muted`,
   `border-site-border`, `rounded-site`, `rounded-site-sm`) or from a scoped variable group the design defines and binds
   in `@theme inline`. No raw palette colour or hardcoded radius in a class string, so every theme reaches the page.
3. **Primitives, not copies.** `components/ui/` first: Button, IconButton, Input, Select, Tabs, Switch, Slider, Dialog,
   EmptyState, Skeleton, `useConfirm`, sonner toasts, lucide icons. A hand-rolled tab strip is a bug even without
   `role="tablist"`. **Hand-rolled controls are not allowed on the site tier** (owner, 2026-12-02): no raw `<button>`,
   `<input>`, `<select>` or `<textarea>` (use `Button`, `IconButton`, `FeedAction`, `ListRow`, `MenuItem`, `Input`,
   `Checkbox`, `Radio`, `Select`, `Textarea`), and no hand-written `bg-site-surface border rounded-site` box, outside
   `components/ui/`. `ui-handrolled-ratchet.test.ts` fails a new one; existing ones sit in
   `lib/__tests__/ui-handrolled-baseline.json`, which only shrinks. If no primitive can do the job, extend the primitive
   or add one: a design that wants panels builds the panel once in `components/ui/`. For a true exception put
   `ui-handrolled-ok: <reason>` on or just above the element. A ghost text button sits flush with no box padding at rest
   and is underlined at rest; never clip its parent's `overflow` or add `-ms-*` / `-ml-*` bleed hacks (section 5).
4. **Type.** Body copy, controls and data are set in the seven `t-*` classes (`t-title`, `t-heading`, `t-body`,
   `t-post`, `t-prose`, `t-label`, `t-meta`). `PageLayout` supplies the page's `t-title`. Display type is the design's:
   another face, weight, tracking or case is allowed. A new size is a step added to the scale, not `text-[13px]`.
5. **Logical properties** (`ps-*`, `ms-*`, `border-s`, `inset-inline-start`), so the page mirrors in `ar` and `ur`.
6. **Motion has a still path.** Under `prefers-reduced-motion` and the Globe motion setting Still the page is still and
   loses nothing. A loop stops when the tab is hidden, when it is off screen and when nothing is moving. Durations and
   curves are tokens from `lib/motion.ts` (add one if none fits); no `transition-all`. Content that replaces a loading
   state fades in (section 7).
7. **Accessible.** Every text pair 4.5:1 and every control boundary 3:1, in every theme the page appears in; state is
   never colour alone; touch targets 44px; the focus ring is the global one and is not suppressed; the keyboard reaches
   everything the pointer does (section 8).
8. **Every string through `t()`** with a new key when the wording changes (section 9).
9. **Its cost is stated.** A feature that adds motion, WebGL, a face, pictures or a dependency says in its pull request
   what it adds in bytes and frame time, and the budgets still pass ([`design-sources.md`](./design-sources.md) section
   3).
10. **Sourced (SR1 to SR7, [`design-sources.md`](./design-sources.md)).** A redesign, a new pattern, a new visual
    treatment or a new full-screen screen names at least three references and what it took from each; nothing captured
    from another site is in the diff; every new asset, the project's own and machine-made work included, has a row in
    the record beside it, under a licence that is `ship` or `credit` on the shelf (for a `per item` source, on the
    item's own page), or one the owner agreed to. A change that follows its page and adds no asset has nothing to do
    here.
11. **`pnpm check:consistency` is green**, and you have looked at the page. A green gate means you did not regress an
    enforced rule; it does not mean the page looks right.

## 1. Tokens

`--site-*` names are the theme contract; the Day and Night values are in [`design.md`](../design.md) section 2 and
pinned, with their contrast pairs, by `lib/__tests__/site-tokens.test.ts`. They live in `app/globals/tokens-themes.css`.
A design adds tokens under new names when it needs them. Tokens deleted on 2026-11-11 (`--site-glass-*`,
`--site-jelly-*`, `--site-arc-*`, `--site-shadow*`, `--site-surface-opaque`, `--site-border-bright`, `--site-text-dim`,
`--site-accent-dim`) are defined nowhere, and `deleted-tokens.test.ts` fails a reader of one.

## 2. Themes

Day is `:root` and `.style-default`, Night is `.style-graphite`; the stored ids are historical and unchanged
(`stores/themeStore.ts`). Bought themes sit in the same picker (Settings, Look), each light or dark by its own
background, and are derived and safety-checked in `lib/themes/`. The pre-paint script stamps the class before first
paint (`lib/prepaint`), so there is no flash.

## 3. Type

`app/styles/steel-type.css` carries the seven classes. The shared faces are DM Sans and DM Mono; a reader may choose
others (`lib/appearance/fonts.ts`). `--site-font-display` is the body stack today because no page has a display face
yet. A design that brings one self-hosts it with its licence text and loads it so text is readable before the face
arrives.

## 4. Surfaces

Roles live in `app/styles/steel-surfaces.css`:

| Class                           | What it is                                                                                                                                                                                                |
| ------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `surface-overlay`               | Menus, dialogs, popovers, toasts: `--site-surface`, 1px border, 8px radius, the overlay shadow. Floating UI that is positioned, stacked and edge-anchored must carry it (gate, rule 7)                    |
| `surface-field`                 | A control's surface: `--site-surface` fill, 1px border, control radius                                                                                                                                    |
| `surface-chrome`                | A bar: `--site-bg` with a 1px rule on its inner edge                                                                                                                                                      |
| `surface-press`                 | A pressable host: position and the hover transition only                                                                                                                                                  |
| `surface-card`, `surface-panel` | Draw nothing on a `_site` page (no background, no border). They belong to full-screen games and apps, where `components/shared/app-theme.css` draws them. A site design that wants a panel builds its own |

They are in `@layer components`, so a Tailwind utility on the same element wins. The shared roles carry no
`backdrop-filter` (`stacking-consistency.test.ts`): a blur on a class used this widely costs a backdrop sample per
surface per frame and traps fixed descendants. A design that wants a blurred surface gives it a class of its own.

## 5. Controls and the spine

The controls are the components in `components/ui/`; their source is their specification. Three contracts are held by
gates:

- **Ghost text buttons** (`ghost-buttons.test.ts`, built to K3). Underlined at rest, zero layout padding (`padding: 0`,
  `block-size: auto`), so the label sits flush horizontally and vertically with copy and container edges. `::before`
  draws the overhanging hover and press fill (`--site-bg-subtle`, 8px inline / 6px block; 6px / 4px on `xs`) and the
  focus ring, and `::after` supplies the 44px coarse-pointer touch target (`app/styles/steel-surfaces.css`,
  `app/globals/base-interaction.css`). `data-affordance="none"` opts out of the underline inside a frame that already
  shows the control. A word-only `.feed-action` adds `feed-action--text`.
- **Icon buttons** (built to K8). Utility actions in toolbars, headers and rows with an unmistakable glyph use
  `IconButton`, which requires a `label` and shows a tooltip. An icon-only ghost `Button` on a text size fails the gate.
- **Tabs** (`design-consistency.test.ts`). One tab-strip grammar: `Tabs` from `components/ui/tabs.tsx`.

The spine is `components/ui/spine.tsx` (`Spine`, `SpineItem`, `SpineStation`) and `spine.css`: pure CSS, a dot per
discrete item, a hollow dot per section heading, dotless items for prose and forms.

## 6. The shell

`components/shell/SiteShell.tsx` mounts every `_site` page: a 176px column of the sections and the docked globe at the
window's left edge on desktop, the page running the rest of the width, the docked globe alone on a phone, an optional
320px margin (`NoMargin` opts a page out). Top-level routes (games, login, legal) are full-screen and outside it.
`PageLayout` supplies the title block, the optional back link and breadcrumbs, and the content column; `PageFrame`
supplies the column for a page whose content already names itself.

## 7. Motion

Motion is a design's to choose. What it owes:

- **A still path.** `prefers-reduced-motion: reduce` and "Globe motion: Still" (`html[data-jelly-motion='still']`,
  `motionStill()` in `lib/appearance/prefs.ts`) leave the page still and complete. `testing/e2e/site-rest.mjs` checks,
  on `/`, `/terms` and `/settings` under reduced motion, that no animation frame is requested at rest.
- **Loops that stop.** A `requestAnimationFrame` loop has a stop condition and its file is on the reviewed list
  (`raf-loop-allowlist.test.ts`): a loop that answers input stops when the response ends, and one that moves by itself
  stops when the tab is hidden or unfocused, when it is off screen, and under Still or reduced motion. A new
  `@keyframes` is added to the register in `keyframes-sanctioned.test.ts` with its reason. The shared page backdrop
  stays static (`static-backdrop.test.ts`: one perpetual full-viewport layer cost a whole CPU core at rest when it was
  measured).
- **Tokens.** `lib/motion.ts` carries the shared durations, curves and springs; a component names one
  (`local/no-inline-motion`), and a design that needs another adds it there. The shipped controls use 90 ms for hover
  and press fills, 140 ms for the tab underline and the toggle, 160 ms opacity for overlays, 280 ms for chrome
  activation and 360 ms for the globe. These are the kit's values, not a cap.
- **Arrival.** Content that arrives after the view has painted fades in over 160 ms, opacity only (owner, 2026-11-14):
  `useArrival`, `ArrivalSuspense`, `useArrivingKeys` in `components/ui/arrive.tsx`, held by `arrival-coverage.test.ts`.
  The loading state holds the content's shape so nothing shifts.
- **Hover.** A hover effect written in the source ships as written; no build step rewrites it. Until 2026-12-07 the
  PostCSS plugin `lib/hover-css.ts` stripped a host's own `:hover` transform and any `:hover` shadow or filter from the
  built CSS on every tier, full-screen games and apps included. The owner chose to remove it and split what it had been
  hiding by tier. On `_site` pages the hidden effects were deleted from the source, so those pages look as they did: the
  shared controls still answer hover with a fill, and the library book lifts without a deeper shadow under the pointer.
  On the full-screen games, apps and bespoke pages the effects their own designs wrote are live again (button
  brightening in RMHBox and Versecraft, card lifts, the hover glows in the page stylesheets). A hover effect runs only
  while the pointer is on the control, so a page at rest is as still as before under `prefers-reduced-motion` and the
  Still setting.

## 8. Accessibility

- Every text pair meets 4.5:1 and every control boundary 3:1, in Day, Night and every theme the page appears in.
- State is never colour alone: active tabs have the underline, "on" actions change weight or glyph, unread rows have the
  dot and the weight. The colour-vision modes retint success and danger, so pair colour with a glyph or a label.
- Touch targets are 44 by 44px even where the visible control is smaller (the `.hit-slop` overlay and the ghost button's
  `::after` supply it).
- The skip link is the first focusable element.
- The focus ring is `outline: 2px solid var(--site-text); outline-offset: 2px` on every focusable element. On a text
  field the ring sits on the field's border (`outline-offset: -1px`); a text field with no box (the home composer, the
  reply field) shows no ring, and its caret is the focus mark.
- A new control or interaction is checked against the ARIA Authoring Practices Guide: keyboard reach, a visible focus
  ring and a name.
- Test Day and Night, 390px and 1280px, and once in `ar`.

## 9. Strings

Every string through `t("key", { defaultValue })`. English is authoritative. `defaultValue` is used only when a key is
missing, so a change of wording is a NEW key. Do not put a `{/* ... */}` comment immediately before a `t()` call: the
extractor skips it. A new namespace goes in `NAMESPACES` in `lib/i18n/config.ts`.

## 10. The full-screen tiers

Games and the `--app-*` apps keep their own look. `components/shared/app-theme.css` is the app tier's token contract and
the adapter that draws `surface-*` roles as app panels; `components/shared/AppShell.tsx` mounts it.

## 11. What the pages ship today

Not rules: a description of the current look, so an edit to a shipped page can follow it. Each was the owner's request
and each has its own document.

- **Editions (owner, 2026-12-05 and 2026-12-06; `components/shell/editions.css`).** Every site page takes a layout after
  shopify.com/editions (fall 2026), in RMH's own words and pictures: one bar across the top (`EditionsBar`, 50px, 60px
  below 1024px; it scrolls away on iOS), and from 1024px the sections as a mono index at the left edge with a dot each.
  The primary button is a pill in the ink; other buttons and a post's actions are quiet pills. A profile's head, a
  community's header and a profile's activity are panels: the theme's ink at 6% mixed over its ground (opaque), a
  hairline border, square corners. Every colour is mixed from the active theme's `--site-*` tokens (`--ed-*`,
  `color-mix`), so every theme applies and the sheet writes no hex. Post body is 17/26 at 400 in the ink; meta is in the
  muted token.
- **The flyover and the 3D world were removed on 2026-12-08, at the owner's request.** The flyover was the sky canvas,
  the scroll-driven floor and the section gates behind the feed; the world was the three.js sheet `~` once opened. The
  feed and its rows (`HomeFeed`, `VirtualPostList`, `FeedRow`, `RMHarkCard`) are plain rows on the spine for now: their
  panels were keyed on the flyover's markers and went with them. The feed's new look is coming, and until it lands
  nothing here describes it. `~` opens Explore's modal ([`explore-modal.md`](./explore-modal.md)).
- **Explore** (`docs/superpowers/specs/2026-12-05-explore-edition-and-feed-world-design.md`). The edition's hero, a
  numbered index and the site's web on a navy panel. The web's five `oklch()` colours (`--xw-*`, defined once in
  `components/explore/explore-index.css`) are a scoped variable group that does not follow the theme.
- **MJify** (`docs/superpowers/specs/2026-12-06-mjify-design.md`, `features/mjify/`). After 10 s without input (the page
  is prepared from 8 s) the centre of the screen morphs; any input reverses it within 700 ms. It does not run under
  Still or reduced motion, Data Saver, low-end hardware or an automated browser.
- **The spine, the globe and the chrome thumbs** (section 5; `lib/globe/`, `lib/chrome/`).

## 12. The full-screen viewport contract

`lib/__tests__/game-viewport-consistency.test.ts` scans every game and app directory: a scrolling flex or grid container
that centres on the block axis needs the `-safe` variant; `aspect-ratio` beside a `max-width`/`max-height` clamp defeats
the ratio; a `100vh` height needs a `dvh` or `svh` line after it. Safe-area insets on edge-pinned chrome, DPR clamping
on full-screen canvases and no per-frame canvas reallocation are manual rules.

## 13. What is enforced automatically

`pnpm check:consistency` (`scripts/check-consistency.sh`) runs on every commit through `.githooks/pre-commit` and, in
agent sessions, `.claude/hooks/commit-gate.sh`. It previews these rules against the added lines of the diff, then runs
the gates below, which are the authority. Every gate here holds something owed to the reader or keeps the shared kit in
one piece. None holds a page to a look.

- **`lib/__tests__/design-consistency.test.ts`**, rules 1 to 4 and 7: one tab-strip grammar (`role="tablist"` only in
  `components/ui/tabs.tsx` and a short, justified allowlist; no `aria-selected` element that also carries a `border-b`
  or `underline` marker; no inline tab `layoutId`; no accent-underline bar shape), and rule 7, no floating surface below
  `surface-overlay` (an element that is positioned, stacked and edge-anchored and carries `surface-card`,
  `surface-panel`, `surface-chrome` or `bg-site-surface`). New tab strips get no allowlist entry. It also holds the
  token contract in stylesheets (no new raw hex or hardcoded radius), one easing source in CSS, and the shared page
  frame on `_site` routes.
- **Lint, rules 5, 6, 8 and 9** (scope in `eslint-local-rules/design-scope.js`, read by `eslint.config.mjs`, the vitest
  gates and `check-consistency.sh`):

  | Rule                                                                                                                                      | Lint rule                       | Scope      |
  | ----------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------- | ---------- |
  | 5, colours from tokens or a scoped variable group: no palette family, `white`, `black` or colour literal in a class                       | `local/no-raw-palette-color`    | site tier  |
  | 6, radii from tokens: `rounded-site`, `rounded-site-sm`, `rounded-full`, `rounded-none` or `rounded-[var(--token)]`                       | `local/no-hardcoded-radius`     | site tier  |
  | 8, no `transition-all`                                                                                                                    | `local/no-transition-all`       | whole tree |
  | 9, no `tailwindcss-animate` class (`animate-in`, `fade-in-0`, `zoom-in-95`, ...): the plugin is not installed, so they compile to nothing | `local/no-dead-animate-classes` | whole tree |

  Also `local/no-arbitrary-type-size` (a size is a step on the scale) and `local/no-inline-motion` (durations and curves
  are tokens) on the site tier.

- **`site-tokens.test.ts`** (the token values in `design.md` section 2, the contrast pairs, the type classes),
  **`deleted-tokens.test.ts`** (no deleted token anywhere; the lint baseline stays honest), **`page-gutter.test.ts`**
  (no padded, invisible wrapper under the page frame) and **`ghost-buttons.test.ts`** (the ghost text button's CSS
  contract, no `-ms-*`/`-ml-*` bleed hacks on ghost buttons, no icon-only ghost buttons on a text size).
- **`ui-handrolled-ratchet.test.ts`**: no raw button, field or hand-written boxed surface on the site tier outside
  `components/ui/`; a per-file baseline that only shrinks, and a reasoned `ui-handrolled-ok:` escape.
- **`stacking-consistency.test.ts`**: nothing `position: fixed` inside a surface role that could carry a transform
  (portal it), and no `backdrop-filter` on a shared role.
- **`ios-edge-contract.test.ts`**: no `theme-color` on iOS, no full-viewport fixed decoration, and a ratchet against any
  new layer pinned flush to the top or bottom edge. `pnpm audit:pages` finds the rest in a real browser.
- **Motion and cost**: `raf-loop-allowlist.test.ts` (every frame loop is reviewed and has a stop condition),
  `keyframes-sanctioned.test.ts` (every `@keyframes` is registered with a reason), `static-backdrop.test.ts`,
  `arrival-coverage.test.ts`, `filter-cost-budget.test.ts`, `performance-guardrails.test.ts`,
  `image-manifest-entry-cost.test.ts`, and in CI the bundle budget and `testing/e2e/site-rest.mjs` (the still path).
- **`game-viewport-consistency.test.ts`**, **`appearance-contrast.test.ts`**, **`color-vision-a11y.test.ts`**,
  **`theme-tokens.test.ts`**, **`responsive-layout-contract.test.ts`**, **`i18n-catalogs.test.ts`** and
  **`i18n-config.test.ts`**: the viewport contract, accent contrast, the colour-vision modes, the user-theme contract,
  the masthead staying inside narrow viewports, and catalog integrity.
- **`design-sources.test.ts`** (SR4, SR5): every row of the shelf in [`design-sources.md`](./design-sources.md) has a
  link, a licence and one of the five uses, and a row is marked `ship` or `credit` only when its licence is one the test
  knows to be permissive and names no restriction; a new asset folder under `public/` has a tracked provenance record
  (`asset-provenance-baseline.json` lists the folders that had none on 2026-12-06, with their file counts: it only
  shrinks, and a listed folder that gains files needs a record). It checks that a record exists, not that it is complete
  or true.
- **`doc-pointers.test.ts`**: every path a gate prints exists.

Allowlists and ratchets only shrink. A finding is fixed, not listed.

### Removed on 2026-12-06

The owner retired Steel's style rules, and these went with them. No replacement holds a page to the rule each enforced.

| Rule retired                                                          | What enforced it, and what happened                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| --------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| R1 flat first, R2 chrome in three places, B2 no filter                | The flat half of `steel-flat.test.ts` and its baseline: removed (the file is now `deleted-tokens.test.ts`). The "no debossed surfaces" check in `design-consistency.test.ts`: removed. The gradient, blur and shadow preview in the commit gate: removed                                                                                                                                                                                                                                                    |
| R3 rules before boxes                                                 | The bordered-group-box, `surface-card` / `surface-panel` and `ui/card` checks in `steel-rules.test.ts`, and its 1px-rule check: removed (the file is now `page-gutter.test.ts` and keeps the gutter check)                                                                                                                                                                                                                                                                                                  |
| R4 one ink primary per view                                           | No gate; the review line in the commit gate: removed                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| R5 nothing moves at rest, the 360 ms cap, M6 no hover lift or loop    | The hover plugin `lib/hover-css.ts`, its Vite wiring and its test: removed on 2026-12-07 (section 7). `site-infinite-animation.test.ts`: deleted. The framer gesture check and its debt list in `design-consistency.test.ts`: removed. The pointer-effect, perpetual-animation and gesture previews in the commit gate: removed. `steel-rest.mjs` is now `site-rest.mjs`: it keeps the no-frame-at-rest check, which runs under reduced motion, and no longer caps WebGL contexts at one or workers at none |
| Y1 weights to 600, Y2 no letterspaced capitals, the no-eyebrows rule  | The weight and uppercase check on the type sheet in `steel-tokens.test.ts` (now `site-tokens.test.ts`), the two eyebrow checks and the uppercase-heading check in `design-consistency.test.ts`, the kicker check in `site-fonts.test.ts`: removed                                                                                                                                                                                                                                                           |
| One typeface, no display face                                         | The display-token checks in `steel-tokens.test.ts` and `site-fonts.test.ts`: removed                                                                                                                                                                                                                                                                                                                                                                                                                        |
| The ten fixed recipes (plan section 10, X2), the open decisions (§18) | No gate; closed with the plan                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
