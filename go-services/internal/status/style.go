package status

import (
	"regexp"
	"strings"
)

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
//   - One shape: the mark. A bar is a row of marks, a control is round, a rule
//     between two rows is a line of specks. No shadow, no blur, no card.
//   - Motion: the page opens like an eye, breathes on the compositor, and passes
//     a ripple when a check arrives (assets/field.js). html[data-motion='still']
//     stops all of it. REFERENCES.md has the sources and the cost.
//
// Block comments only: CSS has no // comments (TestInlineAssetsAreWellFormed).

// The sheet is split by what a document needs: every page gets the core and
// the preferences; `/` adds the home page's own rules, the station sheet adds
// its plots and blocks, and the archive, an incident and the report share one
// pages part. dashboardCSS is what `/` inlines, and the weight guard measures it.
var (
	dashboardCSS = minifyCSS(rcbFace + styleCore + styleHome + stylePrefs)
	stationCSS   = minifyCSS(rcbFace + styleCore + styleStation + stylePrefs)
	pagesCSS     = minifyCSS(rcbFace + styleCore + stylePages + stylePrefs)
)

// dashboardStyle is every part, unminified, for tests that read the source.
const dashboardStyle = styleCore + styleHome + styleStation + stylePages + stylePrefs

var (
	cssComment = regexp.MustCompile(`(?s)/\*.*?\*/`)
	cssSpace   = regexp.MustCompile(`\s+`)
	cssTight   = regexp.MustCompile(`\s*([{};,])\s*`)
)

// minifyCSS drops comments and the whitespace around braces, semicolons and
// commas. It never touches spaces around operators or colons, so calc() and
// descendant selectors keep their meaning. The source stays readable; the page
// carries the short form.
func minifyCSS(src string) string {
	s := cssComment.ReplaceAllString(src, "")
	s = cssSpace.ReplaceAllString(s, " ")
	s = cssTight.ReplaceAllString(s, "$1")
	return strings.TrimSpace(s) + "\n"
}

