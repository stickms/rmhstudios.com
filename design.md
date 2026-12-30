# RMH Studios design

> **Direction (owner, 2026-12-06).** "We've moved on from Steel": RMH Studios "is now a design forward company,
> implementing a variety of boundary pushing design features".

## Before you build, and before you commit

Before you design, brief or build anything a reader sees:

1. Read this file. At least sections 1 (what every page owes), 3 (type), 6 (words) and 8 (sources); for a full-screen
   app, section 9 says which sections bind it.
2. Name three references and what each gives, in the unit's `REFERENCES.md` (SR1, section 8).
3. Keep the unit to three font families and three widths at most (section 3).
4. A brief for another agent or person names the sections that apply, by number, and links this file. Builders read the
   file, not a summary of it.

Before you commit:

5. Run `pnpm check:consistency`. It holds the references file, the type caps and the words checks (section 5).
6. Look at Day and Night at 390px and 1280px, in Arabic, and with Motion set to Still.
7. State the cost of anything that paints every frame, and credit every new face, picture or asset beside it (SR4).

There is no house style. A page, a game or a feature is designed for what it is, from references, and is expected to do
things other sites do not. Two things hold across all of it:

1. **What every page owes the reader** (section 1). These are about the person using the page, not about how it looks,
   and gates hold them.
2. **Where design work starts** (section 8): [`docs/design-sources.md`](docs/design-sources.md), the shelf of references
   and asset libraries, and its rules SR1 to SR7.

The site's main pages (everything in the shared shell) also follow one direction: each is its own production on the same
lot, with its own colour, scale and mechanic, "as bold as possible while still remaining utility (usability-first) and
aesthetically pleasing and uniquely RMH" (owner, 2026-12-29). [`docs/design/sets.md`](docs/design/sets.md) says how that
is checked, what stays the same on all of them and which page is what.

Sections 2 to 4 describe the shared kit: the tokens, the type scale, the shell and the controls. The kit is how a theme,
a language and a screen reader reach every page. It is not a look, and a design may add to it.
[`docs/design-language.md`](docs/design-language.md) is the working reference: the definition of done, what the pages
ship today, and the gates.

Steel, the flat language of 2026-11-11, was retired on 2026-12-06. Its plan is kept as the record the shipped shell,
controls and spine were built to
([`docs/archive/2026/plans/2026-11-11-steel-design-implementation.md`](docs/archive/2026/plans/2026-11-11-steel-design-implementation.md)),
beside the languages before it
([`docs/archive/2026/plasmatic-jelly-design-language.md`](docs/archive/2026/plasmatic-jelly-design-language.md),
[`docs/archive/2026/plasmatic-jelly-system.md`](docs/archive/2026/plasmatic-jelly-system.md)). Nothing in the archive is
a rule.

## 1. What every page owes the reader

