# RMH Capital: building a page on the tape

Every RMH Capital page reads sideways. The document never scrolls. Each page renders one `<Tape>`, whose scroller is
the only scroll container and runs the full height of the screen, under the top bar and the rail (both glass). Inside
it, `<Panel>`s and `<Stack>`s sit side by side, and the end panel (the site index on deep green) is the last panel:
the tape ends exactly on it. Wheel, keys, touch and the rail's Back and Forward buttons all move the tape. On narrow
screens it still moves sideways: panels shrink to the screen's width, and touch snaps to them.

`Layout.tsx` provides the root (`.rmhc-root`), the skip link and the top bar. A page provides only its tape. The
journey (`/rmh-capital`, `/firm`, `/businesses`, `/deals`) is one tape in four chapters, rendered by the layout
itself: see [The journey](#the-journey).

## A page in 30 lines

```tsx
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { DEAL_AMOUNT_USD, usdInWords } from './content/amounts';
import { DEAL_IDS, getDeal } from './content/deals';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { Column, Columns } from './ui/Columns';
import { Cta } from './ui/Cta';
import { Figure } from './ui/Figure';
import { magnitudeOf } from './ui/magnitude';
import { Prose } from './ui/Prose';
import { Ticket } from './ui/Ticket';

export default function ExamplePage() {
  const { t, i18n } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const deals = DEAL_IDS.map((id) => getDeal(t, id)).sort((a, b) => DEAL_AMOUNT_USD[a.id] - DEAL_AMOUNT_USD[b.id]);
  return (
    <Tape axis={{ label: axes.deals, readout: (x) => usdInWords(t, 10 ** x, i18n.language) }}>
      <Panel size="lead" tick={t('ax-example-tick-lead', { defaultValue: 'Overview' })} x={0} labelledBy="ex-title">
        <h1 id="ex-title" className="rc-t-mega rc-shift">{t('ax-example-title', { defaultValue: 'To scale.' })}</h1>
        <Prose paras={[t('ax-example-lede', { defaultValue: 'Every transaction, by its size.' })]} />
        <Cta to="/rmh-capital/contact" variant="solid">{t('contact-us', { defaultValue: 'Contact us' })}</Cta>
      </Panel>
      {deals.map((d) => (
        <Panel key={d.id} id={d.id} size="col" tick={d.tomb.date} x={Math.log10(DEAL_AMOUNT_USD[d.id])}>
          <Ticket deal={d} heading="h2" />
        </Panel>
      ))}
      <Panel size="auto" tone="tint" tick={t('ax-example-tick-sum', { defaultValue: 'In sum' })}>
        <Columns as="ul">
          <Column as="li" size="narrow"><Figure value="4" label={t('ax-example-n', { defaultValue: 'Deals' })} size="large" /></Column>
          <Column as="li" size="narrow"><Figure value="$955" unit="bn" amount={955e9} magnitude={magnitudeOf(955e9)} size="large" shift /></Column>
        </Columns>
      </Panel>
    </Tape>
  );
}
```

What that does:

- **`Tape`** takes the page's `axis`. `label` is what x means on this page; take it from `useAxes()` so the rail and
  the menu agree, and make it true for the whole page, not only part of it. It is a plain name: where x is a
  quantity, the quantity and its unit ("US dollars, log scale", "Year", "Longitude"); elsewhere the page's own name
  ("Strategy"), never a slogan. The menu prints it beside a page only where it is a quantity. `readout(x)` prints the rail's flag for
  panels that carry an `x`, interpolating between them. Without `readout`, or on a panel without `x`, the flag
  prints the panel's `tick`. The server prints the first readout and the stop count, so nothing changes on
  hydration. `count: false` drops the stop count ("3 / 11") for a page whose readout already counts, so the rail
  never shows two numbers that disagree: the article passes it, because its readout is "Page n of m".
- **`Panel`** is one stretch: full height, content `--rc-pad` in from its edges, one top offset everywhere. `tick`
  is its label on the axis. It is hidden from assistive tech (an echo of the panel's heading or position), so put
  nothing in a tick the panel does not also say. `id` or `tick` makes it a stop for Back, Forward, PageUp, PageDown
  and Space. A stop move goes at most 80% of a screen, so a wide panel is read, not skipped. `tone="deep"` re-maps
  the ink tokens, so every primitive inside it follows. On a live tape a tick keeps only its mark on the axis: the
  rail's flag names the panel at the marker, the minimap draws the page and the crosshair names the panel under
  the pointer, so no name prints twice (server HTML keeps the labels).
- **Motion** is CSS classes only, and nothing rests half-done: what a reader can stop on is either finished or timed,
  never scrubbed. Each is a no-op under reduced motion and under the site's Still setting:
  - `rc-drift`: a small parallax. Set `--rc-drift` to change it.
  - `rc-shift`: emerald to cobalt ink, for large type and figures only. Write it with `<Ink>` (ink/), which renders
    the class; its gradient box is padded on every side so no glyph is cut.
  - `rc-draw` (and the company arc, `ArcSegment`, with no class to add): draws itself forward over 0.9s once 30% of
    it is on screen. Timed, so it works under RTL too.
  - Stack items rise in (time-based) the first time they show in a pinned stack's window.
  - Never put `view(inline)` timelines on anything inside a stack's frame: the frame is pinned while the timeline
    keeps running. Key it to `--rc-sp` or `tapeStore` instead.
- **Input.** Wheel, keys, touch, the rail and keyboard focus all move the tape. The keys are heard on the
  document, so they work with focus on `<body>` (a fresh load, after a click on blank space, after a client-side
  navigation); never inside a field or while the menu is open. Keyboard focus that lands on something clipped at a
  side of the screen brings it into view with a 32px margin (pointer focus does not). A malformed `#hash` is read as
  it stands.

## Components and primitives

| Import                     | Props                                                                                                                                                        | Renders                                                                                                                                             |
| -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| `tape/Tape`                | `axis {label, readout?, initial?}`, `footer = true`, `tone 'paper'\|'deep'`, `className`, `chapter` (a tape of chapters: where it opens), `restorationId` | `.rc-tape[data-tone]` > `.rc-scroller` > `.rc-track`, plus `.rc-rail`                                                                               |
| `tape/Chapter`             | `id`, `path`, `label`, `axis {label, readout?}`, `tone 'paper'\|'tint'\|'deep'`, `className`                                                                | `div.rc-chapter.rc-tone-{tone}[data-rc-chapter]`: a flex row of the chapter's panels that paints its ground. See [The journey](#the-journey) |
| `tape/Panel`               | `id`, `tick`, `x`, `stop`, `tone 'paper'\|'tint'\|'deep'`, `size 'lead'\|'read'\|'col'\|'screen'\|'auto'`, `as` (incl. `footer`), `labelledBy`, `label`, `role`, `end`, `className`, `style` | `.rc-panel.rc-panel--{size}.rc-tone-{tone}` with `data-rc-panel`, `data-tick`, `data-x` and `data-stop`, then `.rc-tick`                            |
| `tape/Stack`, `StackItem`  | Stack: `id`, `tick`, `x`, `variant 'column'\|'cards'\|'scenes'`, `labelledBy`, `aside`, `axis`, `tone`, `className`. StackItem: `id`, `tick`, `x`, `labelledBy`, `as`, `className` | `section.rc-stack[data-rc-stack]` > `.rc-stack-frame` > `.rc-stack-aside` (aside, `nav.rc-stack-index`), `.rc-stack-y`, `.rc-stack-window` > `.rc-stack-col` > `.rc-stack-item[data-rc-item]`. One stop per item |
| `tape/Break`               | `label`, `from`, `to`, `tone`, `className`                                                                                                                  | `.rc-panel.rc-break[role=separator]`: a 0.3-screen panel with two slashes on an axis line; the readout runs `from` to `to` across it. Not a stop |
| `chrome/EndPanel`          | none (`<Tape>` renders it; `footer={false}` leaves it out)                                                                                                   | `footer.rc-panel--screen.rc-endp[data-rc-end-panel]`: the 3D hexagon (`HexMark`) beside the wordmark in ink, then the motto and the site index in four equal columns, then the disclaimer, the satire notice (its only place), the copyright and "Back to RMH Studios" (the one hero glass control) |
| `tape/store`               | `tapeStore.get()`, `.subscribe(fn)`, `useTapeState(select)`                                                                                                  | The tape's state for anything outside useTape: `pos`, `max`, `progress`, `viewport`, `moving`, `atEnd`, `stacks[id] {p, current, pinned}`, `map` (the tape to scale, see [The minimap](#the-minimap)), `readout` (what the flag reads), `stop` and `stopCount`, `ground` (`paper` or `deep`: under the middle of the screen), and on the journey `chapter` (the id under the marker) and `chapters[] {id, path, label, start, end}`. Written on every tape update; reset when the tape unmounts. `chapterTravel.to(path, hash?)` is the journey's travel, for links |
| `ui/Plate`                 | `name` (`ui/plates.ts`), `alt`, `sizes`, `loading 'lazy'\|'eager'`, `className`                                                                              | `img.rc-plate` with its `srcset`: a picture of people at work from `public/rmh-capital/plates/`. No caption and no credit line, alt text only. Size the box in the page's CSS; the image covers it. Each picture once across the site |
| `ui/ScaleNote`             | `usd`, `others?`, `className`                                                                                                                                | `span.rc-scale-note[aria-hidden]`: a small log strip from $1 to $10 trillion under a money figure, a tick per power of ten and the amount's dot (others hollow). The figure says the amount; the strip only places it |
| `ui/Columns`, `ui/Column`  | Columns: `as 'div'\|'ul'\|'ol'\|'dl'`, `label`. Column: `as 'div'\|'li'\|'article'`, `size 'col'\|'read'\|'narrow'`                                         | `.rc-cols` > `.rc-col.rc-col--{size}`, separated by hairlines                                                                                       |
| `ui/Figure`                | `value`, `unit`, `label`, `amount`, `magnitude`, `size 'giant'\|'large'\|'medium'\|'small'`, `shift`, `transitionName`                                       | `.rc-figure.rc-figure--{size}` > `.rc-figure-n` (+ `.rc-figure-unit`) and `.rc-figure-k`. Width (`font-stretch`) encodes `magnitude` (0 to 1)       |
| `ui/Ticket`                | `deal`, `id`, `heading 'h2'\|'h3'\|'h4'`, `travel = true`                                                                                                    | `a.rc-ticket`: the whole card links to the deal, named by its heading (the parties) with the date, amount, what and role as its description; the date is `<time dateTime>` (`deal.iso`); its figure shares a view-transition name with the deal page |
| `ui/Cta`                   | `to`, `search`, `hash`, `variant 'solid'\|'line'\|'text'`, `onClick`                                                                                         | `a.rc-cta.rc-cta--{variant}`, or `button` without `to`; `.rc-cta-label` and `.rc-cta-arrow`                                                         |
| `ui/CapLink`               | anchor attributes plus `to`, `search`, `hash`                                                                                                                | The router `Link`, with the page-slide view transition. `aria-current` is only what you pass: the router's own active marking is dropped. The top bar and menu pass `isCurrent(pathname, to)`: `page` on the page itself, `true` on its section's children |
| `ui/Prose`                 | `paras` or `children`, `split`, `size 'read'\|'col'`                                                                                                         | `.rc-prose`; `split` lays out one column per paragraph (`.rc-prose-split`)                                                                          |
| `ui/Quote`                 | `text`, `by`, `role`, `size 'large'\|'medium'`                                                                                                               | `figure.rc-quote`                                                                                                                                   |
| `ui/ArcSegment`            | `index`, `count`                                                                                                                                             | One station's piece of the company arc (`.rc-arc`). Put `.rc-arc-host` on its panel                                                                 |
| `ui/SatireNotice`          | none                                                                                                                                                         | `p.rc-notice`. Only the end panel shows it                                                                                                          |
| `content/amounts`          | `DEAL_AMOUNT_USD`, `usdInWords(t, dollars, i18n.language)`, `usdParts(dollars)`                                                                              | Dollars in words for an axis readout or a label ("$3.2 thousand"), the number in the reader's locale, the sign and unit through `t()`             |

Type classes: `rc-t-mega`, `rc-t-display`, `rc-t-title`, `rc-t-head`, `rc-t-body`, `rc-t-small`, `rc-t-axis` and
`rc-t-figure`. Under 820px `rc-t-mega` and `rc-t-display` are capped by the screen's width as well (13.5vw and
11.5vw), so every page's h1 and closing heading share one phone size and a long word fits: do not add a page's own
`min(…, vw)` cap. Helpers: `rc-actions` (a row of CTAs), `rc-end` (to the foot of the panel) and
`rc-visually-hidden` (text for assistive tech only, such as a table's `<caption>`).

## A stack in ten lines

A stack is the way to put more on a screen than fits: the tape pins, the column scrolls up, the tape moves on.

```tsx
<Stack id="platform" tick={t('ax-firm-tick-platform', { defaultValue: 'The platform' })} labelledBy="platform-h"
  aside={<>
    <Ink as="h2" id="platform-h" className="rc-t-display">{t('platform-heading', { defaultValue: '…' })}</Ink>
    <p className="rc-t-body">{t('platform-lede', { defaultValue: '…' })}</p>
  </>}>
  {items.map((c) => (
    <StackItem key={c.id} id={c.id} tick={c.title} labelledBy={`${c.id}-h`}>
      <h3 id={`${c.id}-h`} className="rc-t-title">{c.title}</h3><p className="rc-t-body">{c.body}</p>
    </StackItem>
  ))}
</Stack>
```

`journey/FirmChapter.tsx` (the platform) is the working example. The aside holds the heading; the index and y-axis are made
from the items' ticks. Give items `x` to make the readout interpolate through them (history years, dollars). Put
anything that follows the run in the aside and read `--rc-sp` (CSS, 0 to 1) or `tapeStore.get().stacks[id]` (in a
`gsap.ticker` callback). Pinned needs a fine pointer and a screen at least 820px wide and 31.25em tall; everywhere
else the stack is one screen wide and scrolls down natively, all items shown, so write items that read in a column.

## The journey

`/rmh-capital`, `/rmh-capital/firm`, `/rmh-capital/businesses` and `/rmh-capital/deals` are one tape
(`Journey.tsx`) in four chapters: Opening, The firm, Businesses, Deals, then the end panel. Insights, Careers, Contact
and every detail page stay pages with their own tape.

```tsx
// journey/DealsChapter.tsx: a chapter component returns ONE <Chapter>; its panels and stacks are its direct children
export function DealsChapter() {
  const { t, i18n } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  return (
    <Chapter id="deals" path="/rmh-capital/deals" label={t('nav-deals', { defaultValue: 'Deals' })}
      axis={{ label: axes.deals, readout: (x) => usdInWords(t, 10 ** x, i18n.language) }} tone="deep" className="rc-deals">
      <Panel size="lead" tone="deep" tick={t('ax-deals-tick-lead', { defaultValue: 'Overview' })}>…</Panel>
      …
    </Chapter>
  );
}
```

- **Writing a chapter.** Its panels and stacks go directly inside `<Chapter>` (fragments and arrays are fine, a
  component wrapping them is not): the tape reads them on the server for the rail's first readout and the stop
  count. Headings start at h2; the opening holds the document's only h1. `tone` paints the chapter's ground (a deep
  chapter is deep end to end) and `className` scopes its stylesheet, as a page's `<Tape className>` did. A
  view-transition name must be unique in the document: only one chapter may carry a business's or a deal's (the
  opening's slips pass `travel={false}`).
- **The axis follows the chapter.** While the marker is in a chapter, the rail prints its `axis.label` (a short
  crossfade, instant under reduced motion and Still) and reads its panels with its `readout`; the tape takes its
  tone. The chapter begins where the marker reaches its first panel's tick.
- **The address follows the tape.** 150ms after the marker settles in another chapter, the address is replaced with
  the chapter's `path` (no remount, no scroll jump, no view transition), so the title and the top bar follow. A fast
  run through three chapters writes once.
- **Links travel.** A `CapLink` to a chapter while the journey is on screen eases the tape there (power3.inOut,
  about 0.9s for three screens, at most 1.5s; instant under reduced motion), then pushes the address and moves focus
  to the chapter's first heading (or the element the hash names), made focusable with `tabindex="-1"` and marked
  `data-rc-arrival` (no ring is drawn on it), so keyboard and screen-reader users arrive too. From any other
  page it navigates, and the journey opens at that chapter: the server marks the chapter with
  `scroll-initial-target` (Chromium places the tape there before any script runs), and useTape places it again in a
  layout effect once stacks are measured, before the first paint after hydration. Other browsers show the opening
  until hydration. The tape holds that chapter at the screen's start through late layout only until something other
  than the engine moves it (the reader, a script, the scrollbar, a restore): any scroll the engine did not write
  itself releases the hold, so an address change never puts the tape back.
- **Routing.** The four routes render nothing; `Layout.tsx` renders `<Journey chapter>` whenever the matched route
  is one of them (`journey/paths.ts`), so moving between them never remounts it. Their `head` is unchanged.
- **History.** The scroller has one restoration id (`rc-journey`) at all four addresses: Back from a business, a
  deal or any page returns to the place the reader left. Back and Forward between chapter entries put the tape where
  it stood in that entry (a travel records where it left).
- **Top bar and menu** mark the chapter under the marker as the current page.

## What the engine provides

- **Custom properties.** On `.rmhc-root`: `--rc-h` (the room between the bars), `--rc-pt`, `--rc-foot`, `--rc-pad`,
  `--rc-bt` (the top bar's height) and `--rc-bb` (the rail's height with the safe area), `--rc-bar-ground` (the bars'
  ground: the ground under the middle of the screen). On a stack: `--rc-run`, `--rc-over` (px) and `--rc-sp` (0 to 1, registered,
  inherited). On an item in the y-axis: `--f`. On the rail: `--rc-progress`.
- **Data attributes.** On `.rc-tape`: `data-live` (the script runs), `data-moving` (a move is easing),
  `data-rc-pinned` (a stack is mid-run), `data-rc-end` (the marker is over the end panel), `data-rc-entrance`. On a
  stack: `data-rc-stack` (its variant), `data-rc-current` (the index of the item on the reading line). On the rail:
  `data-rc-ground` (`paper` or `deep`). On the minimap `.rc-mm[data-ready]` once measured; on the crosshair
  `.rc-cross[data-on]`; on a chapter's heading after a link's travel, `data-rc-arrival`. On an item:
  `data-rc-current`, `data-rc-seen`. On a panel: `data-rc-panel`, `data-stop`, `data-tick`, `data-x`, `data-x-end`
  (a break), `data-rc-tall`, `data-rc-end-panel`. On `.rc-arc-svg` and `.rc-draw`: `data-rc-seen`.

## Rules

- **Height.** A panel runs the full height of the screen, under the top bar and the rail, so its ground shows
  through the glass. Its content must fit between the bars: `var(--rc-h)` less `--rc-pt` and the tick band
  (`--rc-foot`). The panel's block padding already adds `--rc-bt` and `--rc-bb`; anything positioned absolutely in
  a panel must add them too (`inset-block-start: calc(var(--rc-bt) + var(--rc-pt))`, `inset-block-end:
  var(--rc-bb)` for something standing on the axis). Check at 1280x620 and 390x844. When content is too tall, use a
  `<Stack>`, or add a panel or a column. Never scroll a plain panel.
- **Short screens.** Below 31.25em of height (a phone on its side, 200% zoom, a large default text size) the top
  bar and rail shrink to 44px and 48px and the display sizes follow the panel's height, and stacks are native (they
  scroll down). As the last resort there, and below 21.25em of width, a panel whose content is still taller than
  the screen (useTape marks it `data-rc-tall`) scrolls down inside itself: the wheel and the up and down arrows
  scroll it first, then move the tape at its end; touch pans it down and the tape sideways; keyboard focus inside it
  is scrolled into view. Check at 844x390 and 640x400. A panel that needs this at 1280x620 or 390x844 is a bug in
  the page.
- **Stops.** Every panel with an `id` or `tick`, every stack item and the end panel are stops. A stop move goes at
  most 80% of a screen, but never leaves a sliver: a remainder under a third of that is taken in the same move. A
  stop pulls back (by at most half the marker's offset, never past the panel's tick) when the screen's edge would
  cut a reading column narrower than half a screen.
- **Phones.** At 390x844 a panel is one screen wide and the screen is tall. Use it from top to bottom: put two or
  three blocks in each screen-wide panel (heading at the top, the supporting block or the actions at the foot with
  `rc-end`, which sets `margin-block-start: auto`). No phone screen should be more than about a third empty, and none
  should hold a single short block. It still only moves sideways.
- **Grid.** Content starts at `--rc-pad` from the panel's edge at the shared top offset. Ticks sit on one baseline
  along the foot. Use logical properties only: `inline`/`block`, `start`/`end`. RTL mirrors itself through
  `--rc-dir`.
- **Words.** New wording uses new keys in the `c-rmh-capital` namespace, prefixed `ax-<page>-` (or `ax-chrome-` for
  chrome), with a literal `defaultValue`. Changed wording needs a new key. Use sentence case: no all-caps, no
  eyebrows and no typed arrow glyphs (`CtaArrow` draws the arrow).
- **Imports.** Nothing from `@/components/(ui|shell|feed|site|shared)/` or `@/hooks/`, and no `var(--site-…)`. No
  hand-written `requestAnimationFrame` (a test greps for it): frames come from `gsap.ticker` (import `gsap` from
  `tape/gsap`), the tape's own updates from its scroll events, and the rest is CSS.
- **Styles.** Each page has its own sheet in `styles/<page>.css`. `rmh-capital.css` `@import`s every sheet, so the
  site links one stylesheet and in-site navigation never waits for CSS. Scope every rule under `.rmhc-root`.

## The bars: glass over the ground

The top bar and the rail are glass (`rc-glass rc-glass--bar`, refracting along their inner edge through
`useGlass(ref, 'bar-top' | 'bar-bottom')`), tinted with `--rc-bar-ground` at 0.92 so their text keeps 4.5:1 over any
ground. They take the ground under the middle of the screen (`.rc-rail[data-rc-ground]`, written by useTape): paper,
or deep once a deep ground (the Deals chapter, a deep panel, the end panel) fills half the screen. Crossing into
Deals, both bars turn deep at the halfway point and ease over 280ms; a deep bar over the paper still on one side
reads as one dark bar. Under `prefers-reduced-transparency` and forced colours the bars are opaque. The Menu pill is
line glass, the rail's Back and Forward round glass, its flag clear glass (preset `'flag'`; the rest `'control'`).
Panel text stays out of the bars' bands (`--rc-bt`, `--rc-bb`).

## Glass

`glass/`: SVG displacement refraction in Chromium after hydration, frosted glass everywhere else and in server HTML.

- **Classes.** `.rc-glass` plus at most one modifier: `--solid` (the one filled control in a view), `--line` (clear
  with a hairline), `--round` (a 44px circle), `--chip` (a toggle pill; `aria-pressed`, `-selected`, `-checked` or
  `-current` turns it accent), `--field` (input, select, textarea: frost only, never refracts, no hook) and `--bar`.
  `.rc-glass` alone is clear glass without a hairline. With no JS every control is finished frosted glass.
- **Hook.** Call `useGlass(ref, preset)` once per control, from a client component: `'control'` (44 to 48px pills and
  circles), `'cta-hero'` (the one largest CTA per view), `'chip'`, `'flag'`, `'bar-top'`, `'bar-bottom'`, or `null`
  (frost only). Or use `<Glass as variant preset>` and `glassClass(variant)` (glass/Glass.tsx); `<Cta variant hero>`
  is already glass.
- **Rules.** Inline padding at least the bezel (14px on a 48px pill, 10px on a chip, 8px on the flag). Never on
  cards, tickets, list items or panels. At most 12 controls refract at once (bars first); `hero` on one CTA per view.
  Keep the alpha floors (0.55 on paper, 0.70 on deep, 0.72 solid, 0.86 pressed chip, 0.84 bars): raise them, never
  lower them. Glass controls use `::before` and `::after`, and lift their children (`position: relative`), so a child
  you position absolutely needs a more specific selector. No CSS filter after `url()`. The ground variables `--rc-gl-*`
  switch to deep under `.rc-tone-deep`, a deep or ended tape, the menu and a deep rail. Under reduced transparency and
  forced colours every control is opaque.

## 3D scenes

`scene/`: react-three-fiber, loaded lazily. `scene/Scene.tsx` is three-free and safe in any route chunk:

```tsx
const loadHex = () => import('./hex/HexScene'); // module level: it keys a cached React.lazy
<Scene name="hex" className="rc-scene--square" still={<HexStill tone="deep" />} load={loadHex} sceneProps={{ tone: 'deep' }} />
```

- It renders `div.rc-scene[data-rc-scene]`, with `[data-live]` once the first frame is drawn. The still always sits
  in `.rc-scene-still` underneath and is what shows before load, under reduced motion and Still, without WebGL, on
  coarse pointers under 820px and on low-end devices. `label` makes the host `role="img"`; leave it off when the still
  is decorative or carries its own text. Changing `sceneProps` re-renders the scene without remounting the canvas.
  One canvas per scene, mounted while the host is within a screen of the viewport and unmounted beyond two; frames on
  demand from `gsap.ticker`; dpr 1 to 1.5; every canvas `aria-hidden`.
- Size the host with `rc-scene--square`, `--wide` (3:1), `--strip` (5:1) or `--fill` (absolute, inset 0), or give it
  a block size (styles/scene.css).
- A scene module default-exports a component rendered inside the stage's `<Canvas>`, so it may use `useFrame`,
  `useThree` and three. The stage gives a camera, a transparent clear and the demand frameloop; the scene brings its
  own lights and disposes what it creates. `useScene()` (scene/context.ts) returns `pointer` (-1 to 1, eased; read it
  in `useFrame`), `visible`, `tape()` (the store) and `invalidate()`. Pure helpers: `damp`, `pointerIn` and
  `easePointer` (scene/pointer.ts). Never draw text that is not in the DOM.
- Ready to place: `ArcRibbon` (the six businesses on the company arc, riding a stack: `stackId`, `current`), `HexMark`
  (the firm's mark: `tone`, decorative unless given `label`), `CoinColumns` (the deals as coin columns at their dollar
  positions: `columns`, `active`, `compared`), `Globe` (`office` or `lon`, or `stackId` and `stops`) and `Tombstone`
  (a deal page's acrylic deal toy; fine pointers 820px and wider only).

## The minimap

`chrome/Minimap.tsx`, in the rail between the axis label and the count, from 480px wide (under that the count says
enough): the whole tape to scale on one line. One block per panel, filled with the ground it shows (paper, tint,
deep); a stack drawn taller; an axis break as a dotted gap; a tick under the line for every stop; on the journey each
chapter's start marked and named. A glass window over it is the part on screen, its orange line the marker.

- **Moving.** Drag the window, or press anywhere on the line to bring the window there. The tape moves through the
  engine (`controls.to(pos, instant?)`), and the window is drawn from the store, never from the pointer, so the two
  never disagree.
- **Assistive tech.** The window is the page's slider: `role="slider"`, `aria-label` "Page map", `aria-valuemin` 1,
  `aria-valuemax` the stop count, `aria-valuenow` the stop, `aria-valuetext` the rail's readout. The arrows step a
  stop (mirrored under RTL; up is forward), Home and End go to the ends; PageUp and PageDown keep the tape's meaning.
  It is out of the tab order until the tape is measured.
- **Built from the engine.** `tapeStore.get().map` is `TapeMap {length, viewport, mark, blocks[] {start, width, tone,
  kind 'panel'|'stack'|'break'}, stops[]}` in logical px, re-measured with every resize and run change. A block's tone
  is its panel's own, or its chapter's where the panel paints none. Page authors do nothing: a panel's `tone` and the
  stops it already has are what the minimap draws.

## The crosshair

`chrome/Crosshair.tsx`, rendered by `<Tape>` over the scroller. On a fine pointer, a hairline at the pointer through
the foot band (under the panels' content, so it never covers text) and a small flag on the axis reading the value
there, as the rail's flag reads it at the marker: "$3.2 million" on Deals, a year on History, a longitude on Contact,
else the name of the panel under the pointer. It reads `controls.valueAt(offset)`, the readout's own arithmetic.
Keyboard focus on something in the tape shows the value at its start. One write per pointer event and per tape
update, no frame loop and no motion; `pointer-events: none`; hidden on coarse pointers and in forced colours;
`aria-hidden` (the minimap's slider carries the readout). A page gets a quantity by giving its panels `x` and its
tape or chapter a `readout`; otherwise it names panels by their `tick`.