const styleCore = `
/* ═══ Palette: Day and Night in one declaration ═══════════════════════════
   Night is eigengrau, the grey the eye sees with no light at all; Day is the
   even field of a clear sky. Well and trouble are blue and yellow, the pair the
   eye itself opposes, which every kind of colour vision keeps apart. Down is
   neither: it is the ink, a slit in the dark. */
:root {
  color-scheme: light dark;
  --bg: light-dark(#ECEEF4, #16161D);
  --surface: light-dark(#FFFFFF, #21212C);
  --ink: light-dark(#14141C, #F2F3F8);
  --muted: light-dark(#4C4E60, #A9ABC0);
  --ctrl: light-dark(#71748A, #7E8097);
  --rule: light-dark(#C6CAD9, #343443);
  --accent: light-dark(#1B2FB0, #A9BBFF);
  --ok: light-dark(#2B41CC, #9DB0FF);
  --warn: light-dark(#855200, #FFD23E);
  --down: light-dark(#14141C, #F2F3F8);
  --maint: light-dark(#4A4F8A, #B9BDE8);
  --unk: light-dark(#63667A, #9092A8);
  /* The field's own inks (field.js reads them): marks, not words. */
  --f-bg: var(--bg);
  --f-near: light-dark(#1B2FB0, #EAF0FF);
  --f-far: light-dark(#637ADF, #5468DA);
  --f-warn: light-dark(#A86A00, #FFD23E);
  --f-down: var(--ink);
  --f-speck: light-dark(#A9ADBB, #4A4A58);
  --sans: "Radio Canada Big", "RCB fallback", system-ui, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif;
  --ease: cubic-bezier(0.2, 0, 0, 1);
  --R: clamp(126px, min(41vw, 25vh), 290px);
  --h2: clamp(2.4rem, 1.5rem + 4vw, 5rem);
  /* A line of specks, for the end of a row; a row of marks, to cut a bar from. */
  --specks: radial-gradient(circle at 1.25px 1.25px, var(--ctrl) 1.1px, transparent 1.3px) 0 100% / 9px 2.5px repeat-x;
  --marks: radial-gradient(circle at 50% 50%, #000 46%, transparent 49%) 0 50% / 10px 10px repeat-x;
}
html[data-theme='light'] { color-scheme: light; }
html[data-theme='dark'] { color-scheme: dark; }

/* ═══ Base ═════════════════════════════════════════════════════════════════ */
*, *::before, *::after { box-sizing: border-box; }
html { font-size: 106.25%; background: var(--bg); -webkit-text-size-adjust: 100%; text-size-adjust: 100%; scroll-behavior: auto; }
body {
  margin: 0; min-block-size: 100vh; background: var(--bg); color: var(--ink);
  font: 400 1rem/1.55 var(--sans); font-kerning: normal; text-rendering: optimizeLegibility;
}
h1, h2, h3, h4, p, ul, ol, dl, dd, figure { margin: 0; }
ul, ol { padding: 0; list-style: none; }
a { color: var(--accent); text-underline-offset: 0.18em; text-decoration-thickness: 1px; }
a:hover { text-decoration-thickness: 2px; }
[dir='rtl'] :is(h1, h2, h3, p, li, dt, dd, td, th, summary, label, span, a, b, time, small, code) { unicode-bidi: plaintext; }
p { text-wrap: pretty; max-inline-size: 62ch; }
small, .t13 { font-size: 0.824rem; line-height: 1.4; }
time { font-variant-numeric: lining-nums proportional-nums; }
.num { font-variant-numeric: lining-nums proportional-nums; }
code { font: 0.85em/1.4 ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; overflow-wrap: anywhere; }
kbd { font: 600 0.85em var(--sans); padding: 0.1rem 0.6rem; border: 1.5px solid var(--ctrl); border-radius: 99px; white-space: nowrap; }
:focus-visible { outline: 3px solid var(--accent); outline-offset: 3px; }
.linkish { font: inherit; color: var(--accent); background: none; border: 0; padding: 0; text-decoration: underline; cursor: pointer; text-underline-offset: 0.18em; }
.sr-only { position: absolute; inline-size: 1px; block-size: 1px; margin: -1px; padding: 0; overflow: hidden; clip: rect(0, 0, 0, 0); white-space: nowrap; border: 0; }
.skip { position: absolute; inset-inline-start: 0.75rem; inset-block-start: -6rem; z-index: 50; padding: 0.75rem 1.25rem; background: var(--ink); color: var(--bg); border-radius: 99px; }
.skip:focus { inset-block-start: 0.5rem; }
.wrap { --gut: clamp(1.1rem, 5vw, 5rem); max-inline-size: 96rem; margin-inline: auto; padding-inline: var(--gut); }
html:not(.js) [data-js] { display: none !important; }
[data-hidden] { display: none !important; }
.dim { color: var(--muted); }
.links { margin-block-start: 5rem; font-size: 0.941rem; }
.links a, .links button { display: inline-flex; align-items: center; min-block-size: 2.75rem; padding-inline-end: 1.25rem; }
/* Links inside a run of text: the target grows to 44px without moving the line. */
.pg__lede a, a.svc__flag, .errpage .more a { display: inline-block; padding: 0.6rem 0.45rem; margin: -0.6rem -0.45rem; }
a.svc__flag { margin-inline-start: 0.1rem; }

/* ═══ Marks ════════════════════════════════════════════════════════════════ */
.sym { inline-size: var(--sz, 1.5rem); block-size: var(--sz, 1.5rem); flex: none; color: var(--st, currentColor); overflow: visible; vertical-align: -0.3em; }
[data-status='up'] { --st: var(--ok); }
[data-status='degraded'] { --st: var(--warn); }
[data-status='down'] { --st: var(--down); }
[data-status='maintenance'] { --st: var(--maint); }
[data-status='unknown'] { --st: var(--unk); }

/* ═══ The eye: the first screen of every page ══════════════════════════════
   With a script, .eye--time is taller than the window by a stretch for every
   ring of the past, and its picture stays put while the reader scrolls: the
   page's own scrolling is the way back in time, and nothing takes it over. */
.eye { position: relative; min-block-size: 21rem; block-size: 100vh; block-size: 100svh; }
.js .eye--time { block-size: calc(100svh + (var(--rings) - 8) * 44px); }
.eye--page:not(.eye--time) { block-size: 84svh; }
.eye__in { position: sticky; inset-block-start: 0; min-block-size: 21rem; block-size: 100vh; block-size: 100svh; overflow: hidden; contain: strict; }
.eye--page:not(.eye--time) .eye__in { position: relative; block-size: 100%; }
/* Where the field ends it thins out into the ground the words stand on. */
.eye__in::after { content: ''; position: absolute; inset-inline: 0; inset-block-end: 0; block-size: 8rem; background: linear-gradient(to top, var(--bg), transparent); pointer-events: none; }
.field { position: absolute; inset: 0; cursor: crosshair; touch-action: pan-y; -webkit-tap-highlight-color: transparent; }
.field:focus-visible { outline-offset: -6px; border-radius: 1.5rem; }
.field__svg, .field__cv, .fovea, .names { position: absolute; }
.field__svg { inline-size: calc(var(--R) * 28); block-size: calc(var(--R) * 28); inset-block-start: calc(50% - var(--R) * 14); inset-inline-start: calc(50% - var(--R) * 14); fill: none; stroke-linecap: round; direction: ltr; }
/* With a script the drawn field follows at once; the still one waits for it, and
   shows itself if it never comes. */
.js .field__svg { animation: wait 1.5s step-end backwards; }
@keyframes wait { from { visibility: hidden; } }
.is-live .field__svg { visibility: hidden; animation: none; }
.f-up { stroke: var(--f-far); }
.f-up circle { stroke: color-mix(in srgb, var(--f-near), var(--f-far) var(--d)); }
.f-bg { stroke: var(--f-bg); }
.f-odd .f-speck { stroke: var(--f-speck); }
.f-odd .f-warn { stroke: var(--f-warn); }
.f-odd .f-down { stroke: var(--f-down); }
.f-odd .f-far { stroke: var(--f-far); }
/* Six breaths a minute, by the compositor alone: the canvas is not redrawn. */
.field__cv { inset: 0; inline-size: 100%; block-size: 100%; opacity: 0; animation: breathe 5s ease-in-out infinite alternate; }
.is-live .field__cv { opacity: 1; }
.is-held .field__cv { animation-play-state: paused; }
@keyframes breathe { to { transform: scale(1.018); } }
.fovea { inset-block-start: 50%; inset-inline-start: 50%; inline-size: calc(var(--R) * 2); block-size: calc(var(--R) * 2); margin-block-start: calc(var(--R) * -1); margin-inline-start: calc(var(--R) * -1); border-radius: 50%; background: var(--bg); display: grid; place-items: center; text-align: center; pointer-events: none; }
.fovea > * { grid-area: 1 / 1; }
.fovea a { pointer-events: auto; color: inherit; display: inline-block; padding: 0.7rem; margin: -0.7rem; }
.fovea__say { inline-size: calc(var(--R) * 1.42); transition: opacity 160ms var(--ease); }
/* One thing is said at a time: the old words are gone before the new ones come. */
.fovea__say.is-away { opacity: 0; transition: none; }
.verdict__h1, .pg__h1 { font-weight: 600; font-size: calc(var(--R) * 0.232); line-height: 0.96; letter-spacing: -0.032em; text-wrap: balance; overflow-wrap: break-word; }
.pg__h1--long { font-size: calc(var(--R) * 0.165); line-height: 1.04; letter-spacing: -0.02em; }
.pg__h1--longer { font-size: max(0.94rem, calc(var(--R) * 0.115)); line-height: 1.12; letter-spacing: -0.01em; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 7; overflow: hidden; }
.fovea__line { margin-block-start: 0.7em; margin-inline: auto; max-inline-size: calc(var(--R) * 1.22); font-size: max(0.8rem, calc(var(--R) * 0.076)); line-height: 1.32; text-wrap: balance; }
.fovea__line b { font-weight: 700; }
.read { inline-size: calc(var(--R) * 1.36); font-size: max(0.8rem, calc(var(--R) * 0.076)); line-height: 1.32; }
.read[hidden] { display: none; }
.read p { margin-inline: auto; text-wrap: balance; }
.read__who { font-weight: 700; }
.read__big { margin-block: 0.12em 0.2em; font-size: calc(var(--R) * 0.32); line-height: 1; font-weight: 600; letter-spacing: -0.035em; font-variant-numeric: proportional-nums lining-nums; }
.read__big.is-long { font-size: calc(var(--R) * 0.21); }
.names { inset-block-start: calc(50% - var(--R)); inset-inline-start: calc(50% - var(--R)); inline-size: calc(var(--R) * 2); block-size: calc(var(--R) * 2); direction: ltr; pointer-events: none; overflow: visible; }
.name { pointer-events: auto; cursor: pointer; text-decoration: none; }
.name text { fill: var(--ink); font-family: var(--sans); font-weight: 500; text-anchor: middle; }
.name__hit { fill: none; stroke: transparent; stroke-width: 17; }
.name:hover text { text-decoration: underline; }
.name:not([data-status='up']) text { font-weight: 700; fill: var(--st); }
.name:focus-visible { outline: none; }
.name:focus-visible .name__hit { stroke: var(--accent); }
.name:focus-visible text { fill: var(--bg); }
/* Something is down: the pupil opens, and the centre is the brightest thing there is. */
.js[data-status='down'] .eye--home .fovea, html[data-status='down'] .eye--home .fovea { background: var(--ink); color: var(--bg); }
html[data-status='down'] .eye--home .name text { fill: var(--bg); }
html[data-status='down'] .eye--home .name:focus-visible text { fill: var(--ink); }
html[data-status='down'] .eye--home .name:focus-visible .name__hit { stroke: var(--bg); }
html[data-status='maintenance'] .eye--home .fovea { box-shadow: inset 0 0 0 3px var(--maint); }
.eye__foot { position: absolute; z-index: 1; inset-inline: 0; inset-block-end: 0; display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0.5rem; padding: 0.9rem clamp(0.8rem, 3vw, 2rem) calc(0.9rem + env(safe-area-inset-bottom)); pointer-events: none; }
.eye__foot > * { pointer-events: auto; }
.issue { display: inline-flex; flex-wrap: wrap; align-items: center; gap: 0 0.5ch; min-block-size: 2.25rem; padding-inline: 1rem; border-radius: 99px; background: var(--bg); font-size: 0.882rem; font-variant-numeric: lining-nums; }
.issue b { font-weight: 600; }
/* English in a mirrored page still runs left to right. */
[dir='rtl'] .issue { direction: ltr; }
.issue [data-countdown-refresh] { white-space: nowrap; }
.issue__js:empty, .issue [data-countdown-refresh]:empty, .issue [data-live-indicator]:empty { display: none; }

/* ═══ Motion ═══════════════════════════════════════════════════════════════ */
@view-transition { navigation: auto; }
::view-transition-old(root) { animation: 160ms var(--ease) both close; }
::view-transition-new(root) { animation: 420ms var(--ease) both opening; }
@keyframes close { to { opacity: 0; } }
@keyframes opening { from { opacity: 0; transform: scale(0.965); } }
html[data-motion='still'] *, html[data-motion='still'] *::before, html[data-motion='still'] *::after { animation: none !important; transition: none !important; }
html[data-motion='still']::view-transition-old(root), html[data-motion='still']::view-transition-new(root), html[data-motion='still']::view-transition-group(*) { animation: none !important; }

/* ═══ Controls ═════════════════════════════════════════════════════════════ */
.topbar { position: absolute; inset-inline: 0; inset-block-start: 0; z-index: 5; pointer-events: none; }
.topbar .wrap { max-inline-size: none; padding: calc(0.8rem + env(safe-area-inset-top)) clamp(0.8rem, 3vw, 2rem); display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; }
.topbar .wrap > * { pointer-events: auto; }
.brand { display: inline-flex; align-items: center; gap: 0.45rem; min-block-size: 2.75rem; padding-inline: 1.1rem; border-radius: 99px; background: var(--bg); color: var(--ink); text-decoration: none; font-weight: 600; font-size: 1.0625rem; letter-spacing: -0.01em; white-space: nowrap; }
.brand b { font-weight: 600; }
.brand span { font-weight: 400; color: var(--muted); }
.tools { display: flex; gap: 0.4rem; align-items: center; }
.tbtn, .btn, .disp > summary, .note button, .urgent button, .filters a, .filters .linkish, .rail a, .tier__toggle {
  display: inline-flex; align-items: center; justify-content: center; gap: 0.5rem; min-block-size: 2.75rem; min-inline-size: 2.75rem; padding-inline: 1.1rem;
  font: 600 0.882rem/1.1 var(--sans); color: var(--ink); background: var(--bg); border: 1.5px solid var(--ctrl); border-radius: 99px; cursor: pointer; list-style: none; text-decoration: none; white-space: nowrap;
}
:is(.tbtn, .btn, .disp > summary, .note button, .urgent button, .filters a, .filters .linkish, .rail a, .tier__toggle):hover { border-color: var(--ink); background: var(--surface); }
.tbtn[aria-pressed='true'], .disp[open] > summary, .filters a[aria-current='page'] { background: var(--ink); color: var(--bg); border-color: var(--ink); }
.disp { position: relative; }
.disp > summary::-webkit-details-marker { display: none; }
.pop { position: absolute; inset-inline-end: 0; inset-block-start: calc(100% + 0.4rem); z-index: 20; min-inline-size: 13rem; padding: 0.7rem; display: grid; gap: 0.35rem; background: var(--surface); border-radius: 1.9rem; }

/* ═══ The words ════════════════════════════════════════════════════════════ */
.words { position: relative; padding-block: clamp(4rem, 10vw, 9rem) 3rem; }
.kicker { margin-block-end: 1rem; font-size: 0.941rem; color: var(--muted); }
.lede { font-size: clamp(1.7rem, 1.1rem + 2.7vw, 3.6rem); line-height: 1.1; font-weight: 600; letter-spacing: -0.028em; max-inline-size: 24ch; text-wrap: pretty; }
.lede > span { display: block; }
.lede > span + span { margin-block-start: 0.5em; }
.lede .sym { --sz: 0.8em; margin-inline-end: 0.3em; vertical-align: -0.06em; }
.pg__lede { font-size: clamp(1.3rem, 1.1rem + 1vw, 2rem); line-height: 1.3; letter-spacing: -0.012em; max-inline-size: 40ch; }
.pg__notice { margin-block-start: 1rem; padding: 0.7rem 1.3rem; border-radius: 1.5rem; background: var(--surface); }
.key { display: flex; flex-wrap: wrap; gap: 0.5rem 1.75rem; margin-block-start: clamp(2.5rem, 5vw, 4rem); font-size: 0.941rem; }
.key li { display: inline-flex; align-items: center; gap: 0.5rem; }
.key .sym { --sz: 1.35rem; color: var(--ok); }
.key li:nth-child(3) .sym { color: var(--warn); }
.key li:nth-child(4) .sym { color: var(--ink); }
.key li:nth-child(5) .sym { color: var(--maint); }
.key li:nth-child(6) .sym { color: var(--unk); }
.sec__h, .sec > h2, .upd h2, .rep h2 { font-size: var(--h2); line-height: 0.98; font-weight: 600; letter-spacing: -0.038em; text-wrap: balance; }
.empty { margin-block-start: 1.5rem; }

/* ═══ Strips: a row of marks ═══════════════════════════════════════════════ */
.strip { display: grid; grid-template-rows: repeat(3, auto); grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); gap: 0 2px; align-items: center; justify-items: center; padding-inline-end: 1.4%; }
/* Time still runs across; every column is three marks, its middle one half a place on. */
.strip > .bar:nth-child(3n + 2) { translate: 54% 0; }
[dir='rtl'] .strip > .bar:nth-child(3n + 2) { translate: -54% 0; }
.dt--report .strip { grid-template-rows: auto; padding: 0; }
.dt--report .strip > .bar:nth-child(n) { translate: none; }
.bar, .keybar { display: block; min-inline-size: 0; inline-size: 100%; max-inline-size: 26px; aspect-ratio: 1; border-radius: 50%; background: var(--ok); }
[data-b='empty'], [data-k='empty'] { inline-size: 34%; background: var(--unk); }
[data-b='blip'], [data-k='blip'] { background: radial-gradient(circle, var(--bg) 24%, var(--ok) 32%); }
[data-b='degraded'], [data-k='degraded'] {  background: radial-gradient(circle, var(--bg) 42%, var(--warn) 50%); }
[data-b='down'], [data-k='down'] { inline-size: 38%; aspect-ratio: 0.38; border-radius: 99px; background: var(--down); }
[data-b='maint'], [data-k='maint'] { aspect-ratio: 2.4; border-radius: 99px; background: var(--maint); }
[data-b='pad'] { visibility: hidden; }
[data-b='missed'], [data-k='missed'] { inline-size: 60%; background: none; border: 1.5px dashed var(--unk); }
[data-range='days'] { display: none; }
html[data-hist='days'] [data-range='hours'], body:has(#r-days:checked) [data-range='hours'] { display: none; }
html[data-hist='days'] [data-range='days'], body:has(#r-days:checked) [data-range='days'] { display: grid; }
html[data-hist='days'] div.svc__legend[data-range='days'], body:has(#r-days:checked) div.svc__legend[data-range='days'] { display: flex; }
.legend { display: flex; flex-wrap: wrap; gap: 0.5rem 1.75rem; margin-block-start: 1.5rem; font-size: 0.882rem; color: var(--muted); }
.legend li { display: inline-flex; align-items: center; gap: 0.5rem; }
.legend .keybar { inline-size: 14px; }
.legend .keybar[data-k='empty'] { inline-size: 5px; }
.legend .keybar[data-k='down'] { inline-size: 6px; }
.svc__legend { display: flex; justify-content: space-between; gap: 1ch; margin-block-start: 0.35rem; font-size: 0.824rem; color: var(--muted); font-variant-numeric: proportional-nums; }
.svc__legend[data-range='days'] { display: none; }
.svc__legend .svc__uptime { color: var(--ink); font-weight: 600; text-align: center; }

/* ═══ Incident log, maintenance ════════════════════════════════════════════ */
.log { display: grid; grid-template-columns: minmax(0, 1fr); gap: 0.1rem 2.5rem; padding-block: 1.75rem; background: var(--specks); }
.log__when { font-size: 0.941rem; color: var(--muted); font-variant-numeric: proportional-nums; }
.log__hl { display: flex; flex-wrap: wrap; align-items: center; column-gap: 1rem; max-inline-size: none; }
.log__title { font-size: 1.412rem; line-height: 1.2; font-weight: 600; letter-spacing: -0.015em; display: inline-flex; align-items: center; min-block-size: 2.75rem; color: var(--ink); text-decoration: none; }
.log__title:hover { text-decoration: underline; }
.log__imp { display: inline-flex; align-items: center; gap: 0.45rem; font-size: 0.882rem; font-weight: 600; }
.log__imp .sym { --sz: 1.35rem; color: var(--ink); }
.log__meta { font-size: 0.941rem; color: var(--muted); }
.incfilter { margin-block-start: 1.5rem; }
#incidents:has(#f-open:checked) li[data-state='resolved'], #incidents:has(#f-res:checked) li[data-state='open'], #incidents:has(#f-auto:checked) li[data-kind='manual'], #incidents:has(#f-man:checked) li[data-kind='auto'] { display: none; }
.rule0 { block-size: 3px; background: var(--specks); margin-block-start: 1.5rem; }
.seg { display: inline-flex; flex-wrap: wrap; gap: 0.3rem; }
.seg input { position: absolute; opacity: 0; inline-size: 1px; block-size: 1px; }
.seg label { display: inline-flex; align-items: center; min-block-size: 2.75rem; padding-inline: 1.1rem; font-size: 0.882rem; font-weight: 600; cursor: pointer; color: var(--ink); border: 1.5px solid var(--ctrl); border-radius: 99px; }
.seg label:hover { border-color: var(--ink); }
.seg input:checked + label { background: var(--ink); color: var(--bg); border-color: var(--ink); }
.seg input:focus-visible + label { outline: 3px solid var(--accent); outline-offset: 3px; }

/* ═══ Footer, toast, help ══════════════════════════════════════════════════ */
.foot { padding-block: 5rem 3rem; font-size: 0.941rem; color: var(--muted); }
.foot p { max-inline-size: none; }
.foot a { display: inline-flex; align-items: center; min-block-size: 2.75rem; min-inline-size: 2.75rem; padding-inline-end: 1.25rem; }
.toast { position: fixed; inset-inline: 0; margin-inline: auto; inline-size: fit-content; max-inline-size: min(92vw, 40rem); inset-block-end: calc(1rem + env(safe-area-inset-bottom)); z-index: 40; padding: 0.75rem 1.5rem; border-radius: 1.6rem; background: var(--ink); color: var(--bg); font-size: 0.941rem; }
.toast[hidden] { display: none; }
dialog.help { max-inline-size: 34rem; inline-size: calc(100vw - 2rem); padding: 2rem; background: var(--surface); color: var(--ink); border: 0; border-radius: 2.2rem; }
dialog.help::backdrop { background: rgba(10, 10, 16, 0.6); }
dialog.help h2 { font-size: 1.824rem; line-height: 1.1; font-weight: 600; letter-spacing: -0.02em; margin-block-end: 1.25rem; }
dialog.help dl { display: grid; grid-template-columns: auto 1fr; gap: 0.5rem 1.25rem; margin-block-end: 1.5rem; font-size: 0.941rem; }
.print-only { display: none; }
.filters { display: flex; flex-wrap: wrap; gap: 0.4rem; margin-block-start: 2.5rem; }
.filters .sym { --sz: 1.1rem; }
@media (max-width: 719px) {
  .filters--row { position: relative; flex-wrap: nowrap; overflow-x: auto; margin-inline: calc(var(--gut) * -1); padding: 4px var(--gut); scroll-padding-inline: var(--gut); scroll-snap-type: x proximity; scrollbar-width: none; }
  .filters--row > a { flex: none; scroll-snap-align: start; }
}
.blank { display: flex; align-items: center; gap: 1.25rem; margin-block-start: 4rem; }
.blank .sym { --sz: 3rem; color: var(--unk); }
.blank p { font-size: 1.6rem; line-height: 1.2; letter-spacing: -0.015em; }
.errpage ul { margin-block-start: 1.5rem; font-size: 1.353rem; }
.errpage li a { display: inline-flex; align-items: center; min-block-size: 2.75rem; }
.errpage .more { margin-block-start: 2.5rem; max-inline-size: none; }
.dt { inline-size: 100%; border-collapse: collapse; font-size: 0.941rem; }
.dt th, .dt td { padding: 0.7rem 0.9rem 0.7rem 0; text-align: end; white-space: nowrap; }
.dt tr { background: var(--specks); }
.dt th:first-child, .dt td:first-child { text-align: start; }
.dt thead th { font-size: 0.824rem; font-weight: 600; color: var(--muted); }
.dt--bars td, .dt--bars th { padding-block: 0.3rem; font-size: 0.824rem; }
.scroll { position: relative; overflow-x: auto; margin-block-start: 1.5rem; }
.scroll:focus-visible { outline-offset: -3px; }
@media (max-width: 379px) {
  .brand span { display: none; }
}
@media (max-width: 559px) {
  .brand, .tbtn, .disp > summary { padding-inline: 0.9rem; }
  .issue { padding-inline: 0.8rem; font-size: 0.824rem; }
  .issue__cd { display: none; }
  .eye__foot { flex-direction: column-reverse; justify-content: center; gap: 0.3rem; }
}
`

