/**
 * The site-tier exemption policy — the ONE list.
 *
 * Read by `scripts/gen-oxlintrc.mjs` (scopes `local/no-raw-palette-color` and
 * `local/no-hardcoded-radius`), by `isSiteTier()` below, by the vitest gates in
 * `lib/__tests__/` (`design-consistency`, `jelly-coverage`, `jelly-ownership`,
 * `ios-edge-contract`) and by `scripts/check-consistency.sh`, which awk-parses
 * the two `new Set([...])` blocks — keep their shape: one quoted name per
 * line, closed by `]);`.
 *
 * An entry comes out of these lists; it does not go in.
 */

/**
 * Rules 5–7 scan the SITE tier only (rules 8 and 9 run over the whole tree —
 * see their notes below). The full-screen games and the `--app-*`
 * apps are exempt from the `--site-*` palette by design (design-language.md §12
 * and the "games with a bespoke visual identity" note in §12) — Temple of Joy is
 * SUPPOSED to be candlelit, and forcing it onto site tokens would make it look
 * like a different product, not a more consistent one. This is the same split
 * `lib/catalog` publishes; it is duplicated here rather than
 * imported because those modules pull in far more than a static scan needs.
 *
 * `rmhcalculator` is NOT listed (`homes` is, since its redesign): they are `usesSiteTheme`
 * apps and are held to the site contract. Nor are `shared` (the app-tier kit:
 * `AppShell`, `app-theme.css`), `studio` and `rmhcode` (redesign E3): an app is on
 * the same contract as a site page, with `--app-*` tokens and a palette override
 * (an `--app-*` declaration in its own stylesheet) in place of `--site-*`.
 * The site pages that used to sit here (`history`, `lockdown` — the legal pages —
 * and `blm`) and the game render helpers (`render`) came out with it.
 *
 * What is left beyond the games is the queue for E3: apps still carrying
 * eyebrows or edge-pinned modals (`rmhbox` … `rmhvibe`, `tf2-hud`), the
 * RMH Strategies app (`doctrine`), and the one-off pages with an owner-asked
 * art direction of their own, which are an A2 decision (archive, or an island),
 * not a token swap.
 */