| Owed                      | What it means                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Readable**              | Every text pair holds 4.5:1 against what it sits on, and every control boundary 3:1, in every theme the page appears in. Text over a picture, a gradient or a canvas is measured at its worst point.                                                                                                                                                                                                                                                                                                                                                                                                                      |
| **Not colour alone**      | A state (on, unread, error, live) is never shown by colour alone: it has a glyph, a label, a weight or a position too. The colour-vision modes retint success and danger.                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| **Keyboard and reader**   | Everything a pointer can do, a keyboard can do. Every control has a name for a screen reader. The focus ring (`outline: 2px solid var(--site-text); outline-offset: 2px`) is visible on whatever it lands on and is never suppressed. The skip link stays the first focusable element.                                                                                                                                                                                                                                                                                                                                    |
| **Touch**                 | A touch target is 44 by 44px, even where the visible control is smaller. One exception, for a fine pointer only: rows in a dense list that touch one another (the desktop sidebar's places, 36px) may take their pitch as the target, which stays over WCAG 2.5.8's 24px; under `(pointer: coarse)` they are 44px. A second, for a map whose marks sit closer than 44px (Explore's web): each mark takes a 24px hit area and the node's own box takes no pointer, so the browser's touch adjustment picks the mark nearest the finger, and every mark is also a 44px row elsewhere on the page (WCAG 2.5.8's equivalent). |
| **A still path**          | Under the Motion setting Still (`motionStill()` in `lib/appearance/prefs.ts`) the page is still and complete: nothing is lost with the motion. A loop stops when the tab is hidden, when it is off screen and when nothing is moving.                                                                                                                                                                                                                                                                                                                                                                                     |
| **Every theme**           | Colours and radii come from tokens (section 2), so Day, Night, every bought theme and the colour-vision modes reach the page. A design that needs its own palette defines a scoped variable group and binds it in `@theme inline`; it does not type colours into class strings.                                                                                                                                                                                                                                                                                                                                           |
| **Every language**        | Every string goes through `t()` with a literal `defaultValue`, and a change of wording is a new key. Layout uses logical properties (`ps-*`, `ms-*`, `border-s`, `inset-inline-start`) so `ar` mirrors.                                                                                                                                                                                                                                                                                                                                                                                                                   |
| **A cost that is stated** | What a feature adds in bytes, frame time and long tasks is measured and written in its pull request, and the budgets hold (`scripts/check-bundle-budget.ts`, `performance-guardrails.test.ts`, `filter-cost-budget.test.ts`). WebGL and canvas have a fallback for no context and for a weak device (`lib/low-end.ts`).                                                                                                                                                                                                                                                                                                   |
| **The shared controls**   | A button, a field, a tab strip, a dialog, a menu and a toast come from `components/ui/`. A page does not hand-write a second copy; a design that needs a control the kit lacks adds it to the kit. A `_site` page sits in the shell and takes its frame from `PageLayout` or `PageFrame`.                                                                                                                                                                                                                                                                                                                                 |

Everything else is the design's to decide: colour, depth, material, type, layout and motion.

**Motion leads (owner, 2026-12-08).** The site should be "made off of well done interesting animations". Motion is a
primary material, not a finish. A redesign says how the page moves (how it arrives, how it answers the pointer, how it
changes with scroll, how one view becomes the next) as early as it says how the page looks. It takes timings and easings
from references measured with the Awwwards MCP's motion tools, and builds with the motion rows and servers in
[`docs/design-sources.md`](docs/design-sources.md). "Well done" is this section: the still path is whole, a loop stops
when nobody can see it, and the cost in frame time is measured and stated.

**Retired on 2026-12-06, with their gates.** A contributor who remembers these should know they no longer apply: flat
first (no gradient, blur, glow, translucency or shadow), chrome in three places only, rules before boxes (no card or
panel around a group), one ink primary per view, nothing moves at rest and every motion ends within 360 ms, weights of
400, 500 and 600 only, no letterspaced capitals or eyebrows, one typeface with no display face, and the ten fixed page
recipes.

**A page that has not been redesigned keeps its look.** A small edit follows the page it is on: it uses what that page
already uses. A new look arrives as a redesign, with references (SR1), and is put to the owner in its pull request.

## 2. Tokens

The `--site-*` names are the theme contract: `bg-site-bg`, `text-site-text-muted`, `border-site-border` and
`rounded-site` follow whatever theme the reader chose. Day is `:root` and `.style-default`, Night is `.style-graphite`.
The values live in `app/globals/tokens-themes.css` and are pinned, with the contrast pairs, by
`lib/__tests__/site-tokens.test.ts`: change the value there and here together.

| Token                  | Day       | Night     | Use                                          |
| ---------------------- | --------- | --------- | -------------------------------------------- |
| `--site-bg`            | `#efeeea` | `#0a0c0f` | The page                                     |
| `--site-surface`       | `#ffffff` | `#111419` | Cards, controls and overlays                 |
| `--site-bg-subtle`     | `#e6e4df` | `#171b21` | Hover fill, picture placeholder              |
| `--site-surface-hover` | `#e6e4df` | `#171b21` | Same value, kept for existing utilities      |
| `--site-border`        | `#d9d6cf` | `#242930` | Rules and card borders                       |
| `--site-edge`          | `#7d8088` | `#626b76` | A control's outline, 3:1 on the page         |
| `--site-text`          | `#0f1012` | `#e9ecef` | Ink                                          |
| `--site-text-muted`    | `#5b5e64` | `#949ca7` | Secondary text, inactive tabs                |
| `--site-accent`        | `#b33507` | `#ff6b2c` | The signal: Orbit orange (owner, 2026-12-14) |
| `--site-accent-fg`     | `#ffffff` | `#0a0c0f` | Text on an accent fill                       |
| `--site-danger`        | `#c40016` | `#f2555a` | Errors, destructive actions                  |
| `--site-notify`        | `#ff5c7a` | `#ff5c7a` | Unread counts and dots, in every theme       |
| `--site-notify-fg`     | `#0b0d10` | `#0b0d10` | Text on a notify fill                        |
| `--site-success`       | `#136b32` | `#3fb26b` | Confirmation                                 |
| `--site-depth`         | soft      | deep      | A shadow under a thing that stands up        |
| `--site-depth-lift`    | lifted    | lifted    | Overlays and dialogs                         |
| `--site-radius`        | `10px`    | `10px`    | Controls, pictures                           |
| `--site-radius-sm`     | `6px`     | `6px`     | Tags, small chips                            |
| `--site-radius-field`  | `22px`    | `22px`    | Text fields                                  |
| `--site-radius-card`   | `28px`    | `28px`    | Cards, panels, a list's outer corners        |
| `--site-radius-pool`   | `28px`    | `28px`    | Pools, the hero, dialogs and sheets          |
| `--site-radius-pill`   | `999px`   | `999px`   | Buttons, capsules, chips, avatars            |

The shared controls ([docs/design/kit.md](docs/design/kit.md)) mix their fills from these tokens rather than adding
colours: `components/ui/liquid.css` defines `--lq-pool` (the ink at 3.5% over transparent in Day, 7% in Night, so a
bought theme's glow shows through), `--lq-pool-2` and `--lq-pool-3` for hover and press, `--lq-sheet`, `--lq-rule`, the
pearl rim `--lq-rim` (a 1px hairline of ink at 12%, 14% in Night, never fading to the bare surface, with a soft
highlight along its top), `--lq-media-radius` (the card radius), `--lq-squircle` (an app icon's corner as a share of its
side), the warm release pool `--lq-hearth` (the ground with 6% of `--site-warning` mixed in, 7% in Night) and the press
spring `--lq-spring`. The radii are written once, with Day, and Night inherits them; markup reads them as
`rounded-[var(--site-radius-pool)]` (`local/no-hardcoded-radius` accepts any token).

The current look is a warm pale page, sheets of still water with no box round them, dark water for what you touch, and
one signal orange ([the shared controls](docs/design/kit.md), [the navigation](docs/design/navigation.md); owner,
2026-12-29). The accent never carries state alone; it rides with weight, a shape or an icon. A design adds tokens when
it needs them: a shadow, a second accent, a larger radius, a palette of its own. It gives them new names. The old glass,
jelly, arc and shadow tokens and the opaque-surface, bright-border, dim-text and dim-accent tokens were deleted on
2026-11-11 and are defined nowhere, so `lib/__tests__/deleted-tokens.test.ts` fails a reader of one. Every text pair in
the table holds 4.5:1 in Day and Night. Do not introduce a lighter grey for text.

**Colour follows the theme** (owner, 2026-12-29). A theme has four colours besides its accent, `--site-glow-1` to `-4`:
gold, rose, sea and night blue in Day and Night, its three glows and its accent in a bought theme. A page's ground, the
large shapes on it and the light of the navigation are mixed from these. No page brings a hue of its own;
[the ground](docs/design/sets.md#the-ground) says how a page still looks like itself.

A user theme may carry its own colours as gradients: a glow wash behind a page that has no ground of its own and a sheen
on the primary (`--site-theme-wash`, `--site-accent-fill`, derived and safety-checked in `lib/themes/tokens.ts` and
`lib/themes/validate.ts`), and on a profile an equipped shop theme's gradient behind the header
(`--profile-theme-gradient`). A bought name colour or avatar frame in the shop catalogue is held to a subtle gradient by
the owner's 2026-11-19 decision for that catalogue: at most three colours, neighbours within 60° of hue, not animated
(`lib/shop/catalog.ts`, `lib/__tests__/cosmetic-gradients.test.ts`).

## 3. Type

On the site tier the shared faces are **PP Neue Montreal** (owner, 2026-12-14) and **DM Mono** for timestamps, counts
and small data (owner, 2026-11-23). A reader may choose their own main, reading and mono faces from the catalogue in
`lib/appearance/fonts.ts`; post and article text (`t-post`, `t-prose`) is set in `--site-font-reading`, which follows
the main face unless they split them. Seven classes carry the shared scale (`app/styles/steel-type.css`):

| Class       | Size / line    | Weight     | Tracking | Use                           |
| ----------- | -------------- | ---------- | -------- | ----------------------------- |
| `t-title`   | 28 / 1.1       | 600        | -0.025em | The page's name               |
| `t-heading` | 17 / 1.3       | 600        | -0.01em  | A section inside a page       |
| `t-body`    | 14 / 1.45      | 400        | 0        | Default text and controls     |
| `t-post`    | 15 / 1.5       | 400        | 0        | Post text                     |
| `t-prose`   | 16 / 1.6       | 400        | 0        | Long reading                  |
| `t-label`   | 13 / 1.3       | 600, muted | 0        | A group heading, a small head |
| `t-meta`    | 12 / 1.3, mono | 400, muted | 0        | Time, kind, handle metadata   |

In the shell `t-meta` is the body face at 13.6/20 (`components/ui/liquid.css`): there DM Mono is for code.

These are the defaults a site page gets, and what its body copy, controls and data are set in. A design may go past them
for display type: another face, any weight, any tracking, capitals. A new face is self-hosted with its licence text and
loaded so text is readable before it arrives (SR3). A new size is a step added to the scale, not a number typed into a
class (`local/no-arbitrary-type-size`). Body text keeps a readable measure and line height whatever the design. Links
inside running text are underlined, so a link is never marked by colour alone.

**A full-screen app may bring its own faces**, for body copy, controls and data too: RMH Capital sets everything in Mona
Sans, and Elections replaces the text face. What holds for every unit, site page or app:

- **Three families and three widths at most.** A unit (a feature, or a microsite with its own route) uses at most three
  font families (the first face each declaration names; fallbacks do not count) and at most three distinct widths
  (`font-stretch` values, or `wdth` in `font-variation-settings`). One variable family at a dozen widths reads as a
  dozen faces. A small-caps cut published as its own family (`Marcellus SC` beside `Marcellus`) is one design and counts
  once. `lib/__tests__/type-ratchet.test.ts` counts both; units over the cap today are listed in its baseline, and their
  counts may only go down.
- **Self-hosted, credited, readable before it arrives.** A new face is vendored with its licence text, gets a row in
  `app/fonts/CREDITS.md` (SR4) and loads with `font-display: swap` and a metric-matched fallback.
- **The reading rules.** A readable measure and line height, and underlined links in running text, whatever the face.

## 4. The shared kit

What exists for every page to build on. Using it is how a page gets theming, mirroring and accessibility without doing
the work again.

- **The shell.** Every `_site` page sits in `components/shell/SiteShell.tsx`: the globe with the places on it at the
  window's edge on desktop, a small one alone on a phone, an optional margin; `/sections` is the no-script list. On
  desktop every page has the same column, centred on the window between the sidebar and an end track of the same width
  (the margin's, empty under `NoMargin`). Only a page whose content earns the room (games, a map, a cabinet of messages)
  may run on to the window's far edge, with `wide`
  ([sets](docs/design/sets.md#what-makes-it-rmh-the-same-on-every-set)). `PageLayout` supplies the title block and the
  content column, `PageFrame` the column alone. A page adds no `px-*` wrapper under them: the frame already pads it
  (`lib/__tests__/page-gutter.test.ts`).
- **Controls** (`components/ui/`, drawn as [the water set](docs/design/kit.md)). Button (`default`, `primary`, `ghost`,
  `danger`), IconButton, Input, Select, Textarea, Tabs, Switch, Slider, Dialog, Sheet, Menu, EmptyState, Skeleton,
  `useConfirm`, toasts. A ghost text button has no box at rest, so its words sit flush with the copy around it; it is
  underlined at rest so it reads as a control, and its hover fill and focus ring overhang on `::before`. A toolbar,
  header or row action with a clear glyph (Refresh, Edit, Delete, Settings, Copy, Export) is an `IconButton` with a
  tooltip. A page drawn in Rust has the same controls from `web-rs/crates/ui/src/ui/` and `islands/`, on the same
  stylesheets: a change to a control's markup is made in both.
- **Dividers** (`components/ui/rules.tsx`). `Section`, `Columns`, `Cells`, `Notice`, `Definitions` and `.rule-row` set
  groups off with inset rules. They are one way to structure a page, and the way most shipped pages use. A design may
  use panels, cards or something else; a boxed surface is built once in `components/ui/` or in the feature's own
  stylesheet, not hand-written at each call site.
- **Surface roles** (`app/styles/steel-surfaces.css`). `surface-overlay` for floating UI (a menu, a dialog, a popover, a
  toast), `surface-field` for a control's fill, `surface-chrome` for a bar, `surface-press` for a pressable host.
- **The spine** (`components/ui/spine.tsx`). A vertical line with a dot per item and a hollow dot per section heading,
  used by the feed, threads, profiles, articles and settings.
- **The space and the globe** (`lib/planet/`, `components/shell/globe-nav.css`). Every page is one look at the same
  sphere of four dimensions, a page change is a turn of it ([the epoch](docs/design/epoch.md)), and the navigation is
  that sphere from outside: a ball of plasma whose lightning ends at the places' names
  ([how it works and what it owes](docs/design/navigation.md)).
- **Motion tokens** (`lib/motion.ts`). The shared durations and curves. A component names a token; a design that needs
  another adds one there. Content that arrives after the view has painted fades in (`components/ui/arrive.tsx`).
- **Full-screen tiers.** Games and the `--app-*` apps are outside the site shell and keep their own look
  (`components/shared/app-theme.css`).

## 5. What the code enforces

- `pnpm check:consistency` is the commit gate. Its executable gates are in `lib/__tests__/`: `site-tokens.test.ts` (the
  token values in section 2, the contrast pairs, the type classes), `deleted-tokens.test.ts` (no deleted token
  anywhere), `page-gutter.test.ts` (no second gutter under the page frame), `ghost-buttons.test.ts` (the ghost text
  button's contract, no icon-only ghost button on a text size), `ui-handrolled-ratchet.test.ts` (no hand-written control
  or boxed surface outside `components/ui/`), `design-consistency.test.ts` (one tab-strip grammar, floating UI on the
  overlay role, the token contract in stylesheets, the shared page frame), `appearance-contrast.test.ts`,
  `color-vision-a11y.test.ts`, `ios-edge-contract.test.ts`, `raf-loop-allowlist.test.ts` (every frame loop has a stop
  condition), `filter-cost-budget.test.ts`, `performance-guardrails.test.ts` and the i18n gates.
- Three gates hold the parts of this file that used to be remembered: `design-references.test.ts` (every unit has a
  `REFERENCES.md` naming three references, section 8), `type-ratchet.test.ts` (three families and three widths per unit,
  section 3) and `words-ratchet.test.ts` (the patterns section 6 bans, in the English catalogs). Each has a baseline of
  what was already there on 2026-12-08, and a baseline only shrinks.
- The lint rules `local/no-raw-palette-color` (colours come from tokens or a scoped variable group),
  `local/no-hardcoded-radius` (radii come from tokens), `local/no-arbitrary-type-size`, `local/no-inline-motion`,
  `local/no-transition-all` and `local/no-dead-animate-classes`. The files that still break the first two are in
  `PALETTE_BASELINE` in `eslint-local-rules/design-scope.js`.
- No build step rewrites a page's CSS for style. The hover plugin `lib/hover-css.ts`, which stripped `:hover`
  transforms, shadows and filters from the built CSS on every tier, was removed on 2026-12-07 (owner): a hover effect
  written in the source is the one that ships. `docs/design-language.md` section 7 says what that changed.
- `epoch-pages.test.ts` lists the pages of the site that still have the layout they had before
  [the epoch](docs/design/epoch.md). The list only shrinks. The tests in `web-rs/crates/ui/src/ground.rs` hold each Rust
  page's ground to a colour of the reader's theme and its words off the glass.
- No gate holds a page to a look. `docs/design-language.md` section 13 lists every gate and what was removed on
  2026-12-06.

## 6. Words

Say the specific thing in short sentences. Every string goes through `t()` with a new key when the wording changes.

**Checked by `words-ratchet.test.ts`** in `locales/en/`. A pattern's count per namespace may only go down:

- No em dashes. Use a full stop, a comma or brackets.
- No exclamation marks.
- No hype: seamless, powerful, unleash, supercharge, revolutionary, game-changing, effortless.
- No "not X but Y". Say what it is.
- No colon in the middle of a sentence. A colon introduces a list or a label, not the second half of a thought.
- No text that explains the interface ("click here", "the button below", "this page shows"). Name the thing instead.

**Checked by a reviewer:**

- No emoji in site chrome, and no invented numbers.
- No eyebrow over a heading that stands on its own. A line above a title earns its place with a fact the title lacks: a
  position ("Study 2 of 5"), a place, a state.
- A description says what the title cannot: a consequence, a limit, who can see it, a unit, a term most readers will not
  know. If it only restates the title or lists what is visible right below, leave it out. Descriptions are optional on
  every shared control, so an obvious row beside an explained one is fine.
- An error says what happened and what to do next.
- Budgets: a button is a verb or a verb and a noun, three words at most ("Post", "Write a post"). A heading is eight
  words at most, a label four, a toast or an empty state two short sentences, an error two sentences.

**Glossary.** The catalogs already settle these; keep them:

| Write        | Not                          | Why                                                            |
| ------------ | ---------------------------- | -------------------------------------------------------------- |
| Sign in, out | Log in, log out, login       | The catalogs say "Sign in" but for a few old "Log" strings     |
| Email        | E-mail                       | One spelling                                                   |
| Settings     | Preferences, options         | The page is called Settings                                    |
| Delete       | Remove, when it is destroyed | Delete destroys; Remove takes a thing out of a list or a place |

## 7. Link previews

Every page unfurls as itself, with **a title, a description and a picture that no other page has**. A link pasted into
Discord, iMessage or X is the first thing most people see of a page, so its preview is part of the page's design, not
metadata to fill in later. There is no list of exceptions.

- **Title.** The page's name, then the site or the app it belongs to: `Fares | RMH Cars`. Two pages about one thing say
  which page each is ("Altair updates and patch notes").
- **Description.** What this page holds, in one or two literal sentences of 30 to 200 characters, in the words of §6.
  Never the site's tagline, which is the home page's alone, and never another page's sentence: a game's page, its store
  page and its patch notes each say what is on them.
- **Picture.** Leave `image` out and the page gets a card drawn from its own title, description and first large picture
  (`/api/og/page/…`), in its app's own look where the app has a card design. A page about one thing with figures or
  content worth showing (a post, a profile, a school) names a card made for it, `ogCardPath(kind, id)`. A section's
  front page may have a card written for it in `lib/og/static-cards.ts`. Never point a page at a card another page uses.
- **One path.** `head()` goes through `buildMeta` (directly or through `definePage`, `gameRouteHead`, `appRouteHead`,
  `appHubHead`), which owns the whole `og:*` and `twitter:*` block. Never hand-roll those tags.
- **Private pages too.** A page outside the sitemap that opens without signing in (settings, drafts, the sign-in page)
  passes its description to `noindexHead(title, description)`; the rest is filled in from that.
- **One frame.** The renderers share one frame (`lib/og/chrome.server.tsx`), drawn as the site's Day edition: the warm
  field, one white sheet with a picture or the dark planet and its drops at the end, pills and the address below. A card
  type does not improvise its own; a redesign of the cards changes the shared frame.

Two tests hold this. `testing/integration/page-previews.test.ts` opens every page of the built site in CI and fails on a
title, description or picture that two pages share, one that is missing, or a card that does not draw.
`lib/__tests__/og-page-coverage.test.ts` fails sooner, on a route that writes its own tags or borrows another page's
card. The card system itself is documented in [`docs/open-graph.md`](docs/open-graph.md).

## 8. Sources

Design work starts from references and a shelf of assets, not a blank page.
[`docs/design-sources.md`](docs/design-sources.md) holds both: the Awwwards MCP for finding and measuring the best work
on the web, the reference galleries and open design systems, and the code, shader, icon, font, model, texture, sound and
picture libraries, each with its licence and what may be done with it. It also states the rules, SR1 to SR7:

- **Start from the shelf** (SR1). A redesign, a new page pattern, a new visual treatment or a new full-screen screen
  names at least three references and what it takes from each.
- **Look, do not copy** (SR2). Ideas and measurements leave a reference. Its markup, styles, script, pictures, fonts,
  copy, models and shaders do not.
- **Push the design** (SR3). The whole shelf (type, colour, motion, 3D, shaders, sound) is open to every page, not only
  to games. What a feature owes is to the reader: section 1 above.
- **Everything taken has a record, and its licence decides its use** (SR4, SR5). The record beside the asset
  (`CREDITS.md`, or the folder's existing record) names the source, author, licence and link, for the project's own and
  machine-made work too. A non-commercial, share-alike, custom or missing licence waits for the owner.
- **Motion has its own tools.** Section 2 of the guide lists the MCP servers that help with motion (component
  registries, current library documentation, performance traces), and section 4 has a table of animation libraries,
  animated icons and loaders.
- **Bring it in, and keep the shelf** (SR6, SR7). Assets are committed or published to the site's own asset channels and
  pass through its pipelines, never hot-linked; a new source joins the shelf in the same commit.

SR1 has a file. A unit's references live in `REFERENCES.md` in its `features/<name>/` or `components/<name>/` folder: at
least three list items, each with an `https` link and what was taken from it, from three different sites. A unit is a
feature folder or a microsite with its own route; `lib/__tests__/design-units.ts` lists them, and a microsite whose
folder name differs from its route is added to its table. `lib/__tests__/design-references.test.ts` fails a unit without
one; the units that had none on 2026-12-08 are in its baseline, which only shrinks.

`lib/__tests__/design-sources.test.ts` holds the shelf's shape and fails a new asset folder under `public/` that has no
record.

## 9. Full-screen apps

Games, microsites with their own shell (RMH Capital, Elections, Cars and the rest) and the `--app-*` apps sit outside
the site shell. Not all of this file binds them:

| Section                        | Binds a full-screen app?                                                                       |
| ------------------------------ | ---------------------------------------------------------------------------------------------- |
| 1. What every page owes        | Yes, except that its colours come from the app's own theme and its controls may be its own     |
| 2. Tokens, 4. The shared kit   | No. The app uses its own theme (`components/shared/app-theme.css` or its own variable group)   |
| 3. Type                        | The rules do (three families, three widths, self-hosted, credited, readable); the faces do not |
| 6. Words                       | Yes                                                                                            |
| 7. Link previews               | Yes, for every page                                                                            |
| 8. Sources and `REFERENCES.md` | Yes                                                                                            |