const styleHome = `
/* ═══ Under the field: what is wrong, then everything ══════════════════════ */
.urgent { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem 1rem; margin-block-end: 3rem; padding: 0.6rem 0.6rem 0.6rem 1.5rem; border-radius: 2rem; background: var(--ink); color: var(--bg); }
.urgent a { color: inherit; }
.urgent button { margin-inline-start: auto; }
.warns { display: grid; gap: 2.5rem 4rem; margin-block-start: clamp(2.5rem, 5vw, 4rem); grid-template-columns: repeat(auto-fit, minmax(min(100%, 24rem), 1fr)); }
.bull__label { display: none; }
.bull__head { display: flex; flex-wrap: wrap; align-items: center; gap: 0 0.6rem; max-inline-size: none; font-size: 1.6rem; line-height: 1.25; letter-spacing: -0.015em; }
.bull .sym { --sz: 1.6rem; }
.bull__name { font-weight: 600; }
.bull__head span { color: var(--st); }
.bull__line { padding-inline-start: 2.45rem; }
.bull a { display: inline-flex; align-items: center; min-block-size: 2.75rem; }
.bull__more { color: var(--muted); }
.rail { margin-block-start: 2.5rem; }
.rail ul { display: flex; flex-wrap: wrap; gap: 0.4rem; }
.sec { margin-block-start: clamp(6rem, 14vw, 12rem); scroll-margin-block-start: 2rem; content-visibility: auto; contain-intrinsic-size: auto 40rem; }
.sec__note { margin-block-start: 1.25rem; color: var(--muted); }
.sec h2 + h2, .sec div > .sec__h { margin-block-start: 5rem; }
.more { margin-block-start: 1.75rem; }
.more a { display: inline-flex; align-items: center; min-block-size: 2.75rem; }
.toolbar { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem 1.25rem; margin-block-start: 1.75rem; }
.tick { display: inline-flex; align-items: center; gap: 0.6rem; min-block-size: 2.75rem; font-size: 0.941rem; font-weight: 600; cursor: pointer; }
.tick input { inline-size: 1.35rem; block-size: 1.35rem; margin: 0; accent-color: var(--ink); }
.toolbar .field, label.field { position: static; display: inline-flex; align-items: center; min-block-size: 2.75rem; cursor: auto; }
.toolbar .field input, .toolbar .field select { min-block-size: 2.75rem; font: 400 0.941rem var(--sans); color: var(--ink); background: var(--surface); border: 1.5px solid var(--ctrl); padding-inline: 1.1rem; border-radius: 99px; }
.toolbar .field input { min-inline-size: 12rem; }
.empty button { margin-inline-start: 0.5rem; }

.tier { margin-block-start: 4rem; }
.tier__head { display: flex; align-items: center; gap: 0.25rem 1.25rem; padding-block-end: 0.75rem; background: var(--specks); }
.tier__label { font-size: 1.353rem; font-weight: 600; line-height: 1.2; letter-spacing: -0.012em; }
.tier__sum { flex: 1; min-inline-size: 0; font-size: 0.941rem; color: var(--muted); }
.tier__toggle { margin-inline-start: auto; }
.tier[data-collapsed] .tier__list { display: none; }
.svc { display: grid; grid-template-columns: 2.25rem minmax(0, 1fr) auto; grid-template-areas: 'sym main fig' 'trace trace trace'; gap: 0 1rem; padding-block: 1.75rem; background: var(--specks); scroll-margin-block: 2rem; }
.svc[data-flash] { outline: 3px solid var(--accent); outline-offset: 6px; border-radius: 1rem; }
.svc__sym { grid-area: sym; padding-block-start: 0.45rem; }
.svc__sym .sym { --sz: 2rem; }
.svc__main { grid-area: main; min-inline-size: 0; }
.svc__name { font-size: clamp(1.6rem, 1.3rem + 1.2vw, 2.4rem); font-weight: 600; line-height: 1.1; letter-spacing: -0.028em; }
.svc__name a { display: inline-flex; align-items: center; min-block-size: 2.75rem; color: var(--ink); text-decoration: none; overflow-wrap: anywhere; }
.svc__name a:hover { text-decoration: underline; }
.svc__word { font-weight: 600; }
.svc__flag { margin-inline-start: 0.5ch; font-weight: 600; white-space: nowrap; }
.svc__desc { margin-block-start: 0.2rem; font-size: 0.941rem; color: var(--muted); }
.svc__trace { grid-area: trace; margin-block-start: 0.9rem; min-inline-size: 0; }
.svc__fig { grid-area: fig; text-align: end; padding-block-start: 0.4rem; }
.svc__pct { display: block; font-size: clamp(1.6rem, 1.3rem + 1.2vw, 2.4rem); line-height: 1.1; font-weight: 600; font-variant-numeric: lining-nums proportional-nums; letter-spacing: -0.03em; }
.svc__unit { display: block; font-size: 0.824rem; color: var(--muted); }
body:has(#only-issues:checked) .svc[data-issue='false'] { display: none; }
body:has(#only-issues:checked) .tier:not(:has(.svc[data-issue='true'])) { display: none; }
html[data-density='compact'] .svc__desc { display: none; }
html[data-density='compact'] .svc { padding-block: 0.5rem; }
html[data-density='compact'] .svc__trace { margin-block-start: 0.1rem; }

/* ═══ Notices ══════════════════════════════════════════════════════════════ */
.note { display: flex; flex-wrap: wrap; align-items: center; gap: 0.1rem 1rem; margin-block-start: 0.75rem; padding: 0.5rem 0.5rem 0.5rem 1.5rem; background: var(--surface); border-radius: 2rem; }
.note p { max-inline-size: none; }
.note__w { font-weight: 700; }
.note a { display: inline-flex; align-items: center; min-block-size: 2.75rem; }
.note button { margin-inline-start: auto; }

/* ═══ Figures: each in a ring of its own ═══════════════════════════════════ */
.stats { margin-block-start: 2rem; }
.stat { padding-block: 1rem; background: var(--specks); }
.stat__row { display: flex; align-items: baseline; justify-content: space-between; gap: 1rem; }
.stat dd { font-size: 1.6rem; line-height: 1.1; font-weight: 600; letter-spacing: -0.025em; text-align: end; font-variant-numeric: proportional-nums lining-nums; }
.stat__w { display: flex; align-items: center; justify-content: flex-end; gap: 0.35rem; font-size: 0.824rem; font-weight: 600; letter-spacing: 0; }
.stat__w .sym { --sz: 1rem; }
.stat small { display: block; color: var(--muted); max-inline-size: 40ch; }

/* ═══ The days, the hours, the slowest, the budget ═════════════════════════ */
.cal__grid { position: relative; display: grid; grid-template-rows: repeat(7, auto); grid-auto-flow: column; grid-auto-columns: minmax(1.1rem, 3.4rem); gap: 5px; margin-block-start: 2rem; overflow-x: auto; padding: 4px; }
.cal__day { display: grid; place-items: center; aspect-ratio: 1; min-inline-size: 0; }
.cal__day .bar { max-inline-size: none; }
.hm__table { border-collapse: collapse; inline-size: 100%; min-inline-size: 44rem; font-size: 0.824rem; }
.hm__table th { font-weight: 600; text-align: start; color: var(--muted); padding: 0.2rem 0.4rem; white-space: nowrap; }
.hm__table th[scope='row'] { position: sticky; inset-inline-start: 0; background: var(--bg); color: var(--ink); font-size: 0.941rem; padding-inline-end: 0.8rem; z-index: 1; }
.hm__table th[scope='row'] a { color: var(--ink); text-decoration: none; display: inline-flex; align-items: center; min-block-size: 2.75rem; }
.hm__table td { padding: 2px 1px; text-align: center; }
/* An hour is a mark as large as its answers were slow. */
.hm__table td::before { content: ''; display: block; margin: auto; inline-size: calc(var(--n, 0) * 4px + 7px); aspect-ratio: 1; border-radius: 50%; background: var(--ok); }
.hm__table td[data-l='none']::before { inline-size: 3px; background: var(--unk); }
.hm__table td[data-l='1']::before { --n: 1; }
.hm__table td[data-l='2']::before { --n: 2; }
.hm__table td[data-l='3']::before { --n: 3; }
.hm__table td[data-l='4']::before { --n: 4; background: radial-gradient(circle, var(--bg) 38%, var(--warn) 46%); }
.lb { margin-block-start: 1.5rem; }
.lb li { display: grid; grid-template-columns: 2rem minmax(7rem, 14rem) minmax(0, 1fr) auto; align-items: center; gap: 0.25rem 1rem; padding-block: 0.35rem; background: var(--specks); }
.lb__rank { color: var(--muted); }
.lb__name { display: inline-flex; align-items: center; min-block-size: 2.75rem; color: var(--ink); text-decoration: none; font-weight: 600; }
.lb__track { display: grid; gap: 2px; }
.lb__avg, .lb__p95 { display: block; block-size: 10px; min-inline-size: 10px; background: var(--ok); -webkit-mask: var(--marks); mask: var(--marks); }
.lb__p95 { opacity: 0.5; }
.lb__v { text-align: end; white-space: nowrap; }
.budg { margin-block-start: 1.5rem; }
.budg li { display: grid; grid-template-columns: 2rem minmax(0, 1fr); gap: 0 1rem; padding-block: 1.1rem; background: var(--specks); }
.budg .sym { --sz: 1.6rem; margin-block-start: 0.3rem; }
.budg__top { display: flex; flex-wrap: wrap; gap: 0 1rem; align-items: baseline; }
.budg__name { font-weight: 600; font-size: 1.353rem; letter-spacing: -0.012em; }
.budg__word { font-weight: 600; font-size: 0.941rem; }
.budg__fig { margin-inline-start: auto; font-size: 1.6rem; font-weight: 600; letter-spacing: -0.02em; font-variant-numeric: proportional-nums lining-nums; }
.meter { block-size: 14px; margin-block: 0.35rem; background: var(--rule); --m: radial-gradient(circle at 50% 50%, #000 46%, transparent 49%) 0 50% / 14px 14px repeat-x; -webkit-mask: var(--m); mask: var(--m); }
.meter > span { display: block; block-size: 100%; background: var(--st); }
.budg small { color: var(--muted); display: block; }

/* ═══ Monitoring, feeds ════════════════════════════════════════════════════ */
.kv { display: grid; grid-template-columns: repeat(auto-fill, minmax(15rem, 1fr)); gap: 1.5rem 2.5rem; margin-block-start: 2rem; }
.kv dt { color: var(--muted); font-size: 0.941rem; }
.kv dd { font-size: 1.353rem; line-height: 1.25; font-weight: 600; letter-spacing: -0.012em; font-variant-numeric: proportional-nums lining-nums; }
.feeds { inline-size: 100%; border-collapse: collapse; margin-block-start: 1.5rem; font-size: 0.941rem; }
.feeds caption { white-space: nowrap; text-align: start; color: var(--muted); padding-block-end: 0.5rem; }
.feeds th, .feeds td { text-align: start; vertical-align: top; padding: 0.7rem 1.25rem 0.7rem 0; }
.feeds tr { background: var(--specks); }
.feeds th { font-weight: 600; }
.feeds thead th { color: var(--muted); font-size: 0.824rem; }
.feeds a { display: inline-flex; align-items: center; min-block-size: 2.75rem; margin-block: -0.6rem; }
.snip { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 0.25rem 1rem; align-items: center; margin-block-start: 0.75rem; padding: 0.8rem 0.8rem 0.8rem 1.5rem; background: var(--surface); border-radius: 1.8rem; }
.snip small { grid-column: 1 / -1; color: var(--muted); }

@media (min-width: 900px) {
  /* A heading stays beside what it heads, as the eye keeps a place. */
  .sec { display: grid; grid-template-columns: minmax(0, 5fr) minmax(0, 11fr); column-gap: clamp(2rem, 5vw, 6rem); align-items: start; }
  .sec > * { grid-column: 2; }
  .sec > h2 { grid-column: 1; grid-row: 1 / span 9; position: sticky; inset-block-start: 2.5rem; font-size: clamp(2.4rem, 0.9rem + 3vw, 4.4rem); }
  .sec > h2 + * { margin-block-start: 0; }
  .sec > h2 + div > :is(.stats, .budg, .kv, .sec__note, .incidents, .empty):first-child { margin-block-start: 0; }
  .sec div > .sec__h { font-size: 2rem; }
  .svc { grid-template-columns: 2.5rem minmax(0, 1fr) auto; }
  .svc__trace { padding-inline-start: 3.5rem; }
  .log { grid-template-columns: 11rem minmax(0, 1fr); }
  .log > * { grid-column: 2; }
  .log > .log__when { grid-column: 1; grid-row: 1 / span 3; padding-block-start: 0.7rem; }
  /* The figures pack as the marks do, each row half a place on from the last. */
  .stats { --w: calc((100% - 2.6rem) / 3.5); display: flex; flex-wrap: wrap; gap: 0 1rem; container-type: inline-size; }
  .stat { inline-size: var(--w); aspect-ratio: 1; margin-block-end: -1.2cqi; padding: 3cqi 2.4cqi; display: flex; flex-direction: column; align-items: center; justify-content: center; text-align: center; border-radius: 50%; background: var(--surface); }
  .stat:nth-child(6n + 4) { margin-inline-start: calc(var(--w) / 2 + 0.5rem); }
  .stat__row { flex-direction: column-reverse; align-items: center; gap: 0.2rem; }
  .stat dt { font-weight: 600; font-size: 0.882rem; line-height: 1.25; max-inline-size: 16ch; }
  .stat dd { text-align: center; font-size: 4.6cqi; }
  .stat__w { justify-content: center; margin-block-start: 0.2rem; }
  .stat small { font-size: 0.765rem; line-height: 1.3; margin-block-start: 0.3rem; max-inline-size: 23ch; text-wrap: balance; }
}
@media (min-width: 900px) and (max-width: 1239px) {
  .stats { --w: calc((100% - 1.6rem) / 2.5); }
  .stat:nth-child(6n + 4) { margin-inline-start: 0; }
  .stat:nth-child(4n + 3) { margin-inline-start: calc(var(--w) / 2 + 0.5rem); }
  .stat { margin-block-end: -1.6cqi; }
  .stat dd { font-size: 6.4cqi; }
}
@media (max-width: 559px) {
  .feeds, .feeds tbody, .feeds tr, .feeds th, .feeds td { display: block; }
  .feeds thead { display: none; }
  .feeds tr { padding-block: 0.9rem; }
  .feeds th, .feeds td { padding: 0 0 0.2rem; overflow-wrap: anywhere; }
  .feeds a { margin-block: 0; }
  .lb li { grid-template-columns: 1.5rem minmax(0, 1fr) auto; }
  .lb__track { grid-column: 2 / -1; }
}
`

