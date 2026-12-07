package status

// The one stylesheet for the redesigned surfaces, inlined in every document
// (so the page loads nothing but itself), after the @font-face for the single
// embedded face (embed.go).
//
// Rules this sheet keeps, because a test or a reader depends on them:
//   - Two palettes in ONE declaration with light-dark(); `color-scheme` follows
//     the OS unless html[data-theme] pins Day or Night.
//   - State is never colour alone: shape (symbols.go), the word, and for strips
//     height and pattern. Colour tokens only reach text at 4.5:1 or more
//     (TestContrastTokens reads the pairs below).
//   - Logical properties only (inline-start/end, block-start/end). Symbols and
//     the strips' own geometry are never mirrored.
//   - No radius, no shadow, no blur, nothing that moves at rest.
//
// Block comments only: CSS has no // comments (TestInlineAssetsAreWellFormed).

var dashboardCSS = rcbFace + dashboardStyle

const dashboardStyle = `
/* ═══ Palette: Day and Night in one declaration ═══════════════════════════ */
:root {
  color-scheme: light dark;
  --bg: light-dark(#F4F1E8, #0C171E);
  --surface: light-dark(#FBF9F3, #13222B);
  --ink: light-dark(#13202A, #E8EEF1);
  --muted: light-dark(#46535D, #A3B1BA);
  --ctrl: light-dark(#6B7780, #6F8591);
  --rule: light-dark(#C9C4B3, #2B3C47);
  --accent: light-dark(#0B5A91, #6CB6F0);
  --ok: light-dark(#0E6B4F, #5FD3A6);
  --warn: light-dark(#8A5200, #F0B24A);
  --down: light-dark(#B42318, #FF8A7A);
  --maint: light-dark(#1D5FA6, #7DB8F5);
  --unk: light-dark(#5A6670, #9AA8B1);
  --band-down: light-dark(#B42318, #7A1A12);
  --band-down-ink: light-dark(#FFFFFF, #FFF1EE);
  --band-maint: light-dark(#1D5FA6, #7DB8F5);
  --band-maint-ink: light-dark(#FFFFFF, #0C171E);
  --band-warn: light-dark(#F2C14E, #F0B24A);
  --band-warn-ink: #13202A;
  --sans: "Radio Canada Big", "RCB fallback", system-ui, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif;
  --ease: cubic-bezier(0.2, 0, 0, 1);
}
html[data-theme='light'] { color-scheme: light; }
html[data-theme='dark'] { color-scheme: dark; }
/* Each surface scopes its own ground and link accent; state colours, symbols
   and the focus ring are the shared thread. */
body[data-surface='station'] {
  --bg: light-dark(#E6EFEC, #0B1A1A);
  --surface: light-dark(#F1F7F5, #102525);
  --rule: light-dark(#BCCDC8, #25403F);
  --accent: light-dark(#0F5E5A, #6FD0C8);
}

/* ═══ Base ═════════════════════════════════════════════════════════════════ */
*, *::before, *::after { box-sizing: border-box; }
html { font-size: 106.25%; background: var(--bg); -webkit-text-size-adjust: 100%; text-size-adjust: 100%; }
body {
  margin: 0; min-block-size: 100vh; background: var(--bg); color: var(--ink);
  font: 400 1rem/1.55 var(--sans); font-kerning: normal; text-rendering: optimizeLegibility;
}
h1, h2, h3, h4, p, ul, ol, dl, dd, figure { margin: 0; }
ul, ol { padding: 0; list-style: none; }
a { color: var(--accent); text-underline-offset: 0.18em; text-decoration-thickness: 1px; }
a:hover { text-decoration-thickness: 2px; }
p { text-wrap: pretty; max-inline-size: 62ch; }
small, .t13 { font-size: 0.765rem; line-height: 1.4; }
time { font-variant-numeric: lining-nums proportional-nums; }
td, th { font-variant-numeric: tabular-nums lining-nums; }
.num { font-variant-numeric: lining-nums proportional-nums; }
code { font: 0.85em/1.4 ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; overflow-wrap: anywhere; }
kbd { font: 600 0.85em var(--sans); padding: 0.05rem 0.4rem; border: 1px solid var(--ctrl); border-block-end-width: 2px; }
:focus-visible { outline: 3px solid var(--accent); outline-offset: 2px; box-shadow: 0 0 0 5px var(--bg); }
.sr-only { position: absolute; inline-size: 1px; block-size: 1px; margin: -1px; padding: 0; overflow: hidden; clip: rect(0, 0, 0, 0); white-space: nowrap; border: 0; }
.skip { position: absolute; inset-inline-start: 0.75rem; inset-block-start: -4rem; z-index: 50; padding: 0.75rem 1rem; background: var(--surface); color: var(--ink); border: 1px solid var(--ctrl); }
.skip:focus { inset-block-start: 0.5rem; }
.wrap { max-inline-size: 76rem; margin-inline: auto; padding-inline: clamp(1rem, 4vw, 2rem); }
html:not(.js) [data-js] { display: none !important; }
[data-hidden] { display: none !important; }
.dim { color: var(--muted); }

/* ═══ Symbols ══════════════════════════════════════════════════════════════ */
.sym { inline-size: var(--sz, 1.5rem); block-size: var(--sz, 1.5rem); flex: none; color: var(--st, currentColor); overflow: visible; vertical-align: -0.3em; }
.sym { --halo: var(--bg); }
[data-status='up'] { --st: var(--ok); }
[data-status='degraded'] { --st: var(--warn); }
[data-status='down'] { --st: var(--down); }
[data-status='maintenance'] { --st: var(--maint); }
[data-status='unknown'] { --st: var(--unk); }
.sym.reissue { animation: reissue 360ms var(--ease); }
@keyframes reissue { from { clip-path: inset(0 100% 0 0); } to { clip-path: inset(0 0 0 0); } }

/* ═══ Topbar and issue line ════════════════════════════════════════════════ */
.topbar { border-block-end: 1px solid var(--rule); }
.topbar .wrap { display: flex; flex-wrap: wrap; align-items: center; gap: 0 1.25rem; min-block-size: 3.5rem; }
.brand { display: inline-flex; align-items: baseline; gap: 0.5rem; min-block-size: 2.75rem; align-items: center; color: var(--ink); text-decoration: none; font-weight: 700; font-size: 1.0625rem; letter-spacing: -0.01em; }
.brand span { font-weight: 400; color: var(--muted); }
.brand b { font-weight: 700; }
.tools { margin-inline-start: auto; display: flex; flex-wrap: wrap; gap: 0 0.25rem; align-items: center; }
.tbtn, .disp > summary {
  display: inline-flex; align-items: center; justify-content: center; min-block-size: 2.75rem; min-inline-size: 2.75rem; padding-inline: 0.7rem;
  font: 600 0.882rem/1 var(--sans); color: var(--ink); background: transparent; border: 1px solid transparent; cursor: pointer; list-style: none;
}
.tbtn:hover, .disp > summary:hover { border-color: var(--ctrl); }
.tbtn[aria-pressed='true'] { border-color: var(--ctrl); }
.disp { position: relative; }
.disp > summary::-webkit-details-marker { display: none; }
.disp[open] > summary { border-color: var(--ctrl); }
.pop { position: absolute; inset-inline-end: 0; inset-block-start: 100%; z-index: 20; min-inline-size: 13rem; padding: 0.5rem; background: var(--surface); border: 1px solid var(--ctrl); }
.pop .tbtn { inline-size: 100%; justify-content: flex-start; }
.issue { display: flex; flex-wrap: wrap; align-items: baseline; gap: 0 0.5ch; min-block-size: 2.5rem; padding-block: 0.4rem; font-size: 0.882rem; color: var(--muted); border-block-end: 1px solid var(--rule); max-inline-size: none; }
.issue b { color: var(--ink); font-weight: 600; }
.issue__js:empty { display: none; }
.issue [data-countdown-refresh]:empty, .issue [data-live-indicator]:empty { display: none; }

/* ═══ First screen: verdict, warnings sentence, sky row ════════════════════ */
.first { padding-block: 2.25rem 0.5rem; }
.first__grid { display: grid; grid-template-columns: minmax(0, 1fr); }
.verdict { padding-block: 0.25rem 1.5rem; }
html[data-status='down'] .first { background: var(--band-down); color: var(--band-down-ink); }
html[data-status='maintenance'] .first { background: var(--band-maint); color: var(--band-maint-ink); }
html[data-status='down'] .first .sym, html[data-status='maintenance'] .first .sym { color: inherit; }
html[data-status='down'] .first .sym, html[data-status='maintenance'] .first .sym { --halo: transparent; }
.verdict__in { position: relative; }
.verdict__h1 {
  position: relative; font-weight: 600; font-size: clamp(2.75rem, 1.2rem + 6vw, 4.94rem); line-height: 0.98; letter-spacing: -0.025em;
  text-wrap: balance; max-inline-size: 14ch; font-feature-settings: 'kern', 'liga';
}
html[data-status='degraded'] .verdict__h1 { border-block-end: 8px solid var(--warn); padding-block-end: 0.12em; max-inline-size: none; }
.verdict__h1 .sym { display: none; }
.lede { margin-block-start: 1.1rem; font-size: 1.353rem; line-height: 1.35; max-inline-size: 36ch; text-wrap: pretty; }
.lede > span { display: block; }
.lede > span + span { margin-block-start: 0.35rem; }
.verdict .urgent { display: none; }
.urgent { display: flex; align-items: center; gap: 0.75rem; min-block-size: 2.75rem; padding-block: 0.25rem; padding-inline: clamp(1rem, 4vw, 2rem); font-size: 0.941rem; background: var(--band-warn); color: var(--band-warn-ink); border-inline-start: 6px solid var(--band-warn-ink); max-inline-size: none; }
.urgent b { font-variant-caps: all-small-caps; letter-spacing: 0.06em; font-size: 0.82rem; }
.urgent a { color: inherit; }
.urgent button { margin-inline-start: auto; }

.sky { display: grid; grid-template-columns: repeat(auto-fill, minmax(4.5rem, 1fr)); gap: 0 0.25rem; margin-block-start: 1.75rem; padding-block-end: 1.75rem; }
.sky__item { min-inline-size: 0; }
.sky__link { display: flex; flex-direction: column; align-items: center; text-align: center; gap: 0.25rem; min-block-size: 2.75rem; padding-block: 0.25rem; color: var(--ink); text-decoration: none; font-size: 0.765rem; line-height: 1.25; }
.sky__link:hover .sky__name { text-decoration: underline; }
.sky .sym { --sz: 3rem; }
.sky__item--dip .sky__link { margin-block-start: 14px; }
.sky__item--deep .sky__link { margin-block-start: 28px; }
.sky__name { overflow-wrap: break-word; max-inline-size: 100%; }
.sky__dur { color: var(--muted); font-variant-numeric: proportional-nums; }
.sky__more { align-self: center; padding-inline: 0.5rem; font-size: 0.882rem; color: var(--muted); }

.warns { display: grid; gap: 0.75rem; margin-block: 0 0.5rem; max-inline-size: 48rem; }
.bull { display: grid; grid-template-columns: auto 1fr; gap: 0.15rem 0.85rem; padding: 1rem 1.25rem; background: var(--surface); border: 1px solid var(--ctrl); border-inline-start: 6px solid var(--st); }
.bull .sym { --sz: 1.75rem; margin-block-start: 0.2rem; grid-row: 1 / span 4; }
.bull > :not(.sym) { grid-column: 2; }
.bull__label { font-variant-caps: all-small-caps; letter-spacing: 0.06em; font-size: 0.82rem; font-weight: 600; color: var(--muted); }
.bull__name { font-weight: 700; }
.bull__line { font-size: 0.941rem; }
.bull__line.dim { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.bull a { display: inline-flex; align-items: center; min-block-size: 2.75rem; }
.bull__more { color: var(--muted); }

/* ═══ Page grid: rail and sections ═════════════════════════════════════════ */
.page { padding-block-end: 4rem; }
.cols { display: block; }
.rail { margin-block-start: 1.5rem; font-size: 0.941rem; }
.rail ul { display: flex; gap: 0.25rem; overflow-x: auto; scroll-snap-type: x proximity; padding-block-end: 0.25rem; }
.rail li { flex: none; scroll-snap-align: start; }
.rail a { display: inline-flex; align-items: center; min-block-size: 2.75rem; padding-inline: 0.7rem; color: var(--ink); text-decoration: none; border: 1px solid var(--rule); white-space: nowrap; }
.rail a:hover { border-color: var(--ctrl); }
.rail ul ul { display: none; }
.rail__h { display: none; }
.sec { margin-block-start: 3rem; padding-block-start: 1rem; border-block-start: 1px solid var(--rule); content-visibility: auto; contain-intrinsic-size: auto 40rem; }
.sec > h2, .sec__h { font-size: 1.824rem; line-height: 1.15; font-weight: 600; letter-spacing: -0.01em; text-wrap: balance; }
.sec__note { margin-block-start: 0.5rem; color: var(--muted); font-size: 0.941rem; }
.more { margin-block-start: 1rem; font-size: 0.941rem; }
.more a { display: inline-flex; align-items: center; min-block-size: 2.75rem; }

/* ═══ Toolbar ══════════════════════════════════════════════════════════════ */
.toolbar { display: flex; flex-wrap: wrap; align-items: center; gap: 0.25rem 1.25rem; margin-block-start: 1rem; }
.seg { display: inline-flex; border: 1px solid var(--ctrl); }
.seg input { position: absolute; opacity: 0; inline-size: 1px; block-size: 1px; }
.seg label { display: inline-flex; align-items: center; min-block-size: 2.75rem; padding-inline: 0.9rem; font-size: 0.882rem; font-weight: 600; cursor: pointer; color: var(--ink); }
.seg label + input + label, .seg label + label { border-inline-start: 1px solid var(--ctrl); }
.seg input:checked + label { background: var(--ink); color: var(--bg); }
.seg input:focus-visible + label { outline: 3px solid var(--accent); outline-offset: 2px; box-shadow: 0 0 0 5px var(--bg); position: relative; }
.tick { display: inline-flex; align-items: center; gap: 0.5rem; min-block-size: 2.75rem; font-size: 0.882rem; font-weight: 600; cursor: pointer; }
.tick input { inline-size: 1.25rem; block-size: 1.25rem; margin: 0; accent-color: var(--ink); }
.field { display: inline-flex; align-items: center; min-block-size: 2.75rem; }
.field input, .field select { min-block-size: 2.75rem; font: 400 0.941rem var(--sans); color: var(--ink); background: var(--surface); border: 1px solid var(--ctrl); padding-inline: 0.7rem; border-radius: 0; }
.field input { min-inline-size: 12rem; }
.keyrow { display: flex; flex-wrap: wrap; gap: 0.5rem 1.25rem; margin-block-start: 0.5rem; font-size: 0.765rem; color: var(--muted); }
.keyrow span { display: inline-flex; align-items: flex-end; gap: 0.4rem; min-block-size: 1.25rem; }
.keyrow .keybar { inline-size: 7px; block-size: 18px; }
.empty { margin-block-start: 1rem; max-inline-size: none; }
.empty button { margin-inline-start: 0.5rem; }
.linkish { font: inherit; color: var(--accent); background: none; border: 0; padding: 0; text-decoration: underline; cursor: pointer; text-underline-offset: 0.18em; }
.btn { display: inline-flex; align-items: center; justify-content: center; min-block-size: 2.75rem; padding-inline: 1rem; font: 600 0.882rem var(--sans); color: var(--ink); background: transparent; border: 1px solid var(--ctrl); cursor: pointer; }
.btn:hover { background: var(--surface); }

/* ═══ Barograph strips: height is availability ═════════════════════════════ */
.strip, .cal__grid { --h: 28px; }
.strip { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); grid-template-rows: var(--h); gap: 1px; align-items: end; }
.bar, .keybar { display: block; min-inline-size: 0; block-size: 100%; background: var(--ok); }
[data-b='empty'], [data-k='empty'] { block-size: 2px; background: var(--unk); }
[data-b='blip'], [data-k='blip'] { border-block-start: 5px solid transparent; background-clip: padding-box; }
[data-b='degraded'], [data-k='degraded'] { block-size: 58%; background: repeating-linear-gradient(135deg, var(--warn) 0 2px, transparent 2px 4px); border-block-start: 2px solid var(--warn); }
[data-b='down'], [data-k='down'] { block-size: 24%; background: var(--down); }
[data-b='maint'], [data-k='maint'] { background: repeating-linear-gradient(45deg, var(--maint) 0 1px, transparent 1px 4px), repeating-linear-gradient(-45deg, var(--maint) 0 1px, transparent 1px 4px); outline: 1.5px solid var(--maint); outline-offset: -1.5px; }
[data-b='pad'] { visibility: hidden; }
[data-range='days'] { display: none; }
html[data-hist='days'] [data-range='hours'], body:has(#r-days:checked) [data-range='hours'] { display: none; }
html[data-hist='days'] [data-range='days'], body:has(#r-days:checked) [data-range='days'] { display: grid; }
html[data-hist='days'] div[data-range='days'], body:has(#r-days:checked) div[data-range='days'] { display: flex; }

/* ═══ Services: run-in rows, no cards ══════════════════════════════════════ */
.tier { margin-block-start: 2rem; }
.tier__head { display: flex; flex-wrap: wrap; align-items: baseline; gap: 0.25rem 1rem; border-block-end: 1px solid var(--ink); padding-block-end: 0.35rem; }
.tier__label { font-size: 1.353rem; font-weight: 700; line-height: 1.2; }
.tier__sum { font-size: 0.882rem; color: var(--muted); }
.tier__toggle { margin-inline-start: auto; min-block-size: 2.75rem; padding-inline: 0.7rem; font: 600 0.882rem var(--sans); color: var(--ink); background: none; border: 1px solid transparent; cursor: pointer; }
.tier__toggle:hover { border-color: var(--ctrl); }
.tier[data-collapsed] .tier__list { display: none; }
.svc { display: grid; grid-template-columns: 2.5rem minmax(0, 1fr) auto; grid-template-areas: 'sym main fig' 'trace trace trace'; gap: 0 1rem; padding-block: 0.75rem 1rem; border-block-end: 1px solid var(--rule); scroll-margin-block-start: 1rem; }
.svc[data-flash] { background: var(--surface); outline: 2px solid var(--accent); outline-offset: -2px; }
.svc__sym { grid-area: sym; padding-block-start: 0.6rem; }
.svc__sym .sym { --sz: 1.75rem; }
.svc__main { grid-area: main; min-inline-size: 0; }
.svc__name { font-size: 1.0625rem; font-weight: 700; line-height: 1.3; }
.svc__name a { display: inline-flex; align-items: center; min-block-size: 2.75rem; color: var(--ink); text-decoration: none; overflow-wrap: anywhere; }
.svc__name a:hover { text-decoration: underline; }
.svc__run { font-size: 0.941rem; margin-block-start: -0.35rem; }
.svc__word { font-weight: 700; color: var(--ink); }
.svc__flag { margin-inline-start: 0.5ch; font-weight: 600; white-space: nowrap; }
.svc__desc { margin-block-start: 0.2rem; font-size: 0.882rem; color: var(--muted); }
.svc__trace { grid-area: trace; margin-block-start: 0.5rem; }
.svc__legend { display: flex; justify-content: space-between; gap: 1rem; margin-block-start: 0.3rem; font-size: 0.765rem; color: var(--muted); font-variant-numeric: proportional-nums; }
.svc__legend .svc__uptime { color: var(--ink); font-weight: 600; }
.svc__fig { grid-area: fig; text-align: end; }
.svc__pct { display: block; font-size: 1.5rem; line-height: 1.1; font-weight: 600; font-variant-numeric: lining-nums proportional-nums; letter-spacing: -0.01em; }
.svc__unit { display: block; font-size: 0.765rem; color: var(--muted); }
.svc[data-hidden], .tier[data-hidden] { display: none !important; }
body:has(#only-issues:checked) .svc[data-issue='false'] { display: none; }
body:has(#only-issues:checked) .tier:not(:has(.svc[data-issue='true'])) { display: none; }

html[data-density='compact'] .svc__desc { display: none; }
html[data-density='compact'] .svc { min-block-size: 0; padding-block: 0.15rem; }
html[data-density='compact'] .svc__trace { margin-block-start: 0.25rem; }

/* ═══ Notices, bulletins, announcements ════════════════════════════════════ */
.note { display: flex; flex-wrap: wrap; align-items: center; gap: 0.1rem 0.75rem; margin-block-start: 0.75rem; padding: 0.4rem 1rem; padding-inline-start: 1rem; background: var(--surface); border: 1px solid var(--rule); max-inline-size: 48rem; }
.note p { max-inline-size: none; }
.note__w { font-variant-caps: all-small-caps; letter-spacing: 0.06em; font-size: 0.82rem; font-weight: 600; color: var(--muted); }
.note[data-level='info'] { border-inline-start: 2px solid var(--ink); }
.note[data-level='warning'] { border-inline-start: 7px double var(--ink); }
.note[data-level='critical'] { border-inline-start: 4px solid var(--ink); background-image: repeating-linear-gradient(135deg, var(--rule) 0 2px, transparent 2px 6px); background-size: 12px 100%; background-repeat: no-repeat; background-color: var(--surface); }
.note a { display: inline-flex; align-items: center; min-block-size: 2.75rem; }
.note button { margin-inline-start: auto; min-block-size: 2.75rem; padding-inline: 0.8rem; font: 600 0.882rem var(--sans); color: var(--ink); background: none; border: 1px solid var(--ctrl); cursor: pointer; }

/* ═══ Statistics: a definition list with leaders ═══════════════════════════ */
.stats { display: grid; grid-template-columns: minmax(0, 1fr); gap: 0 3rem; margin-block-start: 1rem; }
.stat { padding-block: 0.6rem; border-block-end: 1px solid var(--rule); }
.stat__row { display: flex; align-items: baseline; gap: 0.6rem; }
.stat dt { display: flex; flex: 1; align-items: baseline; font-size: 0.941rem; min-inline-size: 0; }
.stat dt::after { content: ''; flex: 1; margin-inline: 0.6em; border-block-end: 1px dotted var(--ctrl); transform: translateY(-0.25em); }
.stat dd { display: flex; align-items: baseline; gap: 0.6rem; font-size: 1.353rem; font-weight: 600; font-variant-numeric: proportional-nums lining-nums; }
.stat__w { display: inline-flex; align-items: center; gap: 0.3rem; font-size: 0.765rem; font-weight: 600; color: var(--muted); min-inline-size: 7rem; }
.stat__w .sym { --sz: 1rem; }
.stat small { display: block; color: var(--muted); }

/* ═══ Incident log, maintenance ════════════════════════════════════════════ */
.log { display: grid; grid-template-columns: minmax(0, 1fr); gap: 0.15rem; padding-block: 1rem; border-block-end: 1px solid var(--rule); }
.log__when { font-size: 0.882rem; color: var(--muted); font-variant-numeric: proportional-nums; }
.log__title { font-weight: 700; display: inline-flex; align-items: center; min-block-size: 2.75rem; color: var(--ink); text-decoration: none; }
.log__title:hover { text-decoration: underline; }
.log__imp { display: inline-flex; align-items: center; gap: 0.4rem; font-size: 0.882rem; font-weight: 600; }
.log__imp .sym { --sz: 1.25rem; color: var(--ink); }
.log__meta { font-size: 0.882rem; color: var(--muted); }
.log__body { font-size: 0.941rem; color: var(--ink); }
.incfilter { display: flex; flex-wrap: wrap; margin-block-start: 1rem; }
#incidents:has(#f-open:checked) li[data-state='resolved'], #incidents:has(#f-res:checked) li[data-state='open'], #incidents:has(#f-auto:checked) li[data-kind='manual'], #incidents:has(#f-man:checked) li[data-kind='auto'] { display: none; }
.rule0 { block-size: 2px; background: var(--unk); margin-block-start: 1rem; }

/* ═══ Calendar, heat table, leaderboard, budget ════════════════════════════ */
.cal__grid { display: grid; grid-template-rows: repeat(7, var(--h)); grid-auto-flow: column; grid-auto-columns: 1.5rem; gap: 4px; margin-block-start: 1rem; overflow-x: auto; padding-block-end: 0.25rem; --h: 22px; }
.cal__day { display: flex; align-items: flex-end; min-inline-size: 0; }
.cal__day .bar { inline-size: 100%; }
.legend { display: flex; flex-wrap: wrap; gap: 0.4rem 1.25rem; margin-block-start: 0.9rem; font-size: 0.765rem; color: var(--muted); }
.legend li { display: inline-flex; align-items: flex-end; gap: 0.4rem; }
.legend .keybar { inline-size: 9px; block-size: 20px; }
.scroll { overflow-x: auto; margin-block-start: 1rem; }
.scroll:focus-visible { outline-offset: -3px; }
.hm__table { border-collapse: collapse; inline-size: 100%; min-inline-size: 40rem; font-size: 0.765rem; }
.hm__table th { font-weight: 600; text-align: start; color: var(--muted); padding: 0.2rem 0.4rem; white-space: nowrap; }
.hm__table th[scope='row'] { position: sticky; inset-inline-start: 0; background: var(--bg); color: var(--ink); font-size: 0.882rem; padding-inline-end: 0.8rem; z-index: 1; }
.hm__table th[scope='row'] a { color: var(--ink); text-decoration: none; display: inline-flex; align-items: center; min-block-size: 2.75rem; }
.hm__table td { padding: 2px 1px; text-align: center; }
.hm__table td::before { content: ''; display: block; margin-inline: auto; inline-size: 70%; max-inline-size: 14px; block-size: calc(var(--n, 0) * 5px + 2px); background: repeating-linear-gradient(to top, var(--ink) 0 3px, transparent 3px 5px); opacity: 0.85; }
.hm__table td[data-l='none']::before { block-size: 2px; background: var(--unk); opacity: 0.6; }
.hm__table td[data-l='0']::before { --n: 0; }
.hm__table td[data-l='1']::before { --n: 1; }
.hm__table td[data-l='2']::before { --n: 2; }
.hm__table td[data-l='3']::before { --n: 3; }
.hm__table td[data-l='4']::before { --n: 4; background: var(--down); }
.lb li { display: grid; grid-template-columns: 2rem minmax(7rem, 12rem) minmax(0, 1fr) auto; align-items: center; gap: 0.25rem 0.75rem; padding-block: 0.1rem; border-block-end: 1px solid var(--rule); font-size: 0.941rem; }
.lb__rank { color: var(--muted); font-variant-numeric: proportional-nums; }
.lb__name { display: inline-flex; align-items: center; min-block-size: 2.75rem; color: var(--ink); text-decoration: none; font-weight: 600; }
.lb__track { display: grid; gap: 3px; }
.lb__avg, .lb__p95 { display: block; block-size: 6px; min-inline-size: 2px; }
.lb__avg { background: var(--ink); }
.lb__p95 { border: 1.5px solid var(--ink); block-size: 6px; }
.lb__v { font-variant-numeric: tabular-nums lining-nums; text-align: end; white-space: nowrap; }
.budg li { display: grid; grid-template-columns: 1.75rem minmax(0, 1fr); gap: 0 0.75rem; padding-block: 0.8rem; border-block-end: 1px solid var(--rule); }
.budg .sym { --sz: 1.5rem; margin-block-start: 0.2rem; }
.budg__top { display: flex; flex-wrap: wrap; gap: 0 0.75rem; align-items: baseline; }
.budg__name { font-weight: 700; }
.budg__word { font-weight: 600; font-size: 0.882rem; }
.budg__fig { margin-inline-start: auto; font-size: 1.353rem; font-weight: 600; font-variant-numeric: proportional-nums lining-nums; }
.meter { position: relative; block-size: 8px; margin-block-start: 0.35rem; border: 1px solid var(--ctrl); }
.meter > span { position: absolute; inset-block: 0; inset-inline-start: 0; background: var(--st); }
.meter::before, .meter::after { content: ''; position: absolute; inset-block: -4px; inline-size: 1px; background: var(--ctrl); }
.meter::before { inset-inline-start: 50%; }
.meter::after { inset-inline-end: -1px; }
.budg small { color: var(--muted); display: block; margin-block-start: 0.2rem; }

/* ═══ Monitoring, feeds ════════════════════════════════════════════════════ */
.kv { display: grid; grid-template-columns: repeat(auto-fill, minmax(14rem, 1fr)); gap: 0.4rem 2rem; margin-block-start: 1rem; font-size: 0.765rem; }
.kv dt { color: var(--muted); }
.kv dd { font-size: 0.941rem; font-variant-numeric: proportional-nums lining-nums; }
.feeds { inline-size: 100%; border-collapse: collapse; margin-block-start: 1rem; font-size: 0.941rem; }
.feeds caption { text-align: start; font-size: 0.765rem; color: var(--muted); padding-block-end: 0.3rem; }
.feeds th, .feeds td { text-align: start; vertical-align: top; padding: 0.35rem 1rem 0.35rem 0; border-block-end: 1px solid var(--rule); }
.feeds th { font-size: 0.765rem; color: var(--muted); font-weight: 600; border-block-end-color: var(--ink); }
.feeds a { display: inline-flex; align-items: center; min-block-size: 2.75rem; }
.snip { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 0.25rem 0.75rem; align-items: center; margin-block-start: 0.75rem; padding: 0.5rem 0.75rem; background: var(--surface); border: 1px solid var(--rule); }
.snip small { grid-column: 1 / -1; color: var(--muted); }
.badges { display: flex; flex-wrap: wrap; gap: 0.75rem; margin-block-start: 1rem; align-items: center; }

/* ═══ Footer, toast, help ══════════════════════════════════════════════════ */
.foot { border-block-start: 1px solid var(--rule); padding-block: 1.25rem 3rem; font-size: 0.882rem; color: var(--muted); }
.foot p + p { margin-block-start: 0.2rem; }
.foot a { display: inline-flex; align-items: center; min-block-size: 2.75rem; padding-inline-end: 0.9rem; }
.toast { position: fixed; inset-inline-start: 50%; inset-block-end: 1rem; transform: translateX(-50%); z-index: 40; padding: 0.7rem 1.1rem; background: var(--ink); color: var(--bg); font-size: 0.941rem; max-inline-size: calc(100vw - 2rem); }
[dir='rtl'] .toast { transform: translateX(50%); }
.toast[hidden] { display: none; }
dialog.help { max-inline-size: 30rem; inline-size: calc(100vw - 2rem); padding: 1.5rem; background: var(--surface); color: var(--ink); border: 1px solid var(--ctrl); }
dialog.help::backdrop { background: rgba(0, 0, 0, 0.5); }
dialog.help h2 { font-size: 1.353rem; margin-block-end: 0.75rem; }
dialog.help dl { display: grid; grid-template-columns: auto 1fr; gap: 0.35rem 1rem; margin-block-end: 1rem; font-size: 0.941rem; }

/* ═══ First-run picture (a mask, so no request is made below 900px) ═══════ */
.plate { display: none; }

/* ═══ Station sheet ════════════════════════════════════════════════════════ */
.st__head { padding-block: 2rem 0.5rem; }
.st__crumb { font-size: 0.882rem; }
.st__crumb a { display: inline-flex; align-items: center; min-block-size: 2.75rem; }
.st__h1 { display: flex; align-items: center; gap: 0.75rem; margin-block-start: 0.25rem; font-size: 1.824rem; line-height: 1.15; font-weight: 700; }
.st__h1 .sym { --sz: 2.25rem; }
.st__run { margin-block-start: 0.4rem; font-size: 1.0625rem; }
.st__fig { display: grid; grid-template-columns: minmax(0, 1fr); gap: 1.25rem 3rem; margin-block-start: 1.5rem; }
.st__big { font-size: clamp(4rem, 3rem + 4.4vw, 7.06rem); line-height: 0.95; font-weight: 400; letter-spacing: -0.03em; font-variant-numeric: proportional-nums lining-nums; }
.st__big small { font-size: 1.353rem; font-weight: 600; letter-spacing: 0; margin-inline-start: 0.35rem; color: var(--muted); }
.st__cap { color: var(--muted); font-size: 0.882rem; }
.st__dl { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 1rem 2rem; align-content: start; }
.st__dl dt { font-size: 0.765rem; color: var(--muted); }
.st__dl dd { font-size: 2.588rem; line-height: 1.1; font-weight: 600; font-variant-numeric: proportional-nums lining-nums; letter-spacing: -0.01em; }
.st__dl dd small { font-size: 0.941rem; font-weight: 400; color: var(--muted); letter-spacing: 0; }
.blk { margin-block-start: 3rem; padding-block-start: 1rem; border-block-start: 1px solid var(--rule); display: grid; grid-template-columns: minmax(0, 1fr); gap: 0 2rem; content-visibility: auto; contain-intrinsic-size: auto 24rem; }
.blk__n { font-size: 1.353rem; font-weight: 400; color: var(--muted); font-variant-numeric: proportional-nums; }
.blk h2 { font-size: 1.353rem; font-weight: 600; line-height: 1.2; }
.blk__body { min-inline-size: 0; }
.blk__body > * + * { margin-block-start: 1rem; }
.blk h3, .dist__title { font-size: 0.882rem; font-weight: 600; color: var(--muted); margin-block-start: 1.25rem; }
.dt { inline-size: 100%; border-collapse: collapse; font-size: 0.941rem; font-variant-numeric: tabular-nums lining-nums; }
.dt th, .dt td { padding: 0.4rem 0.9rem 0.4rem 0; text-align: end; border-block-end: 1px solid var(--rule); white-space: nowrap; }
.dt th:first-child, .dt td:first-child { text-align: start; }
.dt thead th { font-size: 0.765rem; font-weight: 600; color: var(--muted); border-block-end-color: var(--ink); }
.dt--bars td, .dt--bars th { padding-block: 0.2rem; font-size: 0.765rem; }
.kvl { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0.6rem 1.5rem; }
.kvl dt { font-size: 0.765rem; color: var(--muted); }
.kvl dd { font-size: 0.941rem; font-variant-numeric: proportional-nums lining-nums; overflow-wrap: anywhere; }
.plot { display: block; inline-size: 100%; block-size: auto; max-inline-size: 50rem; }
.plot--narrow { display: none; }
.plot text { font: 400 11px var(--sans); fill: var(--muted); font-variant-numeric: proportional-nums; }
.plot text.pl-blabel { fill: var(--ink); font-weight: 600; }
.pl-grid { stroke: var(--rule); stroke-width: 1; }
.pl-budget { stroke: var(--ink); stroke-width: 1.25; stroke-dasharray: 5 4; fill: none; }
.pl-avg { fill: none; stroke: var(--ink); stroke-width: 2; stroke-linejoin: round; }
.pl-p95 { fill: none; stroke: var(--ink); stroke-width: 1.25; stroke-dasharray: 2 3; }
.pl-fail { stroke: var(--down); stroke-width: 3; }
.plotkey { display: flex; flex-wrap: wrap; gap: 0.25rem 1.25rem; font-size: 0.765rem; color: var(--muted); margin-block-start: 0.3rem; }
.plotkey svg { inline-size: 26px; block-size: 8px; vertical-align: middle; margin-inline-end: 0.35rem; }
body[data-surface='station'] .plotwrap { background-image: linear-gradient(var(--rule) 1px, transparent 1px), linear-gradient(90deg, var(--rule) 1px, transparent 1px); background-size: 100% 20px, 20px 100%; background-position: 0 0; background-color: transparent; padding: 0; }
.histo { display: flex; align-items: flex-end; gap: 2px; block-size: 9rem; margin-block-start: 0.5rem; max-inline-size: 50rem; }
.histo li { flex: 1; display: flex; flex-direction: column; justify-content: flex-end; align-items: center; block-size: 100%; min-inline-size: 0; }
.histo__bar { display: block; inline-size: 100%; background: var(--ink); min-block-size: 1px; }
.histo__label { font-size: 0.7rem; color: var(--muted); white-space: nowrap; writing-mode: vertical-rl; transform: rotate(180deg); margin-block-start: 0.2rem; }
.phases { display: flex; block-size: 14px; border: 1px solid var(--ctrl); margin-block-start: 0.5rem; }
.phase { display: block; block-size: 100%; border-inline-end: 1px solid var(--bg); background: var(--ink); }
.phase[data-k='dns'] { opacity: 0.35; }
.phase[data-k='connect'] { opacity: 0.55; }
.phase[data-k='tls'] { opacity: 0.75; }
.phase[data-k='wait'] { opacity: 1; }
.phase[data-k='transfer'] { background: repeating-linear-gradient(135deg, var(--ink) 0 2px, transparent 2px 4px); }
.dist { display: flex; block-size: 12px; border: 1px solid var(--ctrl); margin-block-start: 0.4rem; }
.dist__seg { display: block; block-size: 100%; background: var(--ink); border-inline-end: 1px solid var(--bg); }
.dist__seg[data-k='3xx'] { opacity: 0.6; }
.dist__seg[data-k='4xx'] { background: var(--warn); }
.dist__seg[data-k='5xx'], .dist__seg[data-k='none'] { background: var(--down); }
.dist__legend { display: flex; flex-wrap: wrap; gap: 0.2rem 1.25rem; font-size: 0.765rem; color: var(--muted); margin-block-start: 0.4rem; }
.phase__key, .dist__key { display: inline-block; inline-size: 9px; block-size: 9px; background: var(--ink); margin-inline-end: 0.35rem; }
.cats li { display: grid; grid-template-columns: 8rem minmax(0, 1fr) 3rem; gap: 0.75rem; align-items: center; font-size: 0.882rem; }
.cats__bar { display: block; block-size: 6px; border: 1px solid var(--ctrl); }
.cats__bar span { display: block; block-size: 100%; background: var(--ink); }
.cats__n { text-align: end; font-variant-numeric: tabular-nums; }
.checks li { display: grid; grid-template-columns: 1.5rem 6.2rem 5rem minmax(0, 1fr); gap: 0 0.5rem; align-items: center; padding-block: 0.3rem; border-block-end: 1px solid var(--rule); font-size: 0.882rem; font-variant-numeric: tabular-nums; }
.checks .sym { --sz: 1.1rem; }
.checks__info { color: var(--muted); overflow-wrap: anywhere; }
.links { margin-block-start: 3rem; padding-block-start: 1rem; border-block-start: 1px solid var(--rule); font-size: 0.941rem; }
.links a, .links button { display: inline-flex; align-items: center; min-block-size: 2.75rem; padding-inline-end: 1rem; }
details.every { margin-block-start: 1rem; }
details.every summary { display: inline-flex; align-items: center; min-block-size: 2.75rem; cursor: pointer; font-weight: 600; font-size: 0.941rem; }
.errpage { padding-block: 3rem; }
.errpage h1 { font-size: clamp(2.75rem, 1.2rem + 6vw, 4.94rem); font-weight: 600; line-height: 0.98; letter-spacing: -0.025em; text-wrap: balance; max-inline-size: 14ch; }
.errpage .sym { --sz: 3rem; display: block; margin-block-end: 1rem; color: var(--unk); }
.errpage ul { margin-block-start: 1rem; }
.errpage li a { display: inline-flex; align-items: center; min-block-size: 2.75rem; }

/* ═══ 900px and up: the sheet with its margin ══════════════════════════════ */
@media (min-width: 900px) {
  .first__grid { grid-template-columns: 11rem minmax(0, 60rem); column-gap: 2rem; }
  .first__grid > * { grid-column: 2; }
  .verdict__h1 .sym { display: block; position: absolute; inset-inline-end: calc(100% + 0.25em); inset-block-start: 0.12em; --sz: 0.8em; inline-size: 0.8em; block-size: 0.8em; }
  html[data-status='up'] .verdict__h1 .sym { --st: var(--ok); } html[data-status='degraded'] .verdict__h1 .sym { --st: var(--warn); } html[data-status='unknown'] .verdict__h1 .sym { --st: var(--unk); }
  .verdict__h1 { max-inline-size: 15ch; }
  .lede { max-inline-size: 44ch; }
  .cols { display: grid; grid-template-columns: 11rem minmax(0, 60rem); column-gap: 2rem; align-items: start; }
  .rail { position: sticky; inset-block-start: 1rem; margin-block-start: 3rem; }
  .rail ul { display: block; overflow: visible; }
  .rail__h { display: block; font-size: 0.765rem; color: var(--muted); margin-block-end: 0.3rem; }
  .rail a { display: flex; border: 0; padding-inline: 0; min-block-size: 2.75rem; white-space: normal; line-height: 1.25; }
  .rail a:hover { text-decoration: underline; }
  .rail ul ul { display: block; margin-block-end: 0.3rem; padding-inline-start: 0.75rem; border-inline-start: 1px solid var(--rule); }
  .rail ul ul a { font-size: 0.882rem; min-block-size: 2.75rem; gap: 0.4rem; align-items: center; }
  .rail ul ul .sym { --sz: 1rem; }
  .rail__n { color: var(--muted); font-variant-numeric: proportional-nums; }
  .main > .sec:first-child, .main > :first-child { margin-block-start: 3rem; }
  .svc { grid-template-columns: 2.5rem minmax(0, 1fr) 20rem 6.5rem; grid-template-areas: 'sym main trace fig'; padding-block: 0.5rem; min-block-size: 92px; align-items: start; }
  .svc__trace { margin-block-start: 0.85rem; }
  .svc__fig { padding-block-start: 0.4rem; }
  .stats { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .log { grid-template-columns: 11rem minmax(0, 1fr); gap: 0 1.5rem; }
  .log > .log__when { grid-row: 1 / span 3; padding-block-start: 0.7rem; }
  .cal__grid { grid-auto-columns: 1.6rem; --h: 26px; }
  .st__fig { grid-template-columns: auto minmax(0, 1fr); align-items: end; }
  .blk { grid-template-columns: 11rem minmax(0, 1fr); }
  .blk--2 .blk__body { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0 3rem; }
  .blk--2 .blk__body > * { margin-block-start: 0; }
  .plate { display: block; position: absolute; inset-block-start: 0; inset-inline-end: 0; inline-size: 20rem; block-size: 12.5rem; background: var(--muted); opacity: 0.55; -webkit-mask: var(--plate) center / contain no-repeat; mask: var(--plate) center / contain no-repeat; }
  .plate + * { position: relative; }
  .kv { grid-template-columns: repeat(3, minmax(0, 1fr)); }
}
@media (max-width: 559px) {
  .tools { inline-size: 100%; margin-inline-start: 0; }
  .tools > * { flex: 1 1 auto; }
  .tbtn, .disp > summary { padding-inline: 0.4rem; }
  .disp { flex: 1 1 auto; }
  .disp > summary { inline-size: 100%; }
  .dt.stack thead { display: none; }
  .dt.stack tr { display: grid; grid-template-columns: 1fr 1fr; gap: 0 1rem; padding-block: 0.5rem; border-block-end: 1px solid var(--rule); }
  .dt.stack td, .dt.stack th { border: 0; padding: 0.15rem 0; text-align: start; white-space: normal; }
  .dt.stack td::before { content: attr(data-l); display: block; font-size: 0.765rem; color: var(--muted); }
  .plot--wide { display: none; }
  .plot--narrow { display: block; }
  .lb li { grid-template-columns: 1.5rem minmax(0, 1fr) auto; }
  .lb__track { grid-column: 2 / -1; }
  .checks li { grid-template-columns: 1.5rem 5.6rem 4.4rem minmax(0, 1fr); gap: 0 0.35rem; font-size: 0.82rem; }
  .cats li { grid-template-columns: 6rem minmax(0, 1fr) 2.5rem; }
  .st__dl dd { font-size: 1.824rem; }
  .kvl { grid-template-columns: minmax(0, 1fr); }
}
@media (max-width: 899px) {
  .svc__fig { text-align: end; }
  .cal__grid { grid-auto-columns: 1.1rem; gap: 3px; }
}

/* ═══ Preferences ══════════════════════════════════════════════════════════ */
@media (prefers-reduced-motion: reduce) {
  *, *::before, *::after { animation: none !important; transition: none !important; scroll-behavior: auto !important; }
}
@media (prefers-contrast: more) {
  :root { --rule: var(--ctrl); --muted: var(--ink); }
}
@media (forced-colors: active) {
  .bar, .keybar, .meter > span, .histo__bar, .phase, .dist__seg { forced-color-adjust: none; background: CanvasText; }
  [data-b='degraded'], [data-k='degraded'] { background: repeating-linear-gradient(135deg, CanvasText 0 2px, transparent 2px 4px); }
  [data-b='empty'], [data-k='empty'] { background: GrayText; }
  [data-b='maint'], [data-k='maint'] { outline-color: Highlight; background: repeating-linear-gradient(45deg, Highlight 0 1px, transparent 1px 4px); }
  .sym { color: CanvasText; }
  .bull, .note, .snip { border-color: CanvasText; }
}
@media print {
  :root { color-scheme: light; --bg: #fff; --surface: #fff; --ink: #000; --muted: #333; --rule: #999; --ctrl: #555; }
  html, body { background: #fff; }
  .topbar, .toolbar, .rail, .tools, .toast, .tier__toggle, .note button, .urgent button, .skip { display: none !important; }
  .sec, .blk { content-visibility: visible; break-inside: avoid-page; }
  .svc { break-inside: avoid; }
  [data-range='hours'], [data-range='days'] { display: grid !important; }
  div[data-range] { display: flex !important; }
  a { color: #000; }
  html[data-status='down'] .first, html[data-status='maintenance'] .first { background: none; color: #000; border-block: 3px solid #000; }
}
`
