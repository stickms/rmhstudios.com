# Page Consistency Guide: building a page that looks native

> Audience: coding agents and contributors adding or editing pages. Companion to
> [`docs/design-language.md`](./design-language.md) (the definition of done, the shared kit and the gates),
> [`design.md`](../design.md) (what every page owes the reader, the tokens, the type scale),
> [`docs/design-sources.md`](./design-sources.md) (where a new design starts) and [`app/CLAUDE.md`](../app/CLAUDE.md)
> (routing mechanics).

The site has no house style (owner, 2026-12-06: the company is design-forward, and Steel is retired). Pages still read
as one site because they share four things: the `_site` shell (`components/shell/SiteShell.tsx`), the `PageLayout` title
block, the `--site-*` token contract with the `t-*` type classes, and the same route-level conventions (head and SEO,
i18n, auth, loading and error states). This guide is the recipe for those four. It says how a page is put together and
what it owes the reader. It does not say what a page must look like: an edit to a shipped page follows that page, and a
new look is a redesign that starts from references (SR1) and is put to the owner in its pull request.

The recipe is for a page that React draws. Most main pages are drawn by Rust: if the address is in `PAGES`
(`web-rs/crates/ui/src/pages/mod.rs`), what a reader sees is there, and the React version answers only
[what the Rust page leaves to it](web-rs.md#what-react-still-draws). [Move a page](web-rs.md#move-a-page) says how a new
one is made. The checklist in section 3 holds for both.

---

## 1. Decide the page type first

| Type                                                                          | Where the file goes                 | Gets                                                                                    |
| ----------------------------------------------------------------------------- | ----------------------------------- | --------------------------------------------------------------------------------------- |
| Standard site page (feed, wallet, settings, admin, …)                         | `app/routes/_site/<name>.tsx`       | The site shell (the sidebar and the globe), the skip link, the `PageLayout` title block |
| Full-screen experience (game, app, `/login`, marketing arm, Discord activity) | `app/routes/<name>.tsx` (top level) | Nothing — you own the whole viewport                                                    |

This split is deliberate. Games, apps, `login` and `discord/*` are intentionally top-level: do not "fix" them into
`_site/`. The legal pages (`terms`, `privacy`, `cookies`, `copyright`, `security`) are in `_site/`.

---

## 2. Canonical standard page

```tsx
// app/routes/_site/example.tsx
import { createFileRoute } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';

export const Route = createFileRoute('/_site/example')({
  head: () => ({
    meta: [
      {
        title: 'Example | RMH Studios',
      },
    ],
  }),
  component: ExamplePage,
});

function ExamplePage() {
  const { t } = useTranslation('site');
  return (
    <PageLayout
      title={t('example-title', {
        defaultValue: 'Example',
      })}
    >
      {/* rows on rules */}
    </PageLayout>
  );
}
```

`PageLayout` (`components/feed/PageLayout.tsx`) supplies the title block (`t-title`, no kicker above it; in the shell a
poster, as large as fits the column on one line, with the description in the muted ink and the back link a quiet pill),
an optional description, an optional back link (`backTo`/`backLabel`), optional breadcrumbs (drawn only when at least
one crumb links somewhere: a single unlinked crumb would repeat the title), a `headerRight` slot and the content column
at the right measure. The column already carries the page gutter, so `children` add no `px-*`/`mx-auto` inset of their
own; `PageFrame` has no gutter and its pages pad themselves. There is no app-frame edge, no in-page sidebar and no fixed
header: the shell owns navigation (the sidebar on desktop, the globe on a phone) and the page title scrolls with the
page.

`rightSidebar` is not an in-page column: it is portalled into the shell's margin column, which exists only on wide
desktop. Treat it as supplementary; anything load-bearing belongs in `children`. A page that needs no margin renders
`<NoMargin />`: the margin's track stays, empty, so the column does not move or widen.

Every page has the same column at a given window width (one frame, `components/shell/site-shell.css` header): 640px from
1280px, centred on the window between the sidebar and an end track of the same width. A page whose content earns the
room (games, a map, a cabinet of messages) may take the window up to its end edge with `wide`, 932px at 1280
([sets](design/sets.md#what-makes-it-rmh-the-same-on-every-set)); reading text stays at 640. Any other page with grids
or tables fits them to the column (auto-fill grids, a labelled scrolling region such as `AdminScroll` for a wide table)
rather than asking for a wider one.

Props: `title`, `children`, `description?`, `rightSidebar?`, `headerRight?`, `backTo?`, `backLabel?`, `breadcrumbs?`,
`wrapTitle?`, `userText?` (the title is someone's own words, so it takes its own direction), `wide?`.

A page whose content already names itself (a profile, a thread, a conversation) uses `PageFrame`, the same column with
no header, rather than importing `AnimatedMain` directly. Reading content is capped at 640px on every page by the shell.
Do not invent column widths.

## Which pattern

These are the patterns the pages React draws use; a page redrawn as a set has [its own](design/sets.md#built). Follow
the one a page already has when you edit it, and reuse one for a new page of the same family. They are not the only
layouts allowed: a page that none fits, or that deserves better, is designed from references (SR1) and put to the owner
in its pull request.

| Page family                                            | Shipped pattern                                                                                                                           |
| ------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------- |
| Feed, replies, a person's history                      | Home, Post and replies, Profile: one dot per post on a `Spine` of `RMHarkCard`s (design-language.md §11)                                  |
| Reading                                                | Article: the table of contents is the spine; each section heading is a station, paragraphs are dotless `t-prose` items (`ArticleBody`)    |
| Messages and notifications                             | Conversation: 20px bubbles, yours in ink and theirs in pool. Notifications: day groups, a glyph badge per kind, unread as tint plus dot   |
| Settings and forms                                     | Settings: a pool of 56px rows per group (name, one-line explanation, control at the end); the page list in the margin (`SettingsSection`) |
| Search and discovery                                   | Explore: section heads with a quiet "See all", art tiles in a sideways row, the sidebar as index (design-language.md §11)                 |
| Everything else (wallet, store, admin, library, tools) | A titled page of rows on rules, built from the dividers in `components/ui/rules.tsx`                                                      |
| A group that stands apart (a profile's head, a card)   | A Meniscus pool: `var(--lq-pool)` on `var(--site-radius-pool)` (ink at 3.5%, no border, no shadow) (design-language.md §11)               |
| A switcher, a field, an action                         | `<Tabs>` (a drop round the chosen one), `Input` (a basin), `Button` (filled for the one primary, outlines that fill for the rest)         |

## 3. The consistency checklist

Work through this for every new or edited page.

### Structure

- [ ] File in the right place (`_site/` vs top level), see §1.
- [ ] Wrapped in `PageLayout` (or `PageFrame` when the content names itself).
- [ ] Inner content has **no inline `px-*`**: the shell frame supplies the page gutter and the title sits on it, so
      extra padding indents the content a second time.
- [ ] No sidebars or navigation re-implemented; the shell owns them. A new layer pinned to a screen edge is a design
      decision with an iOS cost: see "Rules of the road" below.
- [ ] The page's **New** action (New list, New feed, New folder) is a labelled button at the end of the row it acts on:
      `PageTabs`' `action` slot, or the end of the filter row. Not an unlabelled plus, and not a second header.
- [ ] A filter inside a tab is `FilterChips` (`components/ui/filter-chips.tsx`), not a second `Tabs` bar: two stacked
      segmented bars read as two levels of navigation.
- [ ] A directory row (communities, spaces, lists) is `DirectoryItem` with `DIRECTORY_ROW_CLASS`, so every list has the
      same tile, hairline inset and 44px target.

### Surfaces and tokens (design-language.md §0, §4)

- [ ] Colours, borders and text via `site-*` utilities or a scoped variable group the design defines; radii via
      `rounded-site`, `rounded-site-sm` or a radius token. Never a raw colour or a literal radius in a class.
- [ ] **Groups come from the kit.** The dividers in `components/ui/rules.tsx` set groups off with inset rules: `Section`
      for a group under a heading, `Columns` for peer groups, `Cells` for a picture grid, `Notice` for an inline status,
      `Definitions` for label and value rows, `.rule-row` for a hand-written row in a single-column list. A design may
      box a group instead (a panel, a card). It builds that box once, in `components/ui/` or the feature's stylesheet: a
      `bg-site-surface border rounded-site` stack hand-written at a call site is counted by
      `ui-handrolled-ratchet.test.ts`. `surface-card` and `surface-panel` draw nothing on a `_site` page.
- [ ] **No second gutter.** Do not wrap page content in `px-*` or `p-4` under `PageLayout`: the frame already pads it,
      and the content would leave the edge the title sits on (`lib/__tests__/page-gutter.test.ts`).
- [ ] Floating UI (menu, popover, dialog, toast) carries `surface-overlay` (or uses the `components/ui/` primitive that
      does); fields are `surface-field` or the `Input`, `Textarea`, `Select` primitives.
- [ ] **Ink tracks its surface.** On a filled surface use its paired foreground (`bg-site-accent` takes
      `text-site-accent-fg`); never `text-white` or `text-black` on a themed surface.
- [ ] Buttons are `<Button>` (`primary` for the main action, `default`, `ghost`, `danger`). Make the main action of a
      view obvious. Toolbar, header and row utility actions with a clear glyph (Refresh, Edit, Delete, Settings,
      Analytics, Copy, Export, Preview, History, Report) use `<IconButton>`. Ghost text buttons (`variant="ghost"`) sit
      flush horizontally and vertically with zero box padding at rest and an overhanging `::before` hover/focus box:
      never add `-ms-*`/`-ml-*` bleed hacks, do not clip their container with `overflow-hidden`, and leave `gap-3` or
      `gap-4` between sibling buttons in a row so overhanging boxes never collide. Toggle chip groups stay
      `variant="default"` (with `aria-pressed` weight/border, so the state is not colour alone) and toggling never
      shifts width. Pills via `<Badge>`; icons from `lucide-react`.
- [ ] Body copy, controls and data are set in the seven `t-*` classes. Display type is the design's to choose. A new
      size is a step on the scale, not `text-[13px]`.
- [ ] Tab strips via `<Tabs>` (`components/ui/tabs.tsx`), placed below the page title. A role-less switcher with a pill
      or segment is still a tab strip. If the "tabs" are product names that do not fit, the page is a list of rows, not
      a strip.
- [ ] Logical properties (`ps-*`, `ms-*`, `border-s`), so `ar` and `ur` mirror the page.
- [ ] Text fields use the primitive's fixed height; do not re-pad a raw `<input>`.
- [ ] **Dialogs and editors:** standard dialogs use `DialogContent` and stay centred in the visual viewport. Complex or
      wide forms pass `mobileFullscreen`; large sheet editors do the same with `SheetContent`.
- [ ] **Nothing writes a custom property to `<html>` per frame.** Root custom properties are inherited by the whole
      document, so one write per frame is a whole-document restyle per frame.

### States

- [ ] Loading: `<Skeleton>` blocks or `<Spinner>` (router-level pending is handled by `RoutePending`). Buttons that
      trigger async work use `<Button loading={...}>`.
- [ ] **A skeleton stands in for content only.** The page title, tab strips, toolbars, filters, table headings, form
      controls and a dialog's frame need no data: render them for real from the first frame and put the skeleton only
      where the data goes. A loading branch that returns early (`if (loading) return <Spinner />`) hides all of that and
      is a bug.
- [ ] **The skeleton is the content's shape.** Text placeholders are `<SkeletonText variant="t-post" lines={3} />` (each
      line is one line box of the real type role, so it is exactly as tall as the text), rows are built from the real
      row's own classes (`FeedRowSkeleton` is the model), and counts match a typical first page. A route whose layout is
      known gives itself a `pendingComponent` that draws its real chrome (`components/steam/LibraryPending.tsx`).
- [ ] **UI opened by a press opens at once.** A lazily loaded dialog or panel uses `preloadable()`
      (`components/ui/preloadable.tsx`) and is warmed on idle and on intent, so it renders in the press's frame instead
      of suspending (React holds a suspended reveal for 300 ms).
- [ ] Arrival: what replaces a loading state fades in: `useArrival(ready)` on its root, `<ArrivalSuspense>` for a
      Suspense, `useArrivingKeys` for rows appended to a list (`components/ui/arrive.tsx`). The placeholder holds the
      content's shape so nothing shifts. Each piece of text fades once: a placeholder replaced by another placeholder
      does not fade (`wrap={false}`), and a heading shown through the load stays solid while the body beside it fades.
- [ ] Empty: `<EmptyState title description action?>`; on the site tier it draws the Meniscus ripple itself, so pass no
      decorative icon box.
- [ ] Errors: rely on route `errorComponent` inheritance (`components/errors/RouteErrorFallback`); throw `notFound()` in
      loaders for 404s (renders `components/errors/NotFound`). An error says what happened and what to do next.
- [ ] Feedback: `toast` from `@/lib/toast` (sonner, loaded on the first toast); never custom toast UI.
- [ ] Destructive confirmations: `await useConfirm()({ title, danger })`; never `window.confirm`.
- [ ] Copy-to-clipboard: `<CopyButton value label />`.
- [ ] Nested pages (2+ levels): orientation via `PageLayout`'s `breadcrumbs` or `backTo`.
- [ ] Signed-out (if auth-gated): redirect in `beforeLoad` (`throw redirect({ to: "/login", search: { callbackURL } })`)
      or render a one-line sign-in prompt with `<Button variant="primary">`.

### Head / SEO (see app/CLAUDE.md for details)

- [ ] `head()` returns at minimum `meta: [{ title: "X | RMH Studios" }]`.
- [ ] Public pages use `buildMeta()` and `buildCanonical()` from `@/lib/seo`; content pages add JSON-LD via
      `jsonLdScript(...)` from `@/lib/schema`.
- [ ] The page has a title, a description (30 to 200 characters) and a share picture that no other page has (`design.md`
      §7, `docs/open-graph.md` §0). `buildMeta` with no `image` draws the picture from the page. Never point `image` at
      another page's card, and never write an `og:*` tag by hand. A page kept out of the index passes its description to
      `noindexHead(title, description)`. `lib/__tests__/og-page-coverage.test.ts` and, on the built site,
      `testing/integration/page-previews.test.ts` enforce it.

### i18n

- [ ] Every user-facing string through `t("key", { defaultValue: "..." })`, namespace `site` for standard pages. A
      change of wording is a new key.
- [ ] `pnpm i18n:extract` run after adding strings (the merge starts the i18n-translate workflow, which translates from
      `locales/en`, so commit English only; a hand-added English key goes in `locales/en/<ns>.json`).

### Motion and accessibility

- [ ] Motion has a still path: under the Motion setting Still the page is still and loses nothing. A loop stops when the
      tab is hidden, when it is off screen and when nothing moves. Durations and curves are tokens from `lib/motion.ts`;
      add one if none fits.
- [ ] Icon-only controls have `aria-label` or `sr-only` text; decorative icons `aria-hidden`.
- [ ] Keyboard path works. The focus ring is global (`2px solid var(--site-text)`, offset 2px; on a text field it sits
      on the border and a field with no box shows none); do not suppress outlines.
- [ ] Check Day (`.style-default`) and Night (`.style-graphite`), at 390px and 1280px, and once in `ar`. Text holds
      4.5:1 on whatever it sits on, in every theme the page appears in.
- [ ] **Colour is not the only carrier of meaning.** Status survives the colour-vision modes, which retint
      `--site-success` and `--site-danger`; pair the colour with a glyph, a label or a position. `<Badge>` already does.
- [ ] The page still reads at 125% text size and in `compact` density (Settings, Appearance).
- [ ] Mobile: bottom padding clears the globe (`pb-dock`, which `PageLayout` and `PageFrame` supply); tap targets are
      44px.

### Before committing

- [ ] **`pnpm check:consistency`**, the commit gate. It scans the added lines for the rules CI fails on, runs the
      executable gates in `lib/__tests__/` (design-language.md §13), lints the changed files, typechecks and checks the
      generated docs, then prints what it cannot check. It runs itself on `git commit` via `.githooks/pre-commit` (after
      `pnpm hooks:install`) and, in agent sessions, `.claude/hooks/commit-gate.sh`. Fix what it reports; do not reach
      for `--no-verify`.
- [ ] **Sourced** (SR1 to SR7, [`design-sources.md`](design-sources.md)): a redesign, a new pattern, a new visual
      treatment or a new full-screen screen names at least three references; nothing captured from another site is in
      the diff; every new asset, the project's own and machine-made work included, has its row in the record beside it;
      what the feature costs in bytes and frame time is stated. It is put to the owner in its pull request.
- [ ] `pnpm typecheck` and `pnpm lint` introduce no new warnings.
- [ ] `pnpm test`, the full suite, before you push.
- [ ] Build or dev run once so `app/routeTree.gen.ts` regenerates (never edit it by hand).
- [ ] Walk design-language.md §0 once more against the finished diff and look at the page. A green gate means you did
      not regress an enforced rule; it does not mean the page looks right.

### How consistency is enforced (what catches what)

Consistency fails when it lives in comments and memory. Each layer below catches a different class of drift; none
replaces the others.

| Layer                                                                                                                                      | Runs                                                                                                                      | Catches                                                                                                                                                                                                                                                                                                                                                |
| ------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `lib/__tests__/design-consistency.test.ts` and the other gates in `lib/__tests__/`                                                         | every commit (`pnpm check:consistency`) and `pnpm test`                                                                   | hand-rolled tab strips and controls, raw palette colours, hardcoded radii, `transition-all`, floating UI below `surface-overlay`, the token values and contrast pairs, a second page gutter                                                                                                                                                            |
| `lib/__tests__/ios-edge-contract.test.ts`                                                                                                  | same                                                                                                                      | the iOS edge contract: no `theme-color` on iOS, no full-viewport fixed decoration, nothing pinned flush to the top or bottom (what makes Safari paint a coloured band behind its status bar and tab bar), and a **ratchet** against any new `fixed` or `sticky` layer pinned to an edge                                                                |
| `lib/__tests__/site-tokens.test.ts`, `deleted-tokens.test.ts`                                                                              | same                                                                                                                      | wrong token values or a text pair under 4.5:1 in Day or Night; a deleted token anywhere                                                                                                                                                                                                                                                                |
| **`pnpm audit:pages`** (`scripts/audit-pages.mjs`)                                                                                         | on demand, before and after any change to the shell, page frame, tabs or global CSS; against a running app (`--base-url`) | in a real browser with an iPhone Safari user-agent: every visible fixed or sticky element touching a screen edge, and the page anatomy: a `PageLayout` heading, and the heading, tab strip and search field starting and ending on the same edges. `--full` adds desktop and Day. `--strict` fails on anything not in `docs/page-audit-allowlist.json` |
| `testing/e2e/site-rest.mjs`                                                                                                                | the `site-rest` CI job                                                                                                    | the still path: no animation frame at rest under Still; the globe opens and closes                                                                                                                                                                                                                                                                     |
| **iOS Safari screenshots** (`.github/workflows/ios-safari-screenshots.yml`, [`docs/ios-safari-screenshots.md`](ios-safari-screenshots.md)) | on demand (manual workflow, macOS runner)                                                                                 | the real Safari status-bar and tab-bar strips in an iOS simulator, Day and Night, with the globe open: the one place a coloured band or a white strip is visible                                                                                                                                                                                       |

Rules of the road:

- **The allowlist and the ratchet only shrink.** A finding is fixed, not listed; a listing needs the owner's review and
  a reason, and a stale entry is reported so it gets deleted.
- **A new layer pinned to an edge is a design decision, not a styling detail.** Float it off the edge, make it in-flow,
  or hide it on `html.ios-webkit`. Do not paint `theme-color` on iOS and do not add a full-viewport fixed layer.
- **Page frame drift is found by measurement, not by eye.** `pnpm audit:pages --routes /a,/b` says which edge differs.
  Fix the page to use `PageLayout` and the shared gutter instead of its own wrapper padding.
- **Extend the guards when you extend the system.** A new shared primitive gets a gate in `lib/__tests__/` (or an audit
  metric) in the same commit that adds it.

---

## 4. Full-screen games/apps

**Apps** (RMHbox, RMHType, RMHStudy, RMHTube, RMHMusic) are not freeform: they share the `--app-*` token contract and
chrome in `components/shared/` (`app-theme.css`, `AppShell`, `AppHeader`, `AppToaster` with `lib/shared/app-toast.ts`,
`ConnectionStatus`). A new app writes **a palette class and nothing else** — mount `AppShell` with it, use `AppHeader`
for the app bar. See [`design-language.md`](./design-language.md) §10; writing a sixth shell, header or toast store is
the exact drift that tier exists to prevent.

**Games** own their viewport and their look, but still share:

- `components/shared/GameLoadingFallback.tsx` and `components/shared/GameErrorBoundary.tsx` (strings in the `shared`
  namespace).
- Auth via the same session (`useSession()` from `@/components/Providers`, or a `beforeLoad` redirect).
- A still path under the Motion setting Still where feasible (canvas/WebGL excluded).
- The theme class is _suppressed_ on game routes (`THEME_EXCLUDED_ROUTES` in `lib/prepaint/theme-routes.ts`). Game UIs
  use their own palettes, as variable groups in the game's stylesheet or `app/globals/tokens-themes.css` (`--slice-*`,
  `--temple-*`, `--neon-*`).
- Realtime games connect through `lib/<game>/socket.ts` singletons — see `server/CLAUDE.md` for ports, paths, and event
  naming.

---

## 5. Common drift patterns to avoid

These are the mistakes that make a page feel "off"; reviewers flag them:

1. Hardcoded colours (`bg-zinc-900`, `text-white`, hex values) instead of `site-*` tokens. CI-enforced for site-tier
   files (design-language.md §13 rule 5). Two tokenised escapes: a chip that sits **on a photograph** uses the
   `--site-media-*` contract, and a domain-fixed palette (a playing card, a roulette pocket) gets a scoped variable
   group like `--casino-*`.
2. `rounded-lg`, `rounded-2xl` instead of `rounded-site*`. CI-enforced (§13 rule 6). `rounded-full` and `rounded-none`
   are shapes, not radii. 2b. A dropdown, popover, menu or tooltip that is not `surface-overlay`: it would be
   transparent over whatever it opened on top of. CI-enforced (§13 rule 7). 2c. `transition-all` (it makes the engine
   watch layout properties). Name what moves (`transition-colors`, `transition-[a,b]`). CI-enforced (§13 rule 8). If a
   layout property is what you want to animate, reach for a transform.
3. A custom page header instead of `PageLayout`'s, or a sticky one. The title scrolls with the page.
4. Arbitrary column widths, or a page that widens, narrows or shifts the shell's one column (site-shell.css).
5. Hand-rolled modals, spinners, empty states or copy buttons instead of the `components/ui/` primitives, or native
   `window.confirm` instead of `useConfirm`.
6. Untranslated strings (missing `t()`), or `t()` without `defaultValue`.
7. Forgetting the bottom padding (`pb-dock`) on a custom column, so content hides behind the globe. `.pb-dock` clears
   the globe, the home indicator and iOS Safari's floating tab bar on a phone and collapses at desktop widths.
8. Adding `react-icons`, or a one-off animation system beside `lib/motion.ts`. A new face that is hot-linked instead of
   self-hosted (SR6).
9. A box hand-written at each call site (`bg-site-surface border rounded-site` around a group) instead of a divider from
   the kit or a panel built once.
10. Hand-rolling a `layoutId` tab capsule instead of `Tabs`.
11. Motion with no still path, or a loop that keeps running off screen or in a hidden tab.
12. Text over a picture, a gradient or a canvas that drops under 4.5:1 at its worst point.

Search and filter controls immediately follow the relevant tabs, before promotional or summary content. Loading states
reserve space, use the shell column measure, and do not insert a second gutter. Controls share `--site-control-radius`;
pictures and overlays use `--site-radius`.