const styleStation = `
/* ═══ Station sheet ════════════════════════════════════════════════════════ */
.st__crumb { margin-block-end: 0; }
.st__crumb a { display: inline-flex; align-items: center; min-block-size: 2.75rem; }
.svc__flag { margin-inline-start: 0.5ch; font-weight: 600; white-space: nowrap; }
.st__big small { font-size: 1.353rem; font-weight: 600; letter-spacing: 0; margin-inline-start: 0.35rem; color: var(--muted); }
.st__cap { color: var(--muted); font-size: 0.882rem; }
.st__dl { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 1rem 2rem; align-content: start; }
.st__dl dt { font-size: 0.824rem; color: var(--muted); }
.st__dl dd small { font-size: 0.941rem; font-weight: 400; color: var(--muted); letter-spacing: 0; }
.blk__body { min-inline-size: 0; }
.blk__body > * + * { margin-block-start: 1rem; }
.blk h3, .dist__title { font-size: 0.882rem; font-weight: 600; color: var(--muted); margin-block-start: 1.25rem; }
.kvl { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0.6rem 1.5rem; }
.kvl dt { font-size: 0.824rem; color: var(--muted); }
.kvl dd { font-size: 0.941rem; font-variant-numeric: proportional-nums lining-nums; overflow-wrap: anywhere; }
.plot { display: block; overflow: visible; inline-size: 100%; block-size: auto; max-inline-size: none; }
.plot--narrow { display: none; }
.plot text { font: 400 12px var(--sans); fill: var(--muted); font-variant-numeric: proportional-nums; }
.plot text.pl-blabel { fill: var(--ink); font-weight: 600; }
.pl-grid { stroke: var(--rule); stroke-width: 1; }
.pl-budget { stroke: var(--ink); stroke-linecap: round; stroke-dasharray: 0 5; stroke-width: 2.5; fill: none; }
.pl-avg { fill: none; stroke: var(--ok); stroke-linecap: round; stroke-width: 4; stroke-linejoin: round; }
.pl-p95 { fill: none; stroke: var(--ok); stroke-width: 3; stroke-linecap: round; stroke-dasharray: 0 6; }
.pl-fail { stroke: var(--warn); stroke-width: 5; stroke-linecap: round; }
.plotkey { display: flex; flex-wrap: wrap; gap: 0.25rem 1.25rem; font-size: 0.824rem; color: var(--muted); margin-block-start: 0.3rem; }
.plotkey svg { inline-size: 26px; block-size: 8px; vertical-align: middle; margin-inline-end: 0.35rem; }
.plotwrap { max-inline-size: none; }
.pl-area { fill: none; }
.pl-minor { stroke: var(--rule); stroke-width: 0.5; }
.histo { display: grid; gap: 4px; margin-block-start: 0.9rem; }
.histo li { display: grid; grid-template-columns: 4.6rem minmax(0, 1fr); align-items: center; }
.histo__label { order: -1; font-size: 0.824rem; color: var(--muted); white-space: nowrap; }
.dist__legend { display: flex; flex-wrap: wrap; gap: 0.2rem 1.25rem; font-size: 0.824rem; color: var(--muted); margin-block-start: 0.4rem; }
.cats li { display: grid; grid-template-columns: 8rem minmax(0, 1fr) 3rem; gap: 0.75rem; align-items: center; font-size: 0.882rem; }
.cats__n { text-align: end; }
.checks .sym { --sz: 1.1rem; }
.checks__info { color: var(--muted); overflow-wrap: anywhere; }
details.every { margin-block-start: 1rem; }
details.every summary { display: inline-flex; align-items: center; min-block-size: 2.75rem; cursor: pointer; font-weight: 600; font-size: 0.941rem; }

.st__run { margin-block-start: 1rem; }
.st__fig { display: grid; gap: 2.5rem 4rem; margin-block-start: clamp(3rem, 6vw, 5rem); }
.st__big { font-size: clamp(5rem, 2rem + 14vw, 15rem); line-height: 0.86; font-weight: 600; letter-spacing: -0.055em; font-variant-numeric: proportional-nums lining-nums; }
.st__dl dd { font-size: 2.2rem; line-height: 1.1; font-weight: 600; font-variant-numeric: proportional-nums lining-nums; letter-spacing: -0.03em; }
.blk { margin-block-start: clamp(5rem, 11vw, 9rem); content-visibility: auto; contain-intrinsic-size: auto 24rem; }
.blk__n { display: none; }
.blk h2 { font-size: var(--h2); line-height: 0.98; font-weight: 600; letter-spacing: -0.038em; margin-block-end: 1.5rem; text-wrap: balance; }
/* A bar is a row of marks, cut from a plain one. */
.histo__bar { display: block; block-size: 14px; inline-size: var(--v); min-inline-size: 2px; background: var(--ok); --m: radial-gradient(circle at 50% 50%, #000 46%, transparent 49%) 0 50% / 14px 14px repeat-x; -webkit-mask: var(--m); mask: var(--m); }
.phases, .dist, .cats__bar { display: flex; margin-block-start: 0.6rem; }
.phases, .dist { block-size: 18px; --m: radial-gradient(circle at 50% 50%, #000 46%, transparent 49%) 0 50% / 18px 18px repeat-x; -webkit-mask: var(--m); mask: var(--m); }
.phase, .dist__seg { display: block; block-size: 100%; background: var(--ok); }
.cats__bar { block-size: 10px; margin: 0; -webkit-mask: var(--marks); mask: var(--marks); }
.phase[data-k='dns'], .phase__key[data-k='dns'] { background: var(--unk); }
.phase[data-k='connect'], .phase__key[data-k='connect'] { background: var(--maint); }
.phase[data-k='tls'], .phase__key[data-k='tls'] { background: var(--ink); }
.phase[data-k='transfer'], .phase__key[data-k='transfer'] { background: var(--muted); }
.dist__seg[data-k='3xx'], .dist__key[data-k='3xx'] { background: var(--maint); }
.dist__seg[data-k='4xx'], .dist__key[data-k='4xx'] { background: var(--warn); }
.dist__seg[data-k='5xx'], .dist__seg[data-k='none'], .dist__key[data-k='5xx'], .dist__key[data-k='none'] { background: var(--down); }
.checks li { display: grid; grid-template-columns: 2rem 6.2rem 5rem minmax(0, 1fr); gap: 0 0.75rem; align-items: center; padding-block: 0.5rem; background: var(--specks); font-size: 0.941rem; }

@media (min-width: 900px) {
  .st__fig { grid-template-columns: auto minmax(0, 1fr); align-items: end; }
  .st__dl { grid-template-columns: repeat(3, minmax(0, 1fr)); justify-content: end; }
  .blk { display: grid; grid-template-columns: minmax(0, 5fr) minmax(0, 11fr); column-gap: clamp(2rem, 5vw, 6rem); align-items: start; }
  .blk > header { position: sticky; inset-block-start: 2.5rem; }
  .blk h2 { font-size: clamp(2.2rem, 0.9rem + 2.4vw, 3.6rem); }
  .blk--2 .blk__body { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0 3rem; }
  .blk--2 .blk__body > * { margin-block-start: 0; }
}
@media (max-width: 559px) {
  .dt.stack thead { display: none; }
  .dt.stack tr { display: grid; grid-template-columns: 1fr 1fr; gap: 0 1rem; padding-block: 0.7rem; }
  .dt.stack td, .dt.stack th { border: 0; padding: 0.15rem 0; text-align: start; white-space: normal; }
  .dt.stack td::before { content: attr(data-l); display: block; font-size: 0.824rem; color: var(--muted); }
  .plot--wide { display: none; }
  .plot--narrow { display: block; }
  .checks li { grid-template-columns: 1.5rem 5.6rem 4.4rem minmax(0, 1fr); gap: 0 0.35rem; font-size: 0.82rem; }
  .cats li { grid-template-columns: 6rem minmax(0, 1fr) 2.5rem; }
  .st__dl dd { font-size: 1.824rem; }
  .kvl { grid-template-columns: minmax(0, 1fr); }
}
`

