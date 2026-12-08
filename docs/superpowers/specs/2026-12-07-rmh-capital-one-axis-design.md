# RMH Capital: "One axis" (ground-up redesign, shared brief for every build agent)

Worktree: `C:/Users/alexp_mqejalg/code/rmh-capital-forward` (branch `claude/rmh-capital-forward`, cut from `origin/main`).
Work only there. Read the repo's `CLAUDE.md` first.

## 1. What the owner asked for

In their words: the site "was recently ruined by a design overhaul. Everything needs to be redesigned from the ground
up"; "fully fleshed out, expensive feeling, well animated, unique and creative"; "pushing the frontiers of interesting
web design"; "make sure that we aren't keeping this gilded design theme, it needs to be modern, like a big fintech
firm"; "it needs to be entirely horizontal scrolling"; "this new design should contain all the former deals and
business of RMH Capital".

So: nothing of the Palazzo survives. No gilt, burgundy, marble, medallions, Roman numerals, Latin mottos, script face,
arches, filigree, doors, rooms, halls or ledgers-as-costume. No Bodoni. The firm is a modern financial platform and its
site reads like one.

## 2. The idea

**RMH Capital reads left to right, like a chart.** The whole site scrolls sideways, and on every page the horizontal
direction means something, stated in the chrome as an axis label:

| Page | What x is |
| --- | --- |
| Home, Businesses | The company arc, first cheque to last sale (the six businesses in stage order) |
| Deals | US dollars on a log scale: every transaction sits at its announced amount, to scale |
| History | Years, 1397 to 2026 |
| Insights | Date published, newest first |
| Article | Pages (the text flows in columns, like an e-reader) |
| Contact | Longitude, west to east (New York, London, Singapore) |
| Deal, Business, Firm, Strategy, Governance, Careers | The page's own sequence (its sections, steps or theses) |

A fixed rail along the bottom is the x-axis: its label, a marker, and a readout of the value under the marker that
updates as the page moves ("$4,300", "1609", "Corporate Banking", "Page 3 of 9"). That rail, the readout and the
tick under every panel are the signature. The humour stays where it has always been, in the data told with a straight
face: a $50 PIPE and a $955 billion merger on one honest log axis, with five empty decades between them.

One material moment, used sparingly: **colour-shifting ink**, the security-printing feature where a numeral changes
colour as the note tilts (emerald to deep blue, as on a euro note). Here the tilt is the scroll: the largest figures
and the arc line shift from emerald to cobalt as they cross the screen. Everything else is flat and quiet.

One typographic idea: **one family at three widths.** Mona Sans has a width axis. Expanded sets display type,
normal sets text, condensed sets axis labels and dense data. On figures the width encodes the order of magnitude:
"$50" is set condensed and "$955 billion" expanded.

## 3. References (SR1)

Found through the Awwwards MCP (search, details and listing previews only; the browser-measurement tools had no
Playwright, so nothing was measured and no timing below is taken from a reference). Nothing from any of them is copied.