export const FULLSCREEN_TIER_DIRS = new Set([
  // Games (their own palettes / scoped variable groups in globals.css)
  'altair',
  'cursed-logic',
  'daily-puzzles',
  'dream-rift',
  'gabriels-horn',
  'hearthworks',
  'house-always-wins',
  'kowloon-knockout',
  'laundry-sort',
  'lights-out',
  'neon-driftway',
  'nightrail',
  'signal-forge',
  'slice-it',
  'synapse-storm',
  'temple-of-joy',
  'vega',
  'velum2099',
  'versecraft',
  'void-breaker',
  // The `--app-*` full-screen app tier
  'rmhbox',
  // RMH Med Schools: `med.tsx` + `med/**`, the layout and its pages (owner, roadmap item 11;
  // see the note beside `medschools` above).
  'med',
  'rmhmusic',
  'rmhstudy',
  'rmhtube',
  'rmhtype',
  'tf2-hud',
  // The TF2 / HL2 / Portal in-game HUDs: each draws its game's own HUD (TF2's
  // default HUD colours, HL2's amber suit, Portal's blue/orange) from scoped
  // `--tf2g-*` / `--hl2g-*` / `--ptl-*` groups in `components/tf2-game/tf2-game.css`;
  // their menus use the TF2 Hub's `--app-*` palette like `tf2-hud`.
  'tf2-game',
  // Half-Life 2 / Portal play pages (chapter select around the shared game canvas),
  // in the same scoped HL2 / Portal variants of that palette.
  'sp-game',
  // CS:GO (de_dust2) on the same engine: its own in-game HUD and lobby, on the TF2 Hub's
  // `--app-*` palette with scoped `--csg-*` team colours (components/csgo-game/cs-hud.css).
  'csgo-game',
  'rmhvibe',
  // The MCU + Dune marathon planner, asked for by name in Frutiger Aero —
  // glossy aqua glass, sky gradients, bubbles, Vista window chrome. It declares
  // its own `--ds-*` group in `components/dunesday/dunesday.css` (with a Night
  // variant) and paints its own sky over the viewport, so the site themes have
  // nothing to say about it.
  'dunesday',
  // Standalone campaign/marketing arms with their own art direction
  'covid',
  // The election hub, asked for as neo-brutalist: paper ground, 3px ink borders, hard offset shadows,
  // square corners, stretched Archivo display type and flat saturated party colours. It declares its
  // own `--el-*` group in `components/elections/elections.css` (the party colours are data, not
  // theme: red/blue must mean the same thing in every theme), so the site tokens have nothing to say.
  'elections',
  'doctrine',
  'rmh-capital',
  // RMH Cars, the Royal Mews: lacquer, claret and gilt in its own `--c-*` group (rmh-cars.css), with
  // pinned GSAP scenes; the rideshare apps inside it read `--site-*` re-pointed by `.rmhc-app`.
  'rmh-cars',
  'rmh-pmc',
  // RMH Deeplink: a standalone microsite in its own engraved lapis-and-vellum scheme (`components/deeplink/deeplink.css`,
  // every rule under `.dl-root`), with pinned scroll scenes; the site tokens have nothing to say about it.
  'deeplink',
  // RMH Datacenter: its own microsite since 2026-12-06 (the hyperbaroque rebuild, owner's request), in its own
  // `--dc-*` palette under `.rmhdc-root` (components/rmh-datacenter/rmh-datacenter.css), outside `_site`.
  'rmh-datacenter',
  // Adaptive Intelligence ("Theatrum Machinae Cerebri", the hyperbaroque rebuild, 2026-12-06): its own microsite in its own
  // palette under `.tmc-root` (components/rmhtech/rmhtech.css), outside `_site`.
  'rmhtech',
  // RMH Ladder: its own top-level layout route (`app/routes/rmhladder.tsx`) in an owner-asked engraved
  // "Carceri / Scala Regia" scheme, with its own `--lx-*` group in `components/rmhladder/rmhladder.css` (which
  // re-points `--site-*` inside `.lx-root` for the app views). It left `_site` and the site contract on 2026-12-06.
  'rmhladder',
  // RMH Fashion's standalone microsite (/rmh-fashion, 2026-12 hyperbaroque rebuild): a light "Versailles atelier"
  // palette of its own (`--f-*` in components/rmhfashion/site/rmh-fashion.css), self-hosted Italiana / Great Vibes /
  // Newsreader, gilt ornament and pinned scroll scenes. It left the site shell, so the site tokens have nothing to say.
  'rmhfashion',
  // RMH Research is its own microsite, the hyperbaroque Royal Academy of Sciences: its own
  // layout, faces, palette and ornament (`components/rmh-research/rmh-research.css`), and GSAP
  // pinned scenes. None of the main site's tokens or chrome; `lib/rmh-research/__tests__/
  // independence.test.ts` holds it to that.
  // Rebar & Rutabaga: its own banquet site since 2026-12 (owner: each venture is its own site with its own
  // hyperbaroque scheme), drawn from a scoped `--rr-*` group in components/rebar-rutabaga/rebar-rutabaga.css.
  'rebar-rutabaga',
  // The hubs (/ventures, /services): each is the evidence of the fourteen destinations in their own colours and wordmark
  // faces, in scoped `[data-chip]` groups (components/hubs/hubs.css, a test holds every chip to 4.5:1) and two page
  // identities of their own (a drawer of folders, a printed directory). The site tokens have nothing to say about them.
  'hubs',
  // RMHHomes: its own top-level layout route (`app/routes/homes.tsx`) since 2026-12-07, with a ground per page (`--p-*` groups
  // in components/homes/pages/*.css that re-point `--site-*` for the shared controls). It left `_site` and the site contract.
  'homes',
  // RMH Research is listed for its PINNED SCROLL SCENES (a sticky full-viewport frame and
  // scroll-driven keyframes, which the site-tier CSS gates rightly refuse), not for its look:
  // it is drawn in the site's own `--site-*` tokens, flat, and
  // `lib/rmh-research/__tests__/flat.test.ts` holds it to R1 in place of the gates it leaves.
  'rmh-research',
  // The venture microsites' shared effects kit (components/venture-fx/README.md): mechanics only, themed by props,
  // and only ever rendered inside those full-screen sites, each with its own palette. Its few literal colours are
  // neutral defaults a site overrides (a tunnel's ground, a cursor tag's ink).
  'venture-fx',
  // A single-purpose page that pastiches another site's fixed palette. It has
  // no theme to be consistent with — that is the whole point of it.
  'sohumbum',
  // The live activity dossier. It reports on Discord and is drawn in Discord's
  // own greys, blurple and — the part that matters — its four status colours, so
  // a green dot here means what a green dot means in the client. Re-tinting
  // those to the site accent would break the only vocabulary the page relies on
  // its readers already having. Declares its own `--stk-*` group in
  // `components/sohumtracker/sohumtracker.css`.
  'sohumtracker',
  // The games library — a literal Steam palette, flat, in `components/steam/steam.css`
  // (`--stm-*` tokens); no site glass, jelly or `--site-*` surfaces.
  'steam',
  // RMH Med Schools: a full-screen app, in the `--app-*` tier with its own paper palette (`--app-med-*`,
  // `features/medschools/ui/medschools.css`). Owner decision, roadmap item 11 (approved 2026-11-23, moved up and
  // confirmed 2026-11-24): the redesign replaces the site-tier treatment of these pages. The admin UI that used to share
  // `features/medschools/ui/` moved to `components/admin/medschools/` and stays on the site tier.
  'medschools',
]);

