# components/ — React components by feature

> Scope: guidance for working inside `components/`. Repo-wide context:
> [`/CLAUDE.md`](../CLAUDE.md). Visual rules:
> [`docs/design-language.md`](../docs/design-language.md).

Hundreds of files (`componentTsxFiles` in `docs/_generated/facts/ui.json`) organized **by feature, one directory per game/app/domain**, plus a
few shared directories. Rule of thumb: a component used by exactly one
feature lives in that feature's directory; genuinely shared primitives live in
`ui/`.

Most of the site's main pages are drawn by Rust (`PAGES` in `web-rs/crates/ui/src/pages/mod.rs`), with their own shell
and controls on these stylesheets. The component here is then the fallback, so a change to such a page or to a shared
control's markup is made in both. [`docs/web-rs.md`](../docs/web-rs.md)

## Directory map

| Directory       | Contents                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| --------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ui/`           | **Shared primitives** — Button, Badge, Card, Dialog, Input, Textarea, Select, Label, EmptyState, Skeleton, Spinner/RadialLoader, Tooltip, IconButton, CopyButton, ConfirmDialog, Breadcrumbs, back-to-top (`useScrolledPast`, `scrollPageToTop`; the phone pill is `shell/FabLane`), NotificationBadge, UserAvatar, OptimizedImage/BlurImage, AnimatedCount, ViewTransitionLink, NavigationProgress, RoutePending, pagination, slider, resizable, skeletons/. Also `tabs` (`<Tabs>`, the **only** sanctioned tab strip) and `liquid.css`, the look of all of them ([kit](../docs/design/kit.md)). Always check here before writing new UI. Full API notes in `docs/design-language.md` §5. |
| `feed/`         | Feed/timeline plus the **layout system**: `PageLayout.tsx` (canonical page wrapper), `ContextRail.tsx` (portals a page's `rightSidebar` into the shell's desktop live rail), `AnimatedMain.tsx`, `ColumnHeader.tsx`, post cards, composer. Also `feed.css`, whose parts are in `feed/`. |
| `shell/`        | The frame of every `_site` page: `SiteShell`, `Sidebar` and `GlobeNav` (the navigation, moved by `lib/planet/`), `ShellBar` (the phone's bar), the margin, `Ground` (the space behind a page React draws), `NoMargin`. [How the globe works](../docs/design/navigation.md). |
| `site/`         | Site-level chrome: `CommandPalette` (mounted globally), `LanguageSwitcher`, `PasskeyManager`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `shared/`       | Cross-feature building blocks. **The full-screen app tier lives here**: `app-theme.css` (the `--app-*` token contract + chrome shared by RMHbox/RMHType/RMHStudy/RMHTube/RMHMusic), `AppShell`, `AppHeader`, `AppToaster`, `ConnectionStatus` (reconnect banner + peer-wait overlay), `useQuitGame` (hooks/) is the shared "leave this game" handler games wire to their menu Quit button. Also `GameLoadingFallback`, `GameErrorBoundary`, ChatPanel, EmojiPicker, ReactionMenu.                                                                                                                                                                                           |
| `errors/`       | `RouteErrorFallback`, `NotFound` — wired as route error/404 components.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `Providers.tsx` | Global provider stack: React Query, session (`useSession`), theme application (style-* class swap; `THEME_BG` is in `stores/themeStore.ts`, `THEME_EXCLUDED_ROUTES` in `lib/prepaint/theme-routes.ts`), i18n provider, `MotionConfig reducedMotion="never"`, `<ToastHost>`, CommandPalette.                                                                                                                                                                                                                                                                                                                                                                                       |
| `i18n/`         | `AppI18nProvider`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| Per-game dirs   | `rmhbox/`, `velum2099/`, `kowloon-knockout/`, `temple-of-joy/`, `neon-driftway/`, `lights-out/`, `house-always-wins/`, `versecraft/`, `daily-puzzles/`, … The other games are in `features/<id>/ui/` ([features](../features/CLAUDE.md)).                                                                                                                                                                                                                                                                          |
| Per-app dirs    | `rmhtube/`, `rmhmusic/`, `rmhtype/`, `rmhstudy/`, `rmhcode/`, `rmhvibe/`, `rmhladder/`, `rmhbox/`, `rmhcoins/`, `library/`, `studio/`, `create/` (the /create hub), `blog/`, `news/`, `predictions/`, `rideshare/`, `homes/`, `membership/`, `wallet/` (the wallet, tips and gifted subscriptions), `shop/` (the store's shared pieces: `ItemPicture`, `ProductTile` + `PRODUCT_GRID`, `RarityMark`, `CoinAmount`, `ItemDialog`/`ItemStage`; the market, the daily shop and the cosmetics settings draw items with them), …                                                                                                                                                                                                                                                                                                                                                                 |
| Admin/ops       | `admin/`, `moderation/`, `developer/`, `security/`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |

## Conventions

- **Styling:** only `--site-*` token utilities (`bg-site-surface`,
  `text-site-text-muted`, `rounded-site`, …). Merge classes
  with `cn()` from `@/lib/utils`. No hardcoded colors, radii, or fonts —
  the theme system depends on it, and raw palette classes plus
  `rounded-lg`/`-xl`/`-2xl` fail CI on the site tier.
- **Surfaces are roles, not hand-written boxes.** The roles in `app/styles/steel-surfaces.css` are `.surface-overlay`
  for anything floating (dialogs, popovers, menus, toasts: CI-enforced, floating UI below the overlay tier fails),
  `.surface-field` for fields, `.surface-chrome` for a bar and `.surface-press` for a pressable host. `surface-card`
  and `surface-panel` are drawn by `app-theme.css` for full-screen games and apps. Shipped `_site` pages lay content
  on the page and write a list as rows on 1px rules, with the divider primitives in `components/ui/rules.tsx`
  (`Section`, `Columns`, `Cells`, `Notice`, `Definitions`) and `.rule-row`, which emit `rule-*` classes from
  `app/styles/steel-rules.css`. That is the look those pages have, not a rule (Steel's "rules before boxes" was
  retired on 2026-12-06): a small edit follows the page it is on, and a redesign may box, shade or layer content,
  starting from [`docs/design-sources.md`](../docs/design-sources.md).
- **No house style.** Steel was retired on 2026-12-06; see [`design.md`](../design.md). The glass, jelly and arc
  material that Steel replaced is still deleted, along with its names (`data-jelly*` other than `data-jelly-motion`,
  the `Reveal` wrappers, the `glass-*` classes): a new treatment is written new, not revived from those names.
- **Variants:** use `cva` from `lib/utils` for components with variant
  APIs (see `ui/button.tsx`, `ui/badge.tsx`). Set a `data-slot="..."`
  attribute on new primitives — themes restyle components through
  `[data-slot]` selectors (`app/globals/`, `app/styles/`).
- **No hand-rolled controls on the site tier.** A raw `<button>`, `<input>`, `<select>` or `<textarea>`, or a
  hand-written `bg-site-surface border rounded-site` box, fails `lib/__tests__/ui-handrolled-ratchet.test.ts`
  (existing ones are in `ui-handrolled-baseline.json`, which only shrinks). Use `Button`/`IconButton`, `FeedAction` (a post's action row) and `ListRow` (a row that is one control), `Input`/`SearchField`/
  `Switch`/`Checkbox`/`Radio`, `Select`, `Textarea`, `MenuItem` (a row in a floating menu) and `rules.tsx`; extend a primitive when it cannot do the job. A word-only action
  uses `Button variant="ghost"` (underlined at rest, K3). A real exception carries `ui-handrolled-ok: <reason>`.
- **Icons and ghost buttons:** `lucide-react` only. Decorative icons get `aria-hidden`;
  icon-only buttons use `<IconButton>` (`aria-label` + hover/focus tooltip, K8), and toolbar/header/row utility actions
  with a clear glyph (Refresh, Edit, Delete, Settings, Analytics, Copy, Export, Preview) prefer `<IconButton>` over text
  ghost buttons. Ghost text buttons (K3) carry zero layout padding on the site tier so text sits flush horizontally and
  vertically, with their hover fill and K10 focus ring overhanging on `::before` — never add `-ms-*`/`-ml-*` bleed hacks
  or clip their parent's `overflow`.
- **Strings:** every user-visible string through `t("key", { defaultValue })`.
  Component namespaces are `c-<area>` (e.g. `c-ui`, `c-rmhbox`); pages mostly
  use `site`. Run `pnpm i18n:extract` after adding strings.
- **Motion:** framer-motion inline props and shared motion tokens; global
  `MotionConfig` uses the same scheme for every account and device. Do not add
  reduced-motion preference branches. Use `hooks/useCelebration` for confetti.
- **Toasts:** `import { toast } from "@/lib/toast"` — never from `sonner`
  (lint fails on it). The first toast loads sonner and its themed `<Toaster>`
  through `<ToastHost>` in `Providers.tsx`; toasts raised meanwhile are queued.
- **Session:** client components read auth via `useSession()` from
  `@/components/Providers` — don't fetch `/api/auth` manually. Shell and
  globally mounted components never import `@/lib/auth-client` statically
  (it would put Better Auth's client back on every page): load it with
  `await import('@/lib/auth-client')` at the click, and use `readSession()`
  from `@/lib/session/live-session` for a socket token.
- **Multiplayer lobbies hand out a link, not just a code.** Every lobby has a
  copy-the-invite-link control built on `hooks/useLobbyLink`, and every
  multiplayer entry point consumes `?lobby=CODE` through `useLobbyInviteJoin`
  (which joins once the socket is up and then strips the param). Two games —
  RMHbox and Altair — address their lobby by path instead (`/rmhbox/<code>`), so
  they pass `path` rather than `code`; casino tables need `tab` + `game` in the
  link too (`components/rmhcoins/TableInvite`). A game that gates on sign-in
  routes login back through `lobbyReturnPath()` so the invite survives the
  detour. Don't hand-roll a share URL: `lib/lobby-link.ts` owns the shape.
- **User display data:** render avatars/names via `useFreshUser` /
  `stores/userDisplayStore` so they update live; the shared select for
  user shapes is `userDisplaySelect` in `lib/user-display.ts`.
- **Server code:** never import `@/lib/*.server` modules from components.
  Fetch through API routes, loaders, or server functions.
- **Accessibility:** jsx-a11y lint warns or fails by rule — don't add new warnings.
  Prefer Radix-based `ui/` primitives over hand-rolled interactive widgets.
- **Full-screen games/apps:** use the shared viewport primitives in
  `app/globals.css` — `.app-viewport` (a shell that never scrolls), `.app-page`
  (a full-screen screen that IS a document — landing, lobby, results),
  `.app-screen` (a menu that scrolls instead of clipping),
  `.app-stage-fit`/`.app-stage` (a fixed-aspect playfield), `.app-hud` (chrome
  inset by the device safe area). Five rules, each a shipped bug before it was a
  rule: edge-pinned controls add `var(--safe-*)`; `aspect-ratio` never sits
  beside a `max-*` clamp; anything that centres AND scrolls uses
  `items-center-safe`/`justify-center-safe`; a full-screen canvas clamps its DPR
  (`gameSurfaceDpr()` in 2D, `lib/render/tier.ts` in 3D) and never reallocates
  itself per frame; and a screen whose content is a column you read top to
  bottom scrolls the DOCUMENT (`.app-page`), never a `flex-1 overflow-y-auto`
  box inside a viewport-height shell — mobile Safari only collapses its
  address/tab bars for document scroll. Rules 2–4 are gated by
  `lib/__tests__/game-viewport-consistency.test.ts`; the full rationale is
  [`docs/design-language.md`](../docs/design-language.md) §12.
- **RMH Vibes run in a sandbox; the bridge is the only door.** A vibe frame is untrusted
  code under `sandbox="allow-scripts …"` (never `allow-same-origin`). A new capability for
  vibes is a new op in `lib/rmhvibe/bridge.ts` (validated, size-limited) handled in
  `components/rmhvibe/useVibeBridge.ts` / `vibe-host-handlers.ts`, never a wider sandbox or
  a direct `fetch` from the frame. See `docs/rmhvibe/platform.md`.

## Adding UI — decision tree

1. Does a `ui/` primitive already do it? Use it.
2. Is it a variant of an existing primitive? Extend the CVA variants rather
   than forking the component.
3. Feature-specific? Put it in that feature's directory next to its users.
4. Needed by 2+ features? Then it belongs in `ui/` (primitive) or `shared/`
   (composite) — with `data-slot`, tokens, i18n, and a11y from day one.

## Before you commit UI

`pnpm check:consistency` (repo `CLAUDE.md`, "Verify the edit") is the gate;
`.claude/hooks/commit-gate.sh` and `.githooks/pre-commit` run it for you. It
catches the mechanical half — raw palette colours, hardcoded radii,
`transition-all`, dead `tailwindcss-animate` classes, a hand-rolled tab strip
or `layoutId` capsule, floating UI below L4. Everything below is the half it
cannot see, and it is the half that decides whether the change looks native:

- [ ] **A primitive, not a second copy of one.** A duplicated button, modal,
      spinner, empty state or copy button is this repo's most common defect
      (design-language.md §0.3). Check `ui/` before writing anything.
- [ ] **It follows the page it is on.** On a shipped `_site` page a group of content is rows with a 1px rule
      between them: use `Section`, `Columns`, `Cells`, `Notice` or `Definitions` from `components/ui/rules.tsx` rather
      than a hand-written rule. `.surface-overlay` is for anything floating, `.surface-field` for fields. A design that
      wants a panel builds it once in `components/ui/`; a hand-rolled `bg-site-surface border rounded-site` box in a
      feature file still fails `ui-handrolled-ratchet.test.ts` (design-language.md §0.3).
- [ ] **Ink tracks its surface** (`bg-site-accent` → `text-site-accent-fg`),
      never `text-white`/`text-black` on a themed surface.
- [ ] **A switcher is a tab strip** even without `role="tablist"` — an accent
      pill, a segmented control, a `flex-1` button row with an active tint all
      belong on `<Tabs>`. The gate only catches the obvious shapes; this
      one is on you.
- [ ] **Motion from `lib/motion.ts`** (`DURATION`/`EASE`/`SPRING`/
      `APPLE_SPRING`, the named variants), not ad-hoc numbers; anything the
      user drags is a spring, not a duration.
- [ ] **Strings through `t("key", { defaultValue })`** in the `c-<area>`
      namespace, `pnpm i18n:extract` run, key present in `locales/en/`. New
      namespace ⇒ also register it in `NAMESPACES` (`lib/i18n/config.ts`).
- [ ] **Looked at in both themes × two widths** — Daylight and `.style-graphite`,
      phone and desktop, once with Motion `still`.
      Nothing in CI can do this for you (design-language.md §0.11).
- [ ] **iOS bars stay clear**: nothing new is `fixed`/`sticky` flush to the top or bottom
      edge, and no new full-viewport fixed layer (hide it on `html.ios-webkit`).
      `ios-edge-contract.test.ts` blocks the static cases; run `pnpm audit:pages` for a
      shell, page-frame or global-CSS change.
- [ ] **Bottom-anchored `position: fixed` UI follows Safari's toolbar**: write `bottom: calc(<offset> + var(--vv-follow, 0px))`
      (app/globals.css, "Bottom-anchored fixed UI that follows Safari's toolbar, in CSS only"), never a bare
      `bottom: <offset>`. `--vv-follow` is `100% - 100dvh` on iOS WebKit and `0px` elsewhere, so the element stays on the
      visible area while the toolbar resizes, resolved by layout with no script. Don't add a script that measures and
      writes the position: it runs on the main thread and trails the toolbar. There is no exception: the globe follows the same way (`components/shell/globe-nav.css`);
      `--vv-shift` and its probe are gone (`lib/__tests__/viewport-follow-css.test.ts`).
- [ ] **Keyboard + screen reader**: icon-only controls named, decorative icons
      `aria-hidden`, focus ring visible against the surface it lands on, no new
      jsx-a11y warnings.
- [ ] **A bare text field inside a box that is the field** (a prompt dock, a search pill with an icon) carries
      `field-bare`, and the box draws the ring: `.box:has(.box__field:focus-visible) { outline: 2px solid
      var(--site-text); outline-offset: -1px; }`. `outline: 0` on the field's class is dead against K10 and ships a
      second box inside the first; `lib/__tests__/bare-field-focus-ring.test.ts` ratchets it.
- [ ] Full-screen game/app work also holds the §12 viewport contract —
      `lib/__tests__/game-viewport-consistency.test.ts` gates three of its five
      rules; safe-area insets, DPR clamping and per-frame canvas reallocation
      are yours to check.

When the system does not have what you need, **extend the system** — add the
token, the variant, the primitive — and say so in the commit message. A magic
number solved locally is how five apps ended up with five focus rings.