- The Lookback (https://tlb.betteroff.studio/) and Gabriel Cuallado (https://gabriel-cuallado.com): took that a whole
  site can run sideways and stay calm. Left their editorial photography and gallery pacing.
- Average House Size by Year (Awwwards slug `average-house-size-by-year`): took a persistent readout that scrubs along
  a scale as the page moves. Left the single-chart format.
- Obys (https://obys.agency/): took one active position driving a counter and metadata elsewhere in the chrome, and
  type at two extremes with little in between. Left the portfolio index and the tiny grey text.
- Sidewave (https://sidewave.it/): took chrome that stays fixed while the content and its tone change per chapter.
  Left the imagery, the chatbot and the colour-graded skies.
- Montfort (https://mont-fort.com/): took that a financial firm can be paced like an editorial piece. Left its
  commodity imagery and 3D.
- Lando Norris (https://landonorris.com/): took the restraint of one accent in one place with monochrome chrome.
  Left the 3D object and the livery.
- Not websites: the optically variable ink and the log scales of printed finance (banknote numerals, chart axes).

## 4. Tokens

All CSS is scoped under `.rmhc-root`; classes are prefixed `rc-`. One scheme (it ignores the site's Day and Night, as
the microsite always has); `color-scheme: light`.

```css
.rmhc-root {
  /* ground */
  --rc-paper: #eef0eb;      /* the page: cool bond paper, not cream */
  --rc-paper-2: #e4e7e0;    /* a panel tint */
  --rc-card: #f8f9f6;       /* raised things: tickets, chips, the menu button */
  --rc-deep: #0a1f1a;       /* the deep tone: the Deals axis, the footer, the menu */
  --rc-deep-2: #102a23;
  /* ink */
  --rc-ink: #0b1411;        /* text */
  --rc-ink-2: #44504a;      /* secondary text (7.4:1 on paper) */
  --rc-ink-3: #5f6b64;      /* ticks, axis text (4.8:1 on paper): the lightest text allowed */
  --rc-line: #c8cec5;       /* hairlines (decorative only) */
  --rc-line-strong: #7b867f;/* control borders (3:1 on paper) */
  /* on deep */
  --rc-on-deep: #eef0eb;
  --rc-on-deep-2: #a9b8b0;  /* 8:1 on deep */
  --rc-line-deep: #2a433a;
  --rc-line-deep-strong: #6f867c;
  /* the colour-shifting ink */
  --rc-emerald: #0a6b4a;    /* 5.6:1 on paper */
  --rc-teal: #0a6480;
  --rc-cobalt: #1b3fd6;     /* 6.6:1 on paper */
  --rc-mint: #6fe3b5;       /* the same ink on the deep tone */
  --rc-sky: #8fb0ff;
  /* the marker and anything "live" (never text, always with a shape or label too) */
  --rc-signal: #e8430a;
  /* metrics */
  --rc-top: 60px;           /* top bar */
  --rc-rail: 68px;          /* bottom axis rail */
  --rc-h: calc(100svh - var(--rc-top) - var(--rc-rail));  /* the panel height: size display type from this */
  --rc-pad: clamp(20px, 3.2vw, 56px);
  --rc-mark: 30vw;          /* where the marker sits, from the inline start */
  --rc-read: min(34rem, calc(100vw - 2 * var(--rc-pad)));  /* a reading column */
  --rc-col: min(19rem, 78vw);                              /* a list column */
  --rc-ease: cubic-bezier(0.22, 0.8, 0.2, 1);
  --rc-dir: 1;              /* -1 under [dir='rtl'], for transforms */
}
@media (max-width: 819px) { .rmhc-root { --rc-top: 52px; --rc-rail: 56px; --rc-mark: 22vw; } }
```

Every text pair holds 4.5:1; check any new pair. `--rc-signal` and the hairline are never text. Shifting-ink text is
only ever large (display sizes) and both of its end colours pass on the ground it sits on.

**Type: Mona Sans only** (`font-family: 'Mona Sans', ui-sans-serif, system-ui, sans-serif`; already vendored and
generated: `app/fonts/rmh-capital.css`, weight 200 to 900, `font-stretch` 75% to 125%). Use `font-stretch` and
`font-weight`, never `font-variation-settings`.

| Class | Width / weight | Size / line | Use |
| --- | --- | --- | --- |
| `rc-t-mega` | 112% / 560, tracking -0.035em | `clamp(4rem, calc(var(--rc-h) * 0.26), 13rem)` / 0.9 | The one-line home headline (wide screens only) |
| `rc-t-display` | 118% / 560, -0.03em | `clamp(2.5rem, calc(var(--rc-h) * 0.13), 6rem)` / 0.95 | A page's `h1` |
| `rc-t-title` | 110% / 560, -0.02em | `clamp(1.5rem, calc(var(--rc-h) * 0.06), 2.5rem)` / 1.05 | A panel's `h2` |
| `rc-t-head` | 105% / 600, -0.01em | 1.125rem / 1.25 | An item's `h3` |
| `rc-t-body` | 100% / 400 | 1.0625rem / 1.55 | Text; never wider than `--rc-read` |
| `rc-t-small` | 100% / 450 | 0.875rem / 1.45 | Secondary text |
| `rc-t-axis` | 82% / 520, 0.01em, `tabular-nums` | 0.8125rem / 1.2 | Ticks, the rail, dates, data labels. Sentence case |
| `rc-t-figure` | by magnitude / 560, -0.03em, `tabular-nums lining-nums` | set by the component | Amounts and counts |

Nothing is smaller than 13px. No all-caps labels, no letterspaced eyebrows above headings, no "01 / 02" numbering
unless the content is a real sequence (the hiring steps, the theses, the stages are). No arrow glyph typed into link
text: the `Cta` component draws its own. Links in running text are underlined.

Shape: controls and chips are pills (`border-radius: 999px`); tickets and form fields are 14px; nothing else is boxed.
Groups are separated by space and by the 1px vertical rule between list columns. One soft shadow exists, under a ticket
(`0 1px 0 rgb(11 20 17 / 0.04), 0 12px 32px -18px rgb(11 20 17 / 0.28)`). No textures, no noise, no gradients other
than the shifting ink and the arc.

## 5. How the page is built: the tape

Everything is native. The document never scrolls; one element does, sideways.

```
.rmhc-root (100svh, overflow-x: clip, grid: top bar / tape)
  a.skip-link
  header.rc-top            fixed bar: wordmark, primary links, Menu button
  main#main
    div.rc-tape            (rendered by each page through <Tape>)
      div.rc-scroller      overflow-x: auto; overflow-y: hidden; block-size: 100%; the ONLY scroll container
        div.rc-track       display: flex; inline-size: max-content; block-size: 100%
          section.rc-panel ...   each panel: block-size 100%, its own inline-size, a tick at its foot
          footer.rc-panel ...    the site footer is the last panels of every track
      div.rc-rail          the x-axis: label, marker + readout, back/forward buttons
```

Files (all under `components/rmh-capital/`):

- `tape/Tape.tsx`: `<Tape axis={{ label: string, readout?: (x: number) => string }} footer?={boolean}>`. Renders the
  scroller, the track (children, then `<SiteFooter />` unless `footer={false}`) and the rail.
- `tape/Panel.tsx`: `<Panel id? tick? x? stop? tone? size? className? as? labelledBy? label?>`.
  - `tick`: the label printed at the panel's foot, at its inline-start edge, on the axis. Also the readout when the
    panel is under the marker and the page gave no `readout` function.
  - `x`: a number, the axis value at the panel's inline-start edge. With `axis.readout`, the rail interpolates `x`
    between consecutive panels at the marker and prints `readout(x)`.
  - `stop`: the rail's back/forward buttons, PageUp/PageDown and Space move between stops. Default true for panels
    with an `id` or a `tick`.
  - `tone`: `'paper'` (default), `'tint'`, `'deep'`.
  - `size`: `'lead'` (min 72vw, the page's opening), `'read'` (`--rc-read` plus padding), `'col'` (`--rc-col`),
    `'screen'` (100vw), `'auto'` (default: as wide as its content).
- `tape/useTape.ts`: the behaviour (below). `tape/tape-math.ts`: its pure maths, unit-tested.
- `tape/gsap.ts`: `gsap` (and nothing else registered unless needed). GSAP is used for the wheel tween, the menu and
  the home load sequence only. **No `requestAnimationFrame` anywhere in this folder** (the repo's frame-loop gate
  would need an allowlist entry); scroll handlers write styles directly, and tweens go through GSAP.
- `chrome/TopBar.tsx`, `chrome/Menu.tsx`, `chrome/SiteFooter.tsx`, `chrome/Rail.tsx`.
- `ui/`: `CapLink`, `Cta`, `Figure`, `Ticket`, `Columns`/`Column`, `Prose`, `Quote`, `SatireNotice`, `ArcSegment`.
- `content/`: unchanged data (`businesses.ts`, `deals.ts`, `insights.ts`, `t.ts`). `EmblemKind` moves into
  `content/t.ts` as a plain string union so the data keeps its field; nothing draws emblems any more.
- `styles/`: `rmh-capital.css` at the folder root stays the one linked sheet and `@import`s `styles/core.css`,
  `styles/chrome.css`, `styles/ui.css`, `styles/motion.css` and one sheet per page (`styles/home.css`,
  `styles/deals.css`, ...). Each page agent writes only its own page sheet. `rmh-capital.css` itself must keep the
  literal text `overflow-x:clip` (on `.rmhc-root`) and `env(safe-area-inset-top,0px)` (the skip link).

### Behaviour (`useTape`)

- **Wheel.** On the scroller, a non-passive `wheel` listener: when `|deltaY| > |deltaX|` and no vertically scrollable
  ancestor of the target (inside the scroller) can take it, `preventDefault()` and move a target `scrollLeft` by
  `deltaY` (times `--rc-dir`), clamped, then tween a proxy to it with GSAP (`duration 0.5, ease 'power3.out',
  overwrite`) writing `scroller.scrollLeft`. Horizontal wheel and trackpad swipes are left to the browser. A native
  `scroll` with no tween running resyncs the target. `ctrlKey` (pinch zoom) is never touched.
- **Keys** (on the root, ignored inside inputs, textareas, selects, contenteditable and with modifiers): ArrowRight
  and ArrowDown forward 160px, ArrowLeft and ArrowUp back, PageDown and Space to the next stop, PageUp and Shift+Space
  to the previous stop, Home and End to the ends. Mirrored under RTL.
- **Touch.** Native horizontal panning with momentum. On coarse pointers the scroller has
  `scroll-snap-type: x proximity` and stops have `scroll-snap-align: start`.
- **Focus, find-in-page and `#hash` links** are the browser's own: tabbing to a link in a later panel scrolls to it.
  On mount, if `location.hash` names an element in the track, scroll it to the marker.
- **The rail.** On `scroll` (passive, no frame loop) find the panel under the marker and write the readout text and
  `--rc-progress` (0 to 1) on the tape element. Server HTML prints the first panel's readout, so there is no flash.
  The readout is `aria-hidden` (it is a visual echo of headings that are already in the page).
- **RTL.** The track mirrors by itself (`dir`); the maths uses the sign of `getComputedStyle(scroller).direction`.
- **Reduced motion** (`prefers-reduced-motion: reduce` or `html[data-jelly-motion='still']`): the layout is the
  same (sideways is layout, not motion); the wheel and keys move instantly with no tween; no scroll-driven animation,
  no view transition, no load sequence. Nothing is ever hidden waiting for motion.
- **No JavaScript:** a sideways page with a native scrollbar and complete content.
- **Height.** Panels are `block-size: 100%`. Nothing may need more height than `--rc-h` at 1280x620, 1280x800 and
  390x844. Lists run along the axis as columns (one item per column, a 1px rule between) instead of stacking; long
  prose is split one paragraph per reading column. As a last resort a panel is `overflow-y: auto`, and the wheel
  handler lets such a panel scroll vertically when it really overflows.

### Motion (`styles/motion.css`), all optional layers

Scroll-driven and declarative first, inside
`@supports (animation-timeline: view()) { @media (prefers-reduced-motion: no-preference) { ... } }` and switched off
under `html[data-jelly-motion='still']`. The subject's nearest scroll container is the scroller, so
`animation-timeline: view(inline)` just works, in both directions.

- `.rc-shift`: the colour-shifting ink. `background: linear-gradient(100deg, emerald, teal, cobalt)` at
  `background-size: 300% 100%`, clipped to the text (`background-clip: text; color: transparent`) with a solid
  `color: var(--rc-emerald)` fallback when unsupported, `background-position` animated across `cover 0% cover 100%`.
  On the deep tone the stops are mint and sky.
- `.rc-enter`: a `clip-path: inset()` wipe from the inline end over `entry 0% entry 70%`. Never on text a reader
  needs before it finishes; the base (no-support) state is fully visible.
- `.rc-drift`: a small inline translate (`calc(var(--rc-drift, 4vw) * var(--rc-dir))` to 0) across `cover`, for depth.
- `.rc-widen`: `font-stretch` 78% to 118% across `entry 0% cover 45%`. Short display lines only (it reflows).
- `.rc-draw`: an SVG path with `pathLength="1"`, `stroke-dashoffset` 1 to 0 across `entry 10% cover 60%`.
- **Page changes** use the View Transitions API: `CapLink` passes `viewTransition` to the router's `Link`. The old
  page slides out toward the inline start and the new one in from the inline end (360ms, `--rc-ease`); the top bar and
  the rail have their own `view-transition-name` and stay put. A deal's amount and a business's name carry a
  `view-transition-name` (`rc-deal-<id>`, `rc-biz-<id>`) on the list and on the detail page, so they travel. A name
  appears at most once per page.
- **Home load sequence** (GSAP, once, wide screens, not under reduced motion): the headline's words rise from a mask
  in 60ms steps. The server HTML is the finished state and nothing is hidden in it.
- Hover and focus: a `Cta`'s arrow slides 4px; a menu row widens (`font-stretch` 100% to 125%, 240ms); a ticket lifts
  2px. Nothing else.

## 6. Chrome

- **Top bar**: the wordmark "RMH Capital" with a small mark (an axis corner with one tick, drawn inline as SVG), the
  primary links (Our Firm, Businesses, Deals, Insights, Careers, Contact; existing keys), and a "Menu" pill. Under
  820px: wordmark and Menu only. The current page's link carries `aria-current="page"` and a 2px underline.
- **Menu**: a full-screen overlay on the deep tone listing every page as a large row with that page's axis on the
  right in `rc-t-axis` ("US dollars, log scale"). `role="dialog"`, `aria-modal`, focus moves in and returns to the
  button, Escape closes, the rest of the page is not reachable while it is open. Rendered only while open.
- **Rail**: inline start, the axis label ("x" then the label, e.g. "x  US dollars, log scale"); at `--rc-mark` a 2px
  `--rc-signal` marker with the readout in a `--rc-card` pill above it; inline end, two round buttons, "Back" and
  "Forward" (44px, `aria-label`s, disabled at the ends), and the stop count ("3 / 11"). The marker has a shape (a small
  triangle) as well as its colour.
- **Footer**: the last panels of every track, on the deep tone: the wordmark very large in `rc-shift`; the link groups
  running along the axis (Firm, Record, Connect; existing keys, including the Operating Atlas link
  `/rmh-capital-board-book.html`); the disclaimer; the copyright line; the back link to RMH Studios.
- **Skip link** first in the root, visible on focus. Focus ring everywhere:
  `outline: 2px solid var(--rc-ink); outline-offset: 3px` (`--rc-on-deep` on the deep tone); never removed.
- Touch targets are at least 44 by 44px.

## 7. The pages

Every page: exactly one `h1`; server HTML complete and readable (no inline `opacity: 0` or `visibility: hidden`, no
`inert`, no class `is-pinned`); every string through `t()`; the satire notice on every page that names a transaction;
people and titles exactly as `docs/people.md` has them; nobody forecasts anything; no invented numbers (every figure
shown already exists in the content modules or the locale file).

- **Home** (`HomePage`, default export). Axis "The company arc".
  1. Lead. On wide screens (min-width 820px and min-height 560px) the `h1` "Capital, advisory, and intelligence across
     the full company arc" is one line in `rc-t-mega rc-shift` running to the right for several screens; beneath it,
     spaced along the same stretch: the firm statement (`firm-heading`, `firm-p1`, `firm-p2`), the two CTAs, and the
     four figures (6 businesses; 20+ markets; $955 billion; $35 million). On narrow screens the `h1` wraps in a
     `screen` panel and the rest follow as panels.
  2. The arc: six stations in stage order (venture-capital, corporate-banking, investment-banking, markets,
     management-consulting, private-equity), one `col`-ish panel each: the motto as the tick, name and alias, the
     one-line description, a link to the business. One continuous line rises through all six (`ArcSegment` per panel
     from `ui/arc-math.ts`, emerald at the first station to cobalt at the last, drawn with `.rc-draw`).
  3. Transactions: the four deals as tickets (each a link to its page), the satire notice, and a `Cta` to Deals
     ("See them to scale").
  4. The latest four insights as columns, and a link to all.
  5. Strategy, History, Governance: three links with one line each.
  6. Careers close.
- **Deals** (`DealsPage`). Axis "US dollars, log scale", `readout` formats `10 ** x` ("$4,300", "$35 million",
  "$1.2 billion", "$6.4 trillion"; units from the existing `tomb-unit-*` / `amount-unit-trillion` keys). Tone deep.
  1. Lead: `h1` "Transactions", the lede, one sentence saying what the axis is.
  2. Thirteen decade panels, `x` = 0 to 12 ($1 to $1 trillion and on to $10 trillion), equal width
     (`clamp(20rem, 42vw, 40rem)`; 78vw under 820px), ticks "$1", "$10", ..., "$1 trillion", "$10 trillion". Each deal
     is a `Ticket` with `id="<dealId>"` placed at its true position (`log10(amount)`: 50; 35e6; 225e6; 955e9),
     alternating between an upper and a lower lane so neighbours never collide. Other published figures sit on the
     axis as small annotations at their true positions (RMH Studios' $5 billion market value; the $1 to $20 billion
     band of Markets' clients as a bracket; the $6.4 trillion combined equity value). In the empty stretch between
     $100 and $10 million, one line: "No transactions in this range."
  3. The deal book as a real `<table>` (Announced, Transaction, Amount, Our role), newest first.
  4. Close CTA and the satire notice.
- **Deal** (`DealPage({ id })`). Axis "The transaction". Lead (`h1` heading, the announced line, the amount as a giant
  `Figure`), the lede and body (a reading column each), figures, ownership (when present: one bar split to scale,
  85 / 15), terms (a column per term), timetable (when present: steps along the axis), roles (a column per role, desks
  listed), the quote, the record line and fine print, the satire notice, the other transactions as tickets.
- **Businesses** (`BusinessesPage`). Axis "The company arc". Lead, then the six stations (`id="<businessId>"` each)
  in stage order with the arc line, fuller than on Home (lede, figures, an "Enter" link), the arc copy
  (`hb-biz-arc-*`), the close CTA.
- **Business** (`BusinessPage({ id })`). Axis: the business's name. Lead (name as `h1`, alias, motto, the short line),
  lede, the three rules (a reading column each), capabilities (a column each), figures, hand-offs (three columns),
  the leader's quote, previous and next business (`rel="prev"` and `rel="next"`), close CTA.
- **Firm**, **Strategy**, **Governance**, **Careers**: Lead, then their existing sections as panels. Strategy: one
  panel per thesis (title, claim, what it commits the firm to, what would prove it wrong), the equity allocation as one
  bar split to scale (34 / 28 / 22 / 8 / 6 / 2) with a real `<table>` beside or beneath it, the five refusals as
  columns. Governance: the chain of who decides and who can say no as four stages along the axis; the three rules; the
  ten officers and six heads as columns (name, title exactly as written, remit). Firm: the three connectors drawn as
  three parallel lines that run through three panels, each named with its owner. Careers: the four hiring steps as a
  real sequence along the axis.
- **History** (`HistoryPage`). Axis "Years", `readout` prints the interpolated year. Six beats at 1397, 1494, 1609,
  1933, 1999 and 2010, then "our record" 2023 to 2026. The year is the big figure of each panel.
- **Insights** (`InsightsPage`). Axis "Published, newest first". Lead, the category chips (links that filter), the
  fifteen articles as columns (date as the tick, category, title, dek, author, minutes), the close.
- **Article** (`ArticlePage({ slug })`). Axis "Pages". The track itself is a CSS multi-column container
  (`column-width: var(--rc-read); column-fill: auto; block-size: 100%`), so the article paginates sideways with no
  script: the title block is the first column, then the sections, the pull quote, the related link, the notice, the
  next article and the footer, each `break-inside: avoid` where it should be. The rail prints "Page n of m".
- **Contact** (`ContactPage({ initialType })`). Axis "Longitude, west to east". Lead, the three offices in that
  order with their local time (filled in after mount; the server prints the city and its time zone name only), the
  inquiry routes, then the form (a native `<select>` whose server HTML has the `selected` option).
- **Status** (`CapitalNotFoundPage`, `CapitalErrorPage`). Not found: `h1` "Off the chart." with links home and to the
  letters. Error: says what happened and offers "Try again".

## 8. Contracts that fail the build if broken

- Keep every route file, `lib/rmh-capital/{ids,meta,sitemap}.ts` and the page components' export names and props.
- Under `components/rmh-capital/` never import `@/components/(ui|shell|feed|site|shared)/` or `@/hooks/`, and never
  write `var(--site-`. Imports from `@/lib/...` and `@/components/venture-fx` are allowed.
- Strings: `const { t } = useTranslation('c-rmh-capital')`, literal key, literal `defaultValue`. **Reuse an existing
  key only with its exact existing English text** (`locales/en/c-rmh-capital.json`); any new or changed wording is a
  new key with the prefix `ax-<page>-` (`ax-chrome-` for chrome). Do not run `pnpm i18n:extract`; the controller runs
  it once. Rewrite anything that speaks the Palazzo's language (rooms, doors, halls, strongbox, Latin, "reading room")
  under a new key, in the firm's voice: short, declarative, unshowy, faintly severe (`docs/people.md` section 4;
  `design.md` section 6).
- Logical properties only (`margin-inline-start`, `inset-inline-end`, `padding-block`), so Arabic mirrors.
- Tests live in `components/rmh-capital/__tests__/` (`pages.test.tsx`, `content.test.ts`); a page agent runs
  `node node_modules/vitest/vitest.mjs run components/rmh-capital` and `node node_modules/typescript/bin/tsc -b`
  (pnpm cannot run on this machine). Do not commit.
- No new runtime dependency. No new file under `public/`.