const stylePages = `
.mo { margin-block-start: clamp(5rem, 11vw, 9rem); }
.mo__n { display: none; }
.mo__t { font-size: var(--h2); line-height: 0.98; font-weight: 600; letter-spacing: -0.038em; }
.fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 13rem), 1fr)); gap: 1.5rem 2rem; margin-block-start: 3rem; }
.upd, .rep { margin-block-start: clamp(5rem, 11vw, 9rem); }
.ti { padding-block: 1.75rem; background: var(--specks); }

/* ═══ Archive: record rail, months ═════════════════════════════════════════ */
.rail-scroll { margin-block-start: 3rem; overflow-x: auto; }
.rl { display: block; overflow: visible; max-inline-size: none; direction: ltr; }
@media (max-width: 899px) { .rail-scroll { direction: rtl; } }
.rl text { font: 400 12px var(--sans); fill: var(--muted); font-variant-numeric: lining-nums; }
.rl .rl__nl { fill: var(--ink); font-weight: 600; }
.rl__ax, .rl__mo { stroke: var(--ctrl); stroke-width: 2.5; stroke-linecap: round; stroke-dasharray: 0 9; }
.rl__now { stroke: var(--ink); stroke-width: 1; stroke-dasharray: 3 2; }
.rl__t { stroke: var(--ctrl); stroke-width: 2; }
.rl use { color: var(--ink); }
.rl__hit { fill: transparent; }
.rl__a:hover .rl__hit { fill: var(--surface); }
.rl__a:focus-visible { outline: none; }
.rl__a:focus-visible .rl__hit { stroke: var(--accent); stroke-width: 3; fill: var(--surface); }
.mo__h { display: flex; align-items: baseline; gap: 0.75rem; font-weight: 400; }
.mo__sum { margin-block-start: 0.75rem; color: var(--muted); font-size: 0.941rem; }
.mo .log { grid-template-columns: minmax(0, 1fr); gap: 0.15rem; }
.mo .log > .log__when { grid-row: auto; padding-block-start: 0; }

/* ═══ Incident: fields, duration, ruler, updates ════════════ */
.fields dt { font-size: 0.941rem; color: var(--muted); }
.fields dd { display: flex; flex-wrap: wrap; align-items: center; gap: 0.1rem 0.45rem; font-size: 1.353rem; line-height: 1.25; font-weight: 600; letter-spacing: -0.012em; overflow-wrap: anywhere; }
.fields dd a { display: inline-flex; align-items: center; min-block-size: 2.75rem; }
.fields .sym { --sz: 1.125rem; color: var(--ink); }
.inc__time { margin-block-start: 2rem; }
.dur { display: flex; align-items: baseline; flex-wrap: wrap; gap: 0 0.25rem; max-inline-size: none; font-weight: 700; line-height: 1; font-variant-numeric: tabular-nums lining-nums; letter-spacing: -0.03em; }
.dur__n { font-size: clamp(3.75rem, 2.4rem + 5.6vw, 5.176rem); }
.dur small { margin-inline-end: 0.6rem; font-size: 1.824rem; font-weight: 600; letter-spacing: 0; color: var(--muted); }
.rl2 { position: relative; margin-block-start: 0.5rem; padding-block: 1.9rem 2rem; }
.rl2__bar { display: flex; block-size: 20px; --m: radial-gradient(circle at 50% 50%, #000 46%, transparent 49%) 0 50% / 20px 20px repeat-x; -webkit-mask: var(--m); mask: var(--m); }
.rl2__span { display: block; block-size: 100%; background: var(--maint); }
.rl2[data-impact='minor'] .rl2__span { background: var(--warn); }
.rl2:is([data-impact='major'], [data-impact='critical']) .rl2__span { background: var(--down); }
.rl2__run { display: block; block-size: 100%; background: var(--unk); opacity: 0.5; }
.rl2__ticks { position: absolute; inset: 0; }
.rl2__t { position: absolute; inset-block: 1.6rem 1.6rem; inline-size: 2px; margin-inline-start: -1px; background: var(--ink); }
.rl2__l { position: absolute; inline-size: max-content; font-size: 0.824rem; line-height: 1.2; font-variant-numeric: proportional-nums lining-nums; transform: translateX(-50%); }
.rl2__l--a { inset-block-end: calc(100% + 0.25rem); }
.rl2__l--b { inset-block-start: calc(100% + 0.25rem); }
.rl2__l--s { transform: none; }
.rl2__l--e { transform: translateX(-100%); }
[dir='rtl'] .rl2__l { transform: translateX(50%); }
[dir='rtl'] .rl2__l--s { transform: none; }
[dir='rtl'] .rl2__l--e { transform: translateX(100%); }
.rl2__t[data-k='now'] { background: none; border-inline-start: 2px dashed var(--ink); }
.rl2__run-l { position: absolute; inset-inline-end: 0; inset-block-end: 0.15rem; font-size: 0.824rem; color: var(--muted); }
.rl2__cap { margin-block-start: 0.5rem; font-size: 0.882rem; color: var(--muted); }
.timeline { margin-block-start: 1rem; }
.ti__h { display: flex; flex-wrap: wrap; align-items: center; gap: 0.1rem 1rem; font-size: 0.824rem; }
.ti__w { display: inline-flex; align-items: center; gap: 0.4rem; font-weight: 700; }
.ti__w .sym { --sz: 1.125rem; color: var(--ink); }
.ti__t { color: var(--muted); }
.ti__b { margin-block-start: 0.35rem; font-size: 1.0625rem; line-height: 1.6; }
.rep__b { margin-block-start: 1rem; max-inline-size: 62ch; white-space: pre-wrap; font-size: 1.0625rem; line-height: 1.6; }

/* ═══ Report: the summary table ════════════════════════════════════════════ */
.rp { margin-block-start: 1.5rem; }
.dt--report th[scope='row'] { font-weight: 700; font-variant-numeric: normal; }
.dt--report th[scope='row'] a { display: inline-flex; align-items: center; min-block-size: 2.75rem; color: var(--ink); text-decoration: none; }
.dt--report th[scope='row'] a:hover { text-decoration: underline; text-decoration-thickness: 2px; }
.dt--report td { font-size: 1.353rem; font-weight: 600; font-variant-numeric: proportional-nums lining-nums; }
[data-f] { opacity: 0.45; }
.dt--report td.tgt { display: table-cell; font-size: 0.941rem; }
.tgt .sym { --sz: 1.25rem; margin-inline-end: 0.4rem; color: var(--st); }
.dt--report .rp__days, .dt--report .rp__dh { padding-inline-end: 0; text-align: start; }
.dt--report thead th.rp__dh { vertical-align: bottom; }
.rp__dh > span { display: block; margin-block-end: 0.25rem; }
.dayax { display: grid; grid-template-columns: repeat(var(--n), minmax(0, 1fr)); gap: 1px; inline-size: calc(var(--n) * 16px); max-inline-size: 100%; margin-block-start: 0.15rem; font-size: 0.765rem; font-weight: 400; line-height: 1.3; color: var(--muted); font-variant-numeric: tabular-nums lining-nums; text-align: start; }
.dayax span { grid-row: 1; white-space: nowrap; border-inline-start: 1px solid var(--ctrl); padding-inline-start: 2px; }
.dayax--row { display: none; }
.legend--rp { margin-block-start: 1.25rem; }
.strip--m { --h: 28px; inline-size: calc(var(--n) * 16px); max-inline-size: 100%; }
.dt--report tfoot tr { background: none; }
.dt--report tfoot td { padding-block: 2.5rem 0.5rem; white-space: normal; text-align: start; font-size: 1.824rem; line-height: 1.2; font-weight: 600; }

@media (min-width: 900px) {
  .mo, .upd, .rep { display: grid; grid-template-columns: minmax(0, 5fr) minmax(0, 11fr); column-gap: clamp(2rem, 5vw, 6rem); align-items: start; }
  .mo__h, .upd h2, .rep h2 { position: sticky; inset-block-start: 2.5rem; }
  .mo__t, .upd h2, .rep h2 { font-size: clamp(2.2rem, 0.9rem + 2.4vw, 3.6rem); }
  .mo__sum, .timeline { margin-block-start: 0; }
  .rail-scroll { overflow-x: visible; }
  .rl { inline-size: 100%; block-size: auto; }
}
@media screen and (max-width: 719px) {
  .dt--report, .dt--report tbody, .dt--report tfoot, .dt--report tr, .dt--report td, .dt--report th[scope='row'] { display: block; }
  .dt--report { border-block-start: 0; }
  .dt--report thead { display: none; }
  .dt--report tr[data-status] { display: grid; grid-template-columns: 1fr 1fr; gap: 0.5rem 1rem; margin-block-start: 1.25rem; padding-block: 1rem; }
  .dt--report th[scope='row'] { grid-column: 1; font-size: 1.353rem; padding: 0; border: 0; text-align: start; white-space: normal; }
  .dt--report td { padding: 0; text-align: start; font-size: 1.353rem; }
  .dt--report td::before { content: attr(data-l); display: block; font-size: 0.824rem; font-weight: 600; color: var(--muted); }
  .dt--report td.tgt { grid-column: 2; grid-row: 1; justify-self: end; align-self: center; font-size: 0.941rem; font-weight: 700; }
  .dt--report td.tgt::before { display: none; }
  .dt--report td.rp__days { grid-column: 1 / -1; }
  .dt--report td.rp__days::before { display: none; }
  .strip--m { --h: 28px; inline-size: 100%; }
  .dayax--row { display: grid; inline-size: 100%; }
  .dt--report tfoot td { padding-block: 1rem 0; font-size: 1.353rem; }
}
`