/** Top-level route trees that are full-screen experiences, not `_site` pages. */
export const FULLSCREEN_ROUTE_SEGMENTS = new Set([
  'altair',
  'daily',
  'discord',
  'cursed-logic',
  'dream-rift',
  // The games library: `games.tsx` + `games/**` — a directory, not flat
  // `games.community.tsx` files, because the segment is read off the first path part.
  'games',
  // The marathon planner — see the note beside `dunesday` above.
  'dunesday',
  'gabriels-horn',
  'hearthworks',
  'house-always-wins',
  'kowloon-knockout',
  'laundry-sort',
  'neon-driftway',
  'nightrail',
  'rmhbox',
  // RMH Ladder — see the note beside `rmhladder` above.
  'rmhladder',
  'rmhmusic',
  'rmhstudy',
  'rmhtube',
  'rmhtype',
  'slice-it',
  'sohumbum',
  // The live activity dossier — see the note beside `sohumtracker` above.
  'sohumtracker',
  'strategies',
  'signal-forge',
  'synapse-storm',
  'temple-of-joy',
  'vega',
  'velum2099',
  'versecraft',
  'void-breaker',
]);

/**
 * The one site-tier file permitted to name raw palette colours.
 * `/login` renders third-party sign-in buttons, and a provider's mark is its own
 * brand asset: Discord blurple and Google red are not ours to theme. Everything
 * else on that page is on tokens.
 */
export const RAW_COLOR_ALLOW = ['app/routes/login.tsx'];

/** True when a repo-relative `.tsx` path under `components/` or `app/routes/` is held to the `--site-*` contract. */
export function isSiteTier(file) {
  const parts = file.split(/[\\/]/);
  // `features/<id>/ui/...` (redesign A1) is the feature's old `components/<id>/...`.
  if (parts[0] === 'components' || parts[0] === 'features') return !FULLSCREEN_TIER_DIRS.has(parts[1] ?? '');
  // app/routes/<seg>/... or app/routes/<seg>.tsx
  const seg = (parts[2] ?? '').replace(/\.tsx$/, '');
  return !FULLSCREEN_ROUTE_SEGMENTS.has(seg);
}

/**
 * `local/no-raw-palette-color` and `local/no-hardcoded-radius` hold the site tier to its tokens: a colour or a radius
 * typed in by hand does not follow a theme (design.md §2). These are the site-tier files that broke the rules when they
 * were tightened on 2026-11-11 (`white`, `black`, colour literals in arbitrary values, side variants and literal
 * arbitrary radii). The list is a ratchet, like the CSS debt in `design-consistency.test.ts`: entries come OUT when the
 * file is rewritten, they never go in, and a new file is held to the rule from its first line. The value says why the
 * entry is there. `lib/__tests__/deleted-tokens.test.ts` fails when an entry no longer breaks a rule, so the list
 * cannot go stale.
 */
export const PALETTE_BASELINE = {
  'components/blog/ShareButton.tsx': 'not yet moved to tokens',
  'components/create/AnalyticsDashboard.tsx': 'rounded-t-sm chart bars',
  'components/library/LibraryCollections.tsx': 'book-spine radius',
  'app/routes/_site/library/index.tsx': 'book-spine radius',
  'components/party/PhoneControllerHost.tsx': 'not yet moved to tokens',
  'components/rideshare/RideMap.tsx': 'not yet moved to tokens',
  'components/rideshare/RideChat.tsx': 'rounded-br-sm bubble tails',
  'components/rmhcoins/PlinkoGame.tsx': 'the casino keeps its own scheme',
  'features/casino/ui/RouletteTable.tsx': 'the casino keeps its own scheme',
  'components/kaikai-debt/stats/RhythmHeatmap.tsx': 'not yet moved to tokens',
  'components/studio/plugins/FaderControl.tsx': 'app tier: moves under FULLSCREEN_TIER_DIRS',
  'components/shared/ChatPanel.tsx': 'app-tier kit',
  'components/shared/DesktopControlsGate.tsx': 'app-tier kit',
  'components/shared/GameErrorBoundary.tsx': 'app-tier kit',
  'components/shared/GameLoadingFallback.tsx': 'app-tier kit',
  'components/shared/WebGLUnavailable.tsx': 'app-tier kit',
  'components/user-builds/TechBadges.tsx': 'not yet moved to tokens',
  'app/routes/v.$slug.tsx': 'the vibe player',
};

/** Files the class-string rules that run on the WHOLE tree look at (`transition-all`, dead animate classes). */
export const ALL_TIER_FILES = ['components/**/*.tsx', 'features/*/ui/**/*.tsx', 'app/routes/**/*.tsx'];

/** Test and generated files no class-string rule looks at. */
export const CLASS_RULE_IGNORES = ['**/__tests__/**', '**/*.test.tsx'];

/** The full-screen tier as flat-config `ignores`, so site-tier rules skip exactly what `isSiteTier` skips. */
export const FULLSCREEN_IGNORES = [
  ...[...FULLSCREEN_TIER_DIRS].flatMap((d) => [`components/${d}/**`, `features/${d}/**`]),
  ...[...FULLSCREEN_ROUTE_SEGMENTS].flatMap((s) => [`app/routes/${s}/**`, `app/routes/${s}.tsx`]),
];

/** The palette baseline as flat-config `ignores` for the two token rules. */
export const PALETTE_BASELINE_IGNORES = Object.keys(PALETTE_BASELINE);
