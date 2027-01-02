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
6. **Motion has a still path.** Under the Motion setting Still the page is still and loses nothing. A loop stops when
   the tab is hidden, when it is off screen and when nothing is moving. Durations and curves are tokens from
   `lib/motion.ts` (add one if none fits); no `transition-all`. Content that replaces a loading state fades in (section
   7).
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

`app/styles/steel-type.css` carries the seven classes. The shared faces are PP Neue Montreal and DM Mono; a reader may
choose others (`lib/appearance/fonts.ts`). `--site-font-display` is the body stack: the titles of the site's pages stay
in it ([sets](design/sets.md#what-makes-it-rmh-the-same-on-every-set)). A design that brings one self-hosts it with its
licence text and loads it so text is readable before the face arrives.

## 4. Surfaces

Roles live in `app/styles/steel-surfaces.css`:

| Class                           | What it is                                                                                                                                                                                                                                                    |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `surface-overlay`               | Menus, dialogs, popovers, toasts: a sheet on the card radius with `--site-depth-lift`; dark water for a menu, a listbox, a tooltip and a toast ([kit](design/kit.md)). Floating UI that is positioned, stacked and edge-anchored must carry it (gate, rule 7) |
| `surface-field`                 | A control's surface: a basin on the site tier: `--site-surface` with a waterline                                                                                                                                                                              |
| `surface-chrome`                | A bar: `--site-bg` with a 1px rule on its inner edge                                                                                                                                                                                                          |
| `surface-press`                 | A pressable host: position and the hover transition only                                                                                                                                                                                                      |
| `surface-card`, `surface-panel` | Draw nothing on a `_site` page (no background, no border). They belong to full-screen games and apps, where `components/shared/app-theme.css` draws them. A site design that wants a panel builds its own                                                     |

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
- **ChoiceGroup** (`components/ui/choice-group.tsx`, `choice-group.test.tsx`; added 2026-12-09 for RMH Calculator). A
  value sent with a request (an angle mode, a model), not a view: a `radiogroup` of kit Buttons with one tab stop,
  arrows and Home and End choose, equal options on a track with a 3:1 edge, the chosen option on a sliding inverse thumb
  with weight 600 and a check glyph, 44px under a coarse pointer (32px with a 44px hit area on a fine one), its hint
  joined by `aria-describedby`. Colours are `--choice-*` custom properties a scheme may set. A view switch stays on
  `Tabs`.
- **Keycap** (`components/ui/keycap.tsx`, `keycap.css`; added 2026-12-09 for RMH Calculator). One key of a keypad or
  on-screen keyboard: a kit button at least 44px each way with a 3:1 edge and a 2px skirt below it, in four tones
  (`membrane` quiet, `digit` the default, `op` inverse, `signal` accent), `span={2}` for a double-width key. Pressed
  (`:active`, `pressed` for a key the keyboard echoed, or `toggle` with `pressed` for a latch such as 2nd, which sets
  `aria-pressed`) changes the fill, and with motion on the cap sinks onto its skirt; under Still only the fill changes.
  Colours are `--keycap-*` custom properties a scheme may set. The grid, roving focus and names belong to the keypad
  that uses it.

The spine is `components/ui/spine.tsx` (`Spine`, `SpineItem`, `SpineStation`) and `spine.css`: pure CSS, a dot per
discrete item, a hollow dot per section heading, dotless items for prose and forms.

## 6. The shell

`components/shell/SiteShell.tsx` mounts every `_site` page: from 1024px the places on [the globe](design/navigation.md)
at the window's edge, the page column centred on the window, and an end track as wide as the sidebar, which from 1280px
holds the margin (`NoMargin` leaves it empty; the column does not move). Every page has the same column box at a given
width (section 11, "One frame"), except a page whose content earns the room, which may run on to the window's far edge
(`wide`, [sets](design/sets.md#what-makes-it-rmh-the-same-on-every-set)); on a phone a 56px bar (`ShellBar`) above the
page and the globe near the bottom edge. Top-level routes (games, apps, `/login`) are full-screen and outside it.
`PageLayout` supplies the title block, the optional back link and breadcrumbs, and the content column; `PageFrame`
supplies the column for a page whose content already names itself.

Most main pages are drawn by [Rust](web-rs.md), which has a shell of its own in `web-rs/crates/ui/src/shell/` and
`PageLayout` in `layout.rs`, on the same stylesheets. A change to the frame's markup is made in both;
`testing/integration/web-rs-parity.test.ts` compares them. What this document says of `components/` is the React side.

## 7. Motion

Motion is a design's to choose. What it owes:

- **A still path.** "Motion: Still" (`html[data-jelly-motion='still']`, `motionStill()` in `lib/appearance/prefs.ts`)
  leaves the page still and complete. `testing/e2e/site-rest.mjs` checks, on `/`, `/terms` and `/settings` under Still,
  that no animation frame is requested at rest.
- **Loops that stop.** A `requestAnimationFrame` loop has a stop condition and its file is on the reviewed list
  (`raf-loop-allowlist.test.ts`): a loop that answers input stops when the response ends, and one that moves by itself
  stops when the tab is hidden or unfocused, when it is off screen, and under Still. A new `@keyframes` is added to the
  register in `keyframes-sanctioned.test.ts` with its reason. The shared page backdrop stays static
  (`static-backdrop.test.ts`: one perpetual full-viewport layer cost a whole CPU core at rest when it was measured).
- **Tokens.** `lib/motion.ts` carries the shared durations, curves and springs; a component names one
  (`local/no-inline-motion`), and a design that needs another adds it there. The shipped controls use 90 ms for hover
  and press fills, 140 ms for the toggle, 240 ms on the M4 ease-out for a tab strip's gliding marker, 160 ms opacity for
  overlays, and 280 ms for a control's own answer. These are the kit's values, not a cap. Under Still a dialog, its
  scrim, a sheet and a menu appear and go at once (`app/globals/page-motion.css`).
- **Page changes.** Between two pages drawn by Rust it is
  [the passage](design/epoch.md#the-passage-from-one-page-to-the-next), and the document stays
  ([page moves](web-rs.md#page-moves)). From a page drawn by React it is a view transition that swings the column round
  the globe (`lib/orbit-transition.ts`, `lib/orbit-turn.ts`). Neither runs under Still.
- **Tab strips glide.** A tab strip's marker travels from the old tab to the new one (M8, `DURATION.glide`,
  `EASE.glide`: 240 ms, `cubic-bezier(.2, 0, 0, 1)`), and the labels' ink moves with it. `Tabs` has one indicator per
  strip (`components/ui/tab-glide.ts`): the droplet in `.site-shell`, the 2px ink rule elsewhere, in tablist and link
  mode, LTR and RTL, riding the strip's own scroll. It moves by transform alone, in three slices so a droplet's round
  ends never squash. A route strip that remounts with its page starts from where its predecessor's marker was. At rest,
  under Still and with no script the active tab draws its own marker, so the server markup needs no measurement; the
  indicator is shown only while it moves and hands back without a visible change. The marker sets off at the press, not
  after the selection commits: the press measures the picked tab and starts the glide, a tablist hands the change to its
  caller after the next paint (so the compositor already owns the animation while a heavy panel renders), and the glide
  is held until the commit is measured, then retargeted from where it is if the tab moved. A glide that is already
  running is never stopped by a commit; a second pick retargets it from its current point, on the same clock. The label
  goes with the marker: a glide that leads the selection marks its tab `data-tab-led`, and while it runs that tab takes
  the active ink and the still-selected tab the muted one, in the glide's first frame and with no colour transition (a
  colour transition is main-thread work, and the commit that follows the press held it at its first frame, so the label
  landed a commit after the marker). A strip that is not `Tabs` (a game's own, `FilterChips`) uses `useTabGlide` and
  `GlideIndicator` from `components/ui/use-tab-glide.tsx` with its own line or droplet. The app tier's raised thumb
  glides the same way (the active tab draws it at rest; the indicator is drawn from the same `--tab-thumb-*` material
  and corner), with no framer-motion. A strip wider than its column brings a focused tab into view at once for the
  keyboard, but not for a press: the press focuses the tab before its release, and scrolling a part-hidden edge tab out
  from under the pointer lost the pick, so the pick's own smooth reveal brings it in after the click lands.
- **Arrival** (in React). Content that arrives after the view has painted fades in over 160 ms, opacity only (owner,
  2026-11-14): `useArrival`, `ArrivalSuspense`, `useArrivingKeys` in `components/ui/arrive.tsx`, held by
  `arrival-coverage.test.ts`. The loading state holds the content's shape so nothing shifts. A page arriving (a move to
  another place, or the router's pending page giving way) takes ONE fade on its content column (`markRouteArrival`,
  `route-arrive`): it starts at 40% so the frame that swaps the old page out is never blank, and the inner `arrive`
  fades and the swap reveal stand down for that commit so two opacity fades never multiply. A block that mounts late
  (the library's reading strip) holds its space from the first paint with a reserve of its own shape; where its size
  varies (the margin's sections) the server draws the reserve at its largest and a pre-paint step cuts it to the rows
  this device last saw (`lib/prepaint/margin-lists.ts`), so nothing under it moves when it lands. A block that may turn
  out empty reserves only what this device last saw (the library's Continue reading row draws its covers' placeholders
  only for a member it has seen with books, and otherwise arrives with its own fade; /daily's Connections lists draw the
  rows they last had, `components/party/connections-shape.ts`), so a placeholder never gives way to nothing and pulls
  the page up. What was on screen through the load (a column's title, its tab strip) stays put: only what replaced the
  skeleton fades. A section whose pages each draw their own title and route strip gives each route a pending view with
  that title and the real strip and rows only under them (the study section, `components/feed/StudyPending.tsx`), and a
  section whose layout route draws them gives its child routes rows only (`/create`, `HeldBodyPending`); the router's
  default pending view replaced the whole column after 400 ms and undid the strip's glide. The page that replaces such a
  view arrives `held` (`markRouteArrival('held')`): `.page-heading` and anything marked `data-route-held` (a
  `PageTabs held` strip) keep full strength, and the rest of the column takes the one fade. A placeholder that only
  gives way to another placeholder of the same shape (the reading strip's reserve, then the challenge's own skeleton
  while its goal loads) takes no fade (`<ArrivalSuspense wrap={false}>`): its static heading and links land solid (a
  fade from nothing there blanks them for the long frame that mounts the block), and the goal alone fades, once, when it
  lands. Under Still nothing fades: `markRouteArrival` stamps nothing, and the `arrive` fades and the image reveal are
  off (`html[data-jelly-motion='still']`).
- **Page wipes.** A bespoke site's page wipe (RMH Cars' coach doors) runs in two halves: the doors close when the URL
  moves, stay shut until the new page has committed and painted (the router's resolved location, then two frames), and
  only then open. One keyframe for the whole wipe runs on the compositor ahead of a busy route commit and opens on the
  old page. None under Still or reduced motion.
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

A Rust page writes the same thing as `use_t("ns").s("key", "English")`. The extractor does not read Rust: a key that
only a Rust page has is added to `locales/en/<ns>.json` by hand, and its namespace to
`web-rs/crates/ui/namespaces.json`. `scripts/web-rs/__tests__/web-rs.test.ts` fails when the two texts differ.

## 10. The full-screen tiers

Games and the `--app-*` apps keep their own look. `components/shared/app-theme.css` is the app tier's token contract and
the adapter that draws `surface-*` roles as app panels; `components/shared/AppShell.tsx` mounts it.

RMH Study, RMH Type, RMH Box and RMH Tube share a second layer, the wash (`components/shared/app-wash.css`, owner's pick
of directions 01, 02, 05 and 08 on 2026-12-16): paper grain, two watercolour blooms behind the content, opaque paper
cards with a soft shadow in the app's own pigment, primary buttons as a pastel wash with deep ink and an ink line inside
a painted edge, body text at 500, and the `.wash-ul`, `.wash-ring` and `.wash-hl` pencil marks. An app opts in with
`appClassName="app-wash <app>-theme"` and sets its pigments as `--app-wash-*` tokens beside its palette; RMH Box adds a
pencil frame on cards. Day is each app's own paper (Study ink and sage, Type periwinkle and butter, Box apricot
sketchbook, Tube rose and lilac), and the default for all four (owner, 2026-12-16: lighter colours, readable faces);
Night is the night watercolour, a soft dusk in that app's pigments. Titles are Newsreader (Study, Type) or Fraunces
(Box, Tube). High contrast, forced colours and print drop the layer. Nothing in it paints per frame. The textures and
their record are in `public/textures/wash/`.

## 11. What the pages ship today

Not rules: a description of the current look, so an edit to a shipped page can follow it. Each was the owner's request
and each has its own document.

- **Sets (owner, 2026-12-29; [`design/sets.md`](design/sets.md)).** The main pages are being redrawn one at a time, each
  as a production of its own: "as bold as possible while still remaining utility (usability-first) and aesthetically
  pleasing and uniquely RMH". The frame, the reader's own text face, the shared controls and the headings' face stay;
  the ground, the scale and the layout are the page's. What is built is [listed there](design/sets.md#built); the pages
  still to do are in `lib/__tests__/epoch-pages.test.ts`, and look as described below.
- **Home (owner, 2026-12-29; `components/home/home-orbit.css`, `web-rs/crates/pages/people/src/home.rs`).** "RMH Studios
  Presents" alone at the top, in the site's heading face at 640 and as large as the column; then the updates; then the
  feed. Its letters and the space come out of one point and the page unrolls under them, once, on transform and opacity
  ([the birth](design/epoch.md#the-birth-rmh-studios-presents)). Under Still all of it is in place.
- **The site and each game or app are worlds of their own** (`lib/worlds.ts`). A move between two is a page load, so no
  frame shows one's page on the other's ground ([`fouc.md`](fouc.md)).

- **The water set (owner, 2026-12-29; [`design/kit.md`](design/kit.md), `components/ui/liquid.css`).** The shared
  controls in one liquid language: sheets that cling and bead, buttons that fill, a chosen tab that is a drop of dark
  water, menus and toasts of dark water, a switch that is a moon, page titles set as posters on the space. It replaced
  Orbit's plates (a hairline and a soft shadow round every container), its bar under the chosen tab, its measuring rule
  and its dotted, starred ground. Kept from Orbit: the warm page, the one signal orange, the 16px lede and
  `--ease-orbit`. Pictures from outside are credited on `/credits`.
- **The epoch (owner, 2026-12-30; [design/epoch.md](design/epoch.md), [design/navigation.md](design/navigation.md)).**
  Every page is one look at the same sphere of four dimensions and a page change is a turn of it; the navigation is that
  sphere from outside, a ball of plasma with a tree of lightning in it and a place at the end of every limb. It replaced
  a globe of clear glass (the same day), the dark planet with its drops, its moon and its night (2026-12-29), and the 25
  unrelated grounds of the pages. The planet had replaced Orbit's white stem, its bulb and the chrome globe, and with
  them the globe's crossing to the margin. The chrome material is gone from the site.
- **Colour follows the theme (owner, 2026-12-29; [`design.md`](../design.md) section 2).** Every page has a coloured
  ground, and the colour is one of the reader's theme (`--site-glow-1` to `-4`, or the accent), as are the large shapes
  on it and the globe's light. It replaced a fixed hue for each page, which looked the same in a bought theme.
- **Meniscus (owner, 2026-12-08; `components/ui/liquid.css`, `components/shell/site-shell.css`), its frame still
  current.** Its controls are the water set's now, and this and the two entries on Meniscus pages below say how the
  pages that React draws are laid out: the ones not redrawn yet, and what a Rust page
  [leaves to React](web-rs.md#what-react-still-draws). ONE FRAME for every page (owner, 2026-12-08: "make sure the
  content is always centered", "all the main pages have that same width"): three tracks with equal flanks, the end track
  as wide as the sidebar and the same gutter either side of the column, so the column is centred on the window and its
  edges are the same on every page. 1024 to 1279: `208 / column / 208` with 24px gutters and 16px from the window's
  edges, the column 520 to 640 (should a window leave under 520, the end track gives way first); from 1280:
  `232 / 640 / 232` with 40px gutters, centred, the margin in the end track; from 1600 the gutters are 56px. A
  `NoMargin` page keeps the same frame with the end track empty; only a `wide` page spreads over it. The margin's box
  reaches 16px past its track and pads it back, so rows' hover pools (10px) and focus rings (14px) stand whole inside
  its clip; a page's rail flows in it rather than scrolling in a box of its own. Wherever the margin is not displayed,
  the sidebar's brand row carries search and the account beside the mark (the studio's name gives them its room), so
  they cost the places no height. The places below the four sections are one list in three groups (play, trade, build),
  each opened by a gap. The margin's head never leaves the window: a search capsule (a glyph, the field and its "/"
  key), and the account. What scrolls under it blurs (6px) and pales, fading out over 52px below it. Under it the page's
  own section comes first, then Today (signed in), Trending, Popular posts, Who to follow, Communities and From the
  library. **A section is a 15px title at 650 and its rows, with air between it and the next** (`MarginSection`); the
  title is a link with a chevron where the section has a page of its own. A row is one line of 32px with its count at
  the inline end, or two lines and 48px for a post or a person; a section with nothing to show is not drawn. The
  sections ride with the page and hold once their foot is in view, so all of them can be reached; the footer links are
  always the last thing in the column and never stand higher than the window's foot. **The account's menu grows out of
  the avatar's circle and goes back into it as one shape** (`components/ui/grow-panel.ts`): the panel stands over the
  trigger with the same picture in the same place, its far edges run out (the width ahead of the height) and its near
  edges ease 8px past the circle for room. The picture and the rows never move: the rows only fade in. Pools are mixed
  over transparent, so a bought theme's glow runs through them. On a phone a 56px bar carries the mark, search, the
  inbox and the account, and one globe floats near the bottom edge; the cookie notice rides above it
  (`--globe-dish-clear`). The mark is the studio's flower cut heavy enough for 30px, as a mask in the ground's colour on
  an ink disc. A page head is a poster: the title as large as fits the column on one line, 34 to 112px at 700
  (`components/feed/feed/base.css`), with the description in the muted ink. A profile's head, a community's header and a
  profile's activity are pools. The control restyles are scoped to `.site-shell`, so the venture and service pages with
  their own schemes keep theirs.

  References (SR1)

  - kyh.io (Kaiyu Hsu, Awwwards nominee): took one object as the page's centre of gravity. Left the squircle tiles'
    exact shape and the dark tile itself.
  - pechschwarz (Awwwards nominee): took the pill-in-pill capsule (track as pool, thumb as droplet) and a Night that is
    deep and soft, never black. Left the poured satin background and the brand's type.
  - Content Software (Awwwards nominee): took the rounded sheet inset in its field with an even margin. Left its
    iridescent colour entirely.
  - Tirus (Awwwards nominee): took one tactile round object beside tight type and the brand row (round mark plus a 600
    wordmark). Left the clay material.
  - Siman Li (Awwwards nominee): took hairline-framed calm with small ambient facts. Left its layout and data widgets.
  - Internal studies Living, Ma and Gallery (the owner's direction rounds, 2026-12-07): took the concentric rings around
    the sphere (Living), the generous empty field (Ma) and the mat for a photograph in its pool (Gallery).

- **The flyover and the 3D world were removed on 2026-12-08, at the owner's request.** The flyover was the sky canvas,
  the scroll-driven floor and the section gates behind the feed; the world was the three.js sheet `~` once opened. The
  feed's rows lost their panels with it. `~` opens Explore's modal ([`explore-modal.md`](./explore-modal.md)).
- **The Meniscus feed (owner, 2026-12-08; `components/feed/feed.css`, `FeedRow`, `FeedRelease`, `CaughtUpDivider`).**
  The feed's head on Home is one muted live line, "Since your visit at 9:12 AM · 14 new posts", drawn only after
  hydration, only on the unfiltered For you tab and only when the reader has a previous visit with new posts since;
  there is no greeting. The visit is when the reader last left (`leftAt` in `lib/feed/caught-up.ts`, a v2 marker that
  reads the v1 key once), and the "seen through" boundary only moves forward. The tab capsule's droplet slides on the
  press spring (still under Still or reduced motion). The composer is a pearl sheet that shows every option at rest
  (owner, 2026-12-09): the avatar, the prompt "What are you making today?", the picture, GIF, poll, AI and three dots
  tools and a quiet Post pill. Focus and text change no layout; Post turns ink once there is text, so a viewport carries
  at most one ink pill: the lead release's ink "Play now" turns quiet while the composer holds text. On a phone the
  tools start under the avatar so the five and Post keep one line; under 380px the GIF and poll tools move into the
  three dots' menu. Signed out, the prompt is a link to sign in. A post is one link: a 40px avatar, the byline 4px above
  a 17/28 body (`dir="auto"`, `unicode-bidi: plaintext`, 34em), photographs at 20px, a link card that is the page's own
  picture or nothing (the host in the body face, never a mono URL), and the actions as 44px round pools ending in Share
  (the system share sheet, else copy the link) with the view count in the body face; posts are parted by a hairline
  inset to the text. The link is an empty stretch anchor (`lq-post__hit`) named by the byline and text, so hashtags and
  mentions in the text stay links of their own. A link card is the tidied page title with the page's picture as a 72px
  thumbnail at the inline end, or an arrow droplet. Arriving rows rise 10px on the spring (`lq-arrive`, staggered over
  the first six; a 120ms fade under Still or reduced motion), and every pressable pool scales to .97. The studio's
  releases are poured warm, `--lq-hearth`, while people's posts stay on the cool ground, in three densities: a lead pool
  with the banner and the app's squircle icon, a poster tile with the 2:3 cover, and a compact row; a notice and the
  question of the day share the hearth. Each release shows its catalog icon (`lib/catalog/icons.ts`) in a 4px hearth
  collar and a genre kicker; a run of two or more releases after the lead folds into one "From the studio" shelf, a
  sideways row of icon tiles that snaps and fades at the inline end. The question of the day is a cool pool with one
  pill and a hide action. The caught-up divider sits at the real previous-visit boundary as three ripple rings and a
  droplet with "You're caught up", the visit line again and an "Earlier posts" rule; the true end of the feed is one
  dashed ring. Skeleton rows are built from the post's own classes and show only while a page loads. Empty and error are
  a title, a line and one button. Under 1280px the trending tags become a sideways row of chips under the composer,
  faded at the inline end. A thread's or profile's card (`lq-card`) and a post page's focal post (`lq-focal`) take the
  same type. On a post page the time and the actions sit in one pool strip under the focal text, the reply composer is a
  pearl sheet whose Reply stays a quiet pill until there is text, and replies are parted by a hairline from 42px. The
  selected tab is a drop of dark water (docs/design/kit.md); tabs are 44px tall on every pointer.
- **Meniscus pages (owner, 2026-12-08; chunk 3).** A profile's head is one pool (20px in, 32px from 640px): a 112px face
  in a pearl moat (76px on a phone; initials when the person has no picture of their own; an equipped frame paints the
  moat), the name at 26.6px (33.2px from 1024px) and the handle with "Follows you" when it is true, then the bio, the
  facts (place, an accent website link, joined), one tabular line of counts, then Follow as the ink droplet and Message
  as a quiet pill (Edit profile on your own); on a phone the two pills share the row and the pool runs 8px wider. Every
  other action (call, office hours, compare, tip, gift, notify, add to list, copy link; analytics, customization,
  preview and share card on your own) is a named row in the one `…` menu on a bar above the pool, beside Back
  (`ProfileMoreMenu`, review c3, 2026-12-08: a row of unlabelled round glyphs was a guessing game). Posting activity
  sits inside the head's pool under a hairline, cells the ink, never the accent. The banner is inset 8px at 20px. The
  profile's tabs are a full-width capsule of equal segments at every width. A post page names its author in the margin
  (`AuthorRail`: face, name, bio, counts and a quiet Follow). Library, the store, the arcade and Predictions read in the
  one frame: they keep the margin and start and end where the feed does (owner, 2026-12-08), and their grids auto-fill
  to the column. Explore has no margin and runs across its track (owner, 2026-12-18, 2026-12-27), and the altimeter
  steps aside. **It has one list of views** (`explore-tabs.ts`: Overview, each hub, Everything): the tab strip, the
  map's hubs and every "See all" are links to the same `?tab=` addresses, so they cannot point at different things; the
  address is the state, the tabs and the search field are one box of one size and place on every view (owner,
  2026-12-28), a typed query stays with the view that can search it, and a view's own pill leads on to that hub's page.
  On the map only the marks (each with a 24px hit area) and the hubs' names take a pointer, never a node's 32px box, so
  Chromium's touch adjustment picks the mark nearest the finger; every node is also a full-size row in the index and the
  sections, the 44px path to it. Explore's page title shows; its sections head at 21.25/600, and no hub's name carries a
  count (owner, 2026-12-28). On the Overview each has a quiet "See all", and games and apps run as a sideways row of 4:5
  art tiles with Previous and Next pills on a fine pointer from 1024px; a hub's own view is a grid across the page. The
  web map is a pool whose `--xw-*` palette derives from the theme (pool, ink, accent). The store's eight kinds wrap from
  1024px as a row of pool chips, the chosen one the pearl droplet, rather than scroll half out of the column. Search is
  a 56px capsule; a hit is a title, a kind chip and a muted line. Notifications group by day (Today, Yesterday, then the
  weekday and date) under a plain toolbar (filter, Unread, a quiet "Mark all read"); each row is the actor's face with a
  20px glyph badge for the kind, and an unread row is a pool tint plus an accent dot and the words "Unread" for a screen
  reader; a run of unread rows joins into one pool parted by hairlines. Messages is one row: search, an Unread switch
  (folder tabs instead when the reader has folders) and a `…` for New chat, Mark all read, Away message and Manage
  folders. On a phone a conversation's head keeps the call button and folds pin, mute, group call and chat options into
  a `…`; the thread scrolls inside its column and never moves the page. A conversation's bubbles are 20px with a 6px
  tail at the speaker's corner, yours in ink and theirs in pool; the composer is a pearl sheet. Sections is two pool
  lists of 56px rows with a 20px glyph and hairlines; a tag page's title is a muted "#" and the tag.
- **Meniscus pages B (owner, 2026-12-08; chunk 4).** Settings reads in the one column like every page, and its list of
  settings pages (`SettingsNav`, grouped as the index groups them; the current page a pool droplet with `aria-current`)
  stands in the frame's end track: from 1280px it is the margin (a margin takeover, `SettingsMarginRail`, under the
  account; drawn by the server so nothing moves on hydration, and scrolled so the current page's row is in sight), and
  from 1024px to 1279px, where that track is empty, it is a sticky list there. The hub, which is that list, keeps the
  default margin; under 1024px the index page is the way in. Each settings group is a 15/600 title with a muted line
  over one pool of 56px rows parted by hairlines, the control at the row's inline end; fields and selects are 44px. The
  theme picker's cards are 20px with a hairline edge, and the chosen one has a 3.5px ink ring. The Editions numbering of
  stations ("01 Look" and its hairline) is gone. A `t-meta` line is the body face at 13.6/20; DM Mono is for code. An
  empty state is a ripple: a 64px ring round a 12px ink droplet over the title and a balanced line. A tag (`Badge`) is a
  12px pill on pool-2, and a status tag keeps its rim and glyph. Directory rows (communities, rings, packs) lead with a
  squircle tile on pool-2 holding the icon or the first letter; a community's head puts Join (the ink droplet until
  joined) and Members first, its announcements are one pool, and its composer is the feed's row composer. Lists, feeds,
  follows and history are rows on hairlines with 32px faces and 15/600 names; history names its kinds in words (Videos,
  Songs, Games, Reading, News). Quotes and the roadmap lost their mono counters and numbered gutter.
- **MJify** (`docs/superpowers/specs/2026-12-06-mjify-design.md`, `features/mjify/`). After 10 s without input (the page
  is prepared from 8 s) the centre of the screen morphs; any input reverses it within 700 ms. It does not run under
  Still or reduced motion, Data Saver, low-end hardware or an automated browser.
- **The spine** (section 5) and **the globe** ([design/navigation.md](design/navigation.md); `lib/planet/`).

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
- **Lint, rules 5, 6, 8 and 9** (oxlint; scope in `eslint-local-rules/design-scope.js`, read by the vitest gates,
  `check-consistency.sh` and `scripts/gen-oxlintrc.mjs`, which writes `.oxlintrc.json`):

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
- **`epoch-pages.test.ts`**: every page of the site is drawn by Rust in the epoch's layout or on the list of those that
  are not yet. The list only shrinks.
- **The Rust pages** (`cargo test` in `web-rs/`, `src/ground.rs`): each has a ground in a colour of the reader's theme,
  turned 30 degrees at most, in under 12,000 bytes, and no sheet sets words in `--site-surface`, which is glass there.
  In a browser `testing/e2e/rust-pages.mjs` measures text against the ground, in bought themes too.
- **`doc-pointers.test.ts`**: every path a gate prints exists.

Allowlists and ratchets only shrink. A finding is fixed, not listed.

### Removed on 2026-12-06

The owner retired Steel's style rules, and these went with them. No replacement holds a page to the rule each enforced.

| Rule retired                                                          | What enforced it, and what happened                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| --------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| R1 flat first, R2 chrome in three places, B2 no filter                | The flat half of `steel-flat.test.ts` and its baseline: removed (the file is now `deleted-tokens.test.ts`). The "no debossed surfaces" check in `design-consistency.test.ts`: removed. The gradient, blur and shadow preview in the commit gate: removed                                                                                                                                                                                                                                           |
| R3 rules before boxes                                                 | The bordered-group-box, `surface-card` / `surface-panel` and `ui/card` checks in `steel-rules.test.ts`, and its 1px-rule check: removed (the file is now `page-gutter.test.ts` and keeps the gutter check)                                                                                                                                                                                                                                                                                         |
| R4 one ink primary per view                                           | No gate; the review line in the commit gate: removed                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| R5 nothing moves at rest, the 360 ms cap, M6 no hover lift or loop    | The hover plugin `lib/hover-css.ts`, its Vite wiring and its test: removed on 2026-12-07 (section 7). `site-infinite-animation.test.ts`: deleted. The framer gesture check and its debt list in `design-consistency.test.ts`: removed. The pointer-effect, perpetual-animation and gesture previews in the commit gate: removed. `steel-rest.mjs` is now `site-rest.mjs`: it keeps the no-frame-at-rest check, which runs under Still, and no longer caps WebGL contexts at one or workers at none |
| Y1 weights to 600, Y2 no letterspaced capitals, the no-eyebrows rule  | The weight and uppercase check on the type sheet in `steel-tokens.test.ts` (now `site-tokens.test.ts`), the two eyebrow checks and the uppercase-heading check in `design-consistency.test.ts`, the kicker check in `site-fonts.test.ts`: removed                                                                                                                                                                                                                                                  |
| One typeface, no display face                                         | The display-token checks in `steel-tokens.test.ts` and `site-fonts.test.ts`: removed                                                                                                                                                                                                                                                                                                                                                                                                               |
| The ten fixed recipes (plan section 10, X2), the open decisions (§18) | No gate; closed with the plan                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