const stylePrefs = `
/* ═══ Preferences ══════════════════════════════════════════════════════════ */
@media (prefers-contrast: more) {
  :root { --rule: var(--ctrl); --muted: var(--ink); }
}
@media (forced-colors: active) {
  .field, .bar, .keybar, .meter, .histo__bar, .phases, .dist, .lb__track, .cats__bar, .rl2__bar { forced-color-adjust: none; }
  :root { --f-near: CanvasText; --f-far: CanvasText; --ok: CanvasText; --unk: GrayText; }
  .sym { color: CanvasText; }
  .bull, .note, .snip { border-color: CanvasText; }
}
@media print {
  * { animation: none !important; }
  :root { color-scheme: light; --bg: #fff; --surface: #fff; --ink: #000; --muted: #333; --rule: #999; --ctrl: #555; }
  html, body { background: #fff; }
  .topbar, .toolbar, .rail, .tools, .toast, .tier__toggle, .note button, .urgent button, .skip, .foot, .rp__nav, .field, .eye__names, .eye__foot, .read, .links, .filters, .rail-scroll { display: none !important; }
  @page { size: A4 portrait; margin: 14mm; }
  .print-only { display: block; margin-block-start: 0.5rem; font-size: 0.941rem; }
    .fields { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  .dt--report tr, .ti, .log { break-inside: avoid; }
  .dt--report td, .dt--report th { font-size: 0.82rem; padding-inline-end: 0.4rem; }
  .strip--m { inline-size: calc(var(--n) * 7px); --h: 16px; }
  .dt--report tfoot td { font-size: 1.1rem; }
  .sec, .blk { content-visibility: visible; break-inside: avoid-page; }
  .svc { break-inside: avoid; }
  [data-range='hours'], [data-range='days'] { display: grid !important; }
  div[data-range] { display: flex !important; }
  a { color: #000; }
  .eye__in { display: block; }
  .eye, .eye__in, .js .eye--time { min-block-size: 0; block-size: auto; position: static; contain: none; }
  .fovea { position: static; inline-size: auto; block-size: auto; margin: 0; display: block; text-align: start; background: none !important; color: #000 !important; }
  .fovea__say { inline-size: auto; opacity: 1 !important; }
  .fovea__line { margin-inline: 0; max-inline-size: none; font-size: 1.1rem; }
  .verdict__h1, .pg__h1 { font-size: 2.4rem; }
  .words { padding-block-start: 1rem; }
  .sec, .blk, .mo, .upd, .rep { margin-block-start: 1.5rem; }
}
`
