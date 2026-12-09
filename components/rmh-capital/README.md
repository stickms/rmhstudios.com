# RMH Capital: building a page on the tape

Every RMH Capital page reads sideways. The document never scrolls. Each page renders one `<Tape>`, whose scroller is
the only scroll container and runs the full height of the screen, under the top bar and the rail (both glass). Inside
it, `<Panel>`s and `<Stack>`s sit side by side, and the end panel (the site index on deep green) is the last panel:
the tape ends exactly on it. Wheel, keys, touch and the rail's Back and Forward buttons all move the tape. On narrow
screens it still moves sideways: panels shrink to the screen's width, and touch snaps to them.

`Layout.tsx` provides the root (`.rmhc-root`), the skip link and the top bar. A page provides only its tape. The
journey (`/rmh-capital`, `/businesses`, `/deals`, `/firm`) is one tape in four chapters, rendered by the layout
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
import { Ticket } from './ui/Ticket';

export default function ExamplePage() {
  const { t, i18n } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const deals = DEAL_IDS.map((id) => getDeal(t, id)).sort((a, b) => DEAL_AMOUNT_USD[a.id] - DEAL_AMOUNT_USD[b.id]);
  return (
    <Tape axis={{ label: axes.deals, readout: (x) => usdInWords(t, 10 ** x, i18n.language) }}>
      <Panel size="lead" tick={t('ax-example-tick-lead', { defaultValue: 'Overview' })} x={0} labelledBy="ex-title">
        <h1 id="ex-title" className="rc-t-mega rc-shift">{t('ax-example-title', { defaultValue: 'To scale.' })}</h1>
        <p className="rc-t-body">{t('ax-example-lede', { defaultValue: 'Every transaction, by its size.' })}</p>
        <Cta to="/rmh-capital/contact" variant="solid">{t('contact-us', { defaultValue: 'Contact us' })}</Cta>
      </Panel>
      {deals.map((d) => (
        <Panel key={d.id} id={d.id} size="col" tick={d.tomb.date} x={Math.log10(DEAL_AMOUNT_USD[d.id])}>
          <Ticket deal={d} heading="h2" />
        </Panel>
      ))}
      <Panel size="auto" tone="tint" tick={t('ax-example-tick-sum', { defaultValue: 'In sum' })}>
        <Columns as="ul">
          <Column as="li" size="narrow"><Figure value="4" label={t('ax-example-n', { defaultValue: 'Transactions' })} size="large" /></Column>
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
  quantity, the quantity and its unit ("US dollars", "Year", "Longitude"); elsewhere the page's own name
  ("Our platform"), never a slogan. The menu prints it beside a page only where it is a quantity. `readout(x)` prints the bottom bar's place text for
  panels that carry an `x`, interpolating between them. Without `readout`, or on a panel without `x`, the bar
  prints the panel's `tick`. The server prints the first readout and the stop count, so nothing changes on
  hydration. `count: false` drops the stop count ("3 / 11") for a page whose readout already counts, so the slider
  never says two numbers that disagree: the article passes it, because its readout is "Page n of m".
- **`Panel`** is one stretch: full height, content `--rc-pad` in from its edges, one top offset everywhere. `tick`
  is its label on the axis. It is hidden from assistive tech (an echo of the panel's heading or position), so put
  nothing in a tick the panel does not also say. `id` or `tick` makes it a stop for Back, Forward, PageUp, PageDown
  and Space. A stop move goes at most 80% of a screen, so a wide panel is read, not skipped. `tone="deep"` re-maps
  the ink tokens, so every primitive inside it follows. On a live tape a tick keeps only its mark: the bottom
  bar names the panel at the marker, so no name prints twice (server HTML keeps the labels).
- **Motion** is CSS classes only, and nothing rests half-done: what a reader can stop on is either finished or timed,
  never scrubbed. Each is a no-op under reduced motion and under the site's Still setting:
  - `rc-drift`: a small parallax. Set `--rc-drift` to change it.
  - `rc-shift`: emerald to cobalt ink, for large type and figures only. Write it with `<Ink>` (ink/), which renders
    the class; its gradient box is padded on every side so no glyph is cut. Ink follows the cursor on a fine pointer:
    the live field (one shader pass for every heading) pulls its colour mix toward cobalt around the pointer, eased
    after it and back to nothing 2.5s after the last move (`ink/pointer.ts`; a deep ground also lifts toward white,
    so contrast holds). Where the field is not running, `ink/still.ts` writes `--rc-px`, `--rc-py`, `--rc-pr` and
    `--rc-pa` on `.rmhc-root` and a radial layer on `.rc-shift` follows them. Coarse pointers do no pointer work.
  - `data-rc-watch`: on any element in the track, the tape stamps `data-rc-seen` once 30% of it is in view (the
    `rc-draw` observer, once). A page writes its own timed entrance under `:not([data-rc-seen])`.
  - `<Figure roll>`: each character is its own span (`--c`, its place) and rises into place when an ancestor
    `[data-rc-watch]` is seen, 28ms apart, the unit fading in after. `--rc-roll-delay` on an ancestor sequences several.
    The number is named once with `aria-label`; never a counter.
  - `useLean(ref)` (journey/deals): writes `--rc-lean` (-1 to 1) on each `.rc-deals-slip` inside `ref` (never on the
    chapter, so a frame restyles five slips and not the whole chapter) from the tape's speed, on a spring, while the
    tape moves, for fine pointers and while on screen; the property is removed at rest. Positive is forward. A
    leaning slip takes no pointer, so nothing hovers while the tape moves, and on a fine pointer the slips keep
    `will-change: transform`, so a lean never adds or drops a layer.
  - `rc-draw`: draws itself forward over 0.9s once 30% of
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
| `chrome/EndPanel`          | none (`<Tape>` renders it; `footer={false}` leaves it out)                                                                                                   | `footer.rc-panel--screen.rc-endp[data-rc-end-panel]`: the 3D hexagon (`HexMark`) beside the wordmark in ink, then the motto and the site index in four equal columns, then the disclaimer, the satire notice (its only place), the copyright and "Back to RMH Studios" (a secondary ledger line, not glass) |
| `tape/store`               | `tapeStore.get()`, `.subscribe(fn)`, `useTapeState(select)`                                                                                                  | The tape's state for anything outside useTape: `pos`, `max`, `progress`, `viewport`, `moving`, `atEnd`, `stacks[id] {p, current, pinned}`, `map` (the tape's measured blocks and stops; the bar reads its `mark`), `readout` (what the bar reads), `stop` and `stopCount`, `ground` (`paper` or `deep`: under the middle of the screen), and on the journey `chapter` (the id under the marker) and `chapters[] {id, path, label, start, end}`. Written on every tape update; reset when the tape unmounts. `chapterTravel.to(path, hash?)` is the journey's travel, for links |
| `ui/Plate`                 | `name` (`ui/plates.ts`), `alt`, `sizes`, `loading 'lazy'\|'eager'`, `className`                                                                              | `img.rc-plate` with its `srcset`: a picture of people at work from `public/rmh-capital/plates/`. No caption and no credit line, alt text only. Size the box in the page's CSS; the image covers it. Each picture once across the site |
| `ui/ScaleNote`             | `usd`, `others?`, `className`                                                                                                                                | `span.rc-scale-note[aria-hidden]`: a small log strip from $1 to $10 trillion under a money figure, a tick per power of ten and the amount's dot (others hollow). The figure says the amount; the strip only places it |
| `ui/Columns`, `ui/Column`  | Columns: `as 'div'\|'ul'\|'ol'\|'dl'`, `label`. Column: `as 'div'\|'li'\|'article'`, `size 'col'\|'read'\|'narrow'`                                         | `.rc-cols` > `.rc-col.rc-col--{size}`, separated by hairlines                                                                                       |
| `ui/Figure`                | `value`, `unit`, `label`, `amount`, `magnitude`, `size 'giant'\|'large'\|'medium'\|'small'`, `shift`, `transitionName`                                       | `.rc-figure.rc-figure--{size}` > `.rc-figure-n` (+ `.rc-figure-unit`) and `.rc-figure-k`. Width (`font-stretch`) encodes `magnitude` (0 to 1)       |
| `ui/Ticket`                | `deal`, `id`, `heading 'h2'\|'h3'\|'h4'`, `travel = true`                                                                                                    | `a.rc-ticket`: the whole card links to the deal, named by its heading (the parties) with the date, amount, what and role as its description; the date is `<time dateTime>` (`deal.iso`); its figure shares a view-transition name with the deal page |
| `ui/Cta`                   | `to`, `search`, `hash`, `variant 'solid'\|'line'\|'text'`, `onClick`                                                                                         | `a.rc-cta.rc-cta--{variant}`, or `button` without `to`; `.rc-cta-label`                                                         |
| `ui/CapLink`               | anchor attributes plus `to`, `search`, `hash`                                                                                                                | The router `Link`, with the page-slide view transition. `aria-current` is only what you pass: the router's own active marking is dropped. The top bar and menu pass `isCurrent(pathname, to)`: `page` on the page itself, `true` on its section's children |
| `ui/Quote`                 | `text`, `by`, `role`, `size 'large'\|'medium'`                                                                                                               | `figure.rc-quote`                                                                                                                                   |
| `ui/SatireNotice`          | none                                                                                                                                                         | `p.rc-notice`. Only the end panel shows it                                                                                                          |
| `content/amounts`          | `DEAL_AMOUNT_USD`, `usdInWords(t, dollars, i18n.language)`, `usdParts(dollars)`                                                                              | Dollars in words for an axis readout or a label ("$3.2 thousand"), the number in the reader's locale, the sign and unit through `t()`             |

Type classes: `rc-t-mega`, `rc-t-display`, `rc-t-section`, `rc-t-title`, `rc-t-name`, `rc-t-head`, `rc-t-body`, `rc-t-small`, `rc-t-axis` and
`rc-t-figure` (`rc-t-name` is one step under `rc-t-title`: an entry in a dense list). Under 820px `rc-t-mega` and `rc-t-display` are capped by the screen's width as well (13.5vw and
11.5vw), so every page's h1 and closing heading share one phone size and a long word fits: do not add a page's own
`min(…, vw)` cap. Helpers: `rc-actions` (a row of CTAs), `rc-end` (to the foot of the panel) and
`rc-visually-hidden` (text for assistive tech only, such as a table's `<caption>`).

## A stack in ten lines

A stack is the way to put more on a screen than fits: the tape pins, the column scrolls up, the tape moves on.

```tsx
<Stack id="own-years" tick={t('hb-hi-own-tick', { defaultValue: 'Our four years' })} labelledBy="own-years-h"
  aside={<>
    <Ink as="h2" id="own-years-h" className="rc-t-display">{t('own-years-heading', { defaultValue: '…' })}</Ink>
    <p className="rc-t-body">{t('own-years-lede', { defaultValue: '…' })}</p>
  </>}>
  {items.map((c) => (
    <StackItem key={c.id} id={c.id} tick={c.title} labelledBy={`${c.id}-h`}>
      <h3 id={`${c.id}-h`} className="rc-t-title">{c.title}</h3><p className="rc-t-body">{c.body}</p>
    </StackItem>
  ))}
</Stack>
```

`HistoryPage.tsx` (the firm's own four years) is the working example. The aside holds the heading; the index and y-axis are made
from the items' ticks. Give items `x` to make the readout interpolate through them (history years, dollars). Put
anything that follows the run in the aside and read `--rc-sp` (CSS, 0 to 1) or `tapeStore.get().stacks[id]` (in a
`gsap.ticker` callback). Pinned needs a fine pointer and a screen at least 820px wide and 31.25em tall; everywhere
else the stack is one screen wide and scrolls down natively, all items shown, so write items that read in a column.

## The journey

`/rmh-capital`, `/rmh-capital/businesses`, `/rmh-capital/deals` and `/rmh-capital/firm` are one tape
(`Journey.tsx`) in four chapters: Opening, Businesses, Transactions, Our firm (its last panel is the contact close),
then the end panel. Our platform (`/platform`), Team (`/team`), History, Insights, Careers, Contact and every detail
page stay pages with their own tape. `/strategy` and `/governance` answer 301 to `/platform` and `/team`. The
deals chapter's label is "Transactions"; its address stays `/deals`.

```tsx
// journey/DealsChapter.tsx: a chapter component returns ONE <Chapter>; its panels and stacks are its direct children
export function DealsChapter() {
  const { t, i18n } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  return (
    <Chapter id="deals" path="/rmh-capital/deals" label={t('nav-deals-r3', { defaultValue: 'Transactions' })}
      axis={{ label: axes.deals, readout: (x) => usdInWords(t, 10 ** x, i18n.language) }} tone="deep" className="rc-deals">
      <Panel size="lead" tone="deep" tick={t('ax-deals-tick-notable', { defaultValue: 'Notable transactions' })}>…</Panel>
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

### The chapters

- **Opening** (`journey/OpeningChapter.tsx`). The first site's line, "Capital, advisory, and intelligence across the
  full company arc", is one nowrap Ink heading sized from the screen width so it runs across 2.5 screens; the line is
  the one thing on the scale that is not a type role. The chapter is three panels (A, B, C) so every rest is a whole
  screen in both directions: A holds the line and the sentence with its two buttons ("See our businesses", "See
  transactions"), B the picture, C is an empty spacer that gives the last rest at 1.5 screens (rests at 0, 0.8 and
  1.5 screens; none of the panels shares a block across a rest edge). The three figures (6 Businesses, 3 Offices,
  $955 billion Largest transaction advised) belong to the first panel in the markup: on a phone they are one row at
  the foot of the first screen under a hairline; on a desktop they are placed over the third panel from 1.5 screens
  and read at about twice their old size. The readouts are Overview, At a glance and In numbers on a desktop, and
  Overview and At a glance on a phone. The line paints over B and C and ends where Businesses begins. On a phone the
  line wraps as a normal large heading and the chapter is two screens, the second holding the picture alone.
- **Businesses** (`journey/BusinessesChapter.tsx`). Six equal panels, a third of a screen each (a screen at 1000px
  and up shows three, so the chapter is two screens; under 1000px each panel is a screen), in the arc's order
  (Venture Capital, Corporate Banking, Investment Banking, Markets, Management Consulting, Private Equity), with no
  lead panel and no closing panel. "Our businesses" (`rc-t-section`, Ink) sits in the first band's empty upper left.
  One curve rises from low left to high right through six stations (`ui/ArcSegment` with count 5; `ui/arc-math`
  ARC_LOW 86 and ARC_HIGH 14, the old site's quarter-sine ease-out), a hairline drops from each station to its
  picture, and each panel holds picture, name, `b.short` and "Open <name>". Only panels 0 and 3 are stops at
  desktop; every panel is a stop on a phone (a matchMedia hook). A panel with no width, or an overlay layer, must not
  carry `data-rc-panel` or `data-stop`. `journey/businesses/ArcBall.tsx` is the one ball: it subscribes to
  `tapeStore` and puts the ball on the first station at the chapter's first rest and on the last at its last rest,
  evenly between (`arc-math` `evenStops`), never off the line. No stack and no 3D ribbon.
- **Transactions** (`journey/DealsChapter.tsx`, `journey/deals/axis.ts`). The first screen is headed "Notable
  transactions" at `rc-t-display` and shows three chosen transactions (`NOTABLE`: AMD and Nvidia, RMH PMC, Bain
  Capital's acquisition of Tibetan Buddhism), largest first (no lede, no "$1" decade); the chapter's name in the bars
  stays "Transactions". Then the log axis, a ticket per transaction (all five show the same four things: name,
  amount, what it was, the RMH business with its role, run on as one line of text; the date and "Read the transaction" are hidden on the axis
  and kept in the DOM) and the book ("All transactions", largest first). The first axis stretch starts at the smallest ticket (the empty $10
  to $50 part is gone) and the one wordless break after it is 0.45 decade, so on a desktop the RMH Studios, Bain
  Capital and University of Minnesota tickets are whole on one stop. A desktop has four stops (Notable transactions, the four
  tickets read "$50 to $300 million", the largest ticket read "$955 billion", All transactions); a phone has one stop
  per ticket and reads the client's name (a matchMedia hook chooses). The small note carrying the combined equity value of AMD and Nvidia is
  `aria-hidden` on a desktop, where no rest shows it; it stays on a phone and on the transaction page. The decade
  labels are small muted axis labels just above the line. The tickets rest as whole boxes: on a phone the slip's left
  edge is the page padding from the screen's left. There are no coins, no compare tool and no line explaining the
  scale; the chapter's rail label is "US dollars". The UI says "Transactions"; the address stays `/deals`.
- **Our firm** (`journey/FirmChapter.tsx`). Who we are (on a desktop a pinned `scenes` stack, as Contact's offices are: the name, the current city's picture and the globe stay while the twelve offices scroll up beside them, west to east, each a row of name, local time and role; the globe turns to the current one and the picture changes to its city (the owner asked for the office pictures here as well as on Contact, the one place a picture is shown twice); one stop per office, so the journey counts eleven more; on a phone the picture, then an "Our offices" stop with the globe and twelve buttons), Our principles (a
  desktop sets the six in three columns of two under the heading, rules aligned; a phone takes one stop for all six),
  and How the firm is run (each row has one short line and a link). Talk to us stands under the rows on a phone 800px
  tall and over; on a shorter phone (375x667) it has its own stop and takes the offices line with it (a
  `min-height: 800px` matchMedia hook). The offices stop is one rest on every phone: the globe, then the twelve cities in three columns of four on 375x667. On a desktop it shares the stop of the panel before and has its own tick. The
  rows link to Team, Our platform, History and Insights. The journey is 24 stops on a desktop, 19 on a tall phone and
  20 on a short one.

### Pages beside the journey

- **Our platform** (`PlatformPage.tsx`, `/platform`). One screen holds the h1, the lede and the six stations of a
  company's life as six equal columns; then what makes the firm one firm and what we believe, with the three links
  under the beliefs. The page has one h1 and one lede at every width (on a phone the six stations stack on the first
  screen); its stops number 1 to 3 on a desktop and 4 on a phone.
- **Team** (`TeamPage.tsx`, `/team`). The Operating Committee (an `rc-t-section` opener; the Chair alone and first at `rc-t-title`, everyone else at `rc-t-name`, one name size) and the leader of
  each business in the arc's order, text only. A desktop is two screens; under 820px a `matchMedia` hook (server
  render is desktop) switches to five screens.
- **A business page** (`BusinessPage.tsx`). "Around this business" is one grid for all six: With the rest of the
  firm (three hand-off lines, each "<other business> <verb> <noun phrase>") on the left, two fixed slots for
  transactions on the right (a business with none shows a Contact us block and its line in slot one), and a
  Previous and Next row that does not wrap: the first business has no Previous and the last no Next.
- **A transaction page** (`DealPage.tsx`). The lead carries the amount once, on the tombstone (figure token: 112.5%
  width, weight 560, lining proportional numerals), with a one-sentence lede under the h1. Its story stack shows two
  blocks per screen on a desktop, and its end screen is the other three transactions across the top, then the
  quotation and the lead business ("Open <business>").
- **Contact** (`ContactPage.tsx`). The one page whose type is set by the owner (a larger title and form heading than the
  scale). On a phone the twelve offices are one stop each (the heading and the globe pinned above, the office whole above
  the capsule, its readout the city), the picture is hidden, and the form is two stops on a short phone (the fields, then
  the message, Send and the note) and one on a tall one. A phone panel never takes a full-screen min-block-size.
- **A business page on a phone.** In the Transactions half the tickets and the Contact card (a business with no
  transaction) are sized to their content, with Previous and Next directly under; the screen is not stretched to fill.
  A leader's quotation sits in `bdi`, so its quote marks stay right in Arabic. On a transaction page's desktop screens
  the aside figures are larger (numeral 0.15 of the screen height) so the left column fills about 70 percent.
- **An article** (`ArticlePage.tsx`) measures its stops with `stopsOf` (the tape's own page step) and prints "Page n
  of m" only when m is 2 or more.

## What the engine provides

- **Custom properties.** On `.rmhc-root`: `--rc-h` (the room between the bars), `--rc-pt`, `--rc-foot`, `--rc-pad`,
  `--rc-bt` (the top bar's height) and `--rc-bb` (the bottom bar's band: its height with the safe area), `--rc-bar-ground` (the bars'
  ground: the ground under the middle of the screen). On a stack: `--rc-run`, `--rc-over` (px) and `--rc-sp` (0 to 1, registered,
  inherited). On an item in the y-axis: `--f`. On the rail: `--rc-progress`.
- **Data attributes.** On `.rc-tape`: `data-live` (the script runs), `data-moving` (a move is easing),
  `data-rc-pinned` (a stack is mid-run), `data-rc-end` (the marker is over the end panel), `data-rc-entrance`. On a
  stack: `data-rc-stack` (its variant), `data-rc-current` (the index of the item on the reading line). On the rail:
  `data-rc-ground` (`paper` or `deep`). On a chapter's heading after a link's travel, `data-rc-arrival`. On an item:
  `data-rc-current`, `data-rc-seen`. On a panel: `data-rc-panel`, `data-stop`, `data-tick`, `data-x`, `data-x-end`
  (a break), `data-rc-tall`, `data-rc-end-panel`. On `.rc-draw`: `data-rc-seen`.

## Rules

- **Type roles.** One size per role across the whole site (styles/core.css). A page's h1 is `rc-t-display`; a section
  opener (an h2 that names a screen, in a page or a chapter) is `rc-t-section`; an item name (a business, a person, a
  program) is `rc-t-title`; an item name in a dense list (a person, a history entry, an article card) is `rc-t-name`, one step under it; a small head is `rc-t-head`. Page titles and section openers are `<Ink>`
  headings; item names are plain ink. A page does not set `font-size` on these elements: the one allowed override
  makes a heading fit its column or a phone screen, written `min(<the class's size>, <fit>)`, never larger than the
  class. On a phone an item name (7vw) stays under a section opener (9.5vw), and a page's own sheet adds no
  font-size on `rc-t-title`, `rc-t-name`, `rc-t-section` or `rc-t-display` beyond that form (a lede or a card's body that is not a name does not carry these classes if it needs its own size). Font-stretch only through `var(--rc-wdth-text|figure|display)`; weights are 400, 500, 560 and 600. The
  Opening's line is the one exception to the scale.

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
  most 80% of a screen, but never leaves a sliver: a remainder under a third of that is taken in the same move.
  Stops closer than a quarter of a screen merge into one rest (the one that cuts nothing; of two clean ones, the one
  that shows more boxes whole), but only where every box whole at the dropped stop is whole at the kept one, and a
  pinned stack's stops are never merged away. A ticket's stop moves toward the inline start so the ticket rests a page
  padding from the edge, unless that cuts text, loses a whole box or lands within a quarter screen of the stop before.
  Snap points inside a box that scrolls sideways on its own (a row of tickets) are not the tape's own. A
  stop pulls back (by at most half the marker's offset, never past the panel's tick) when the screen's edge would
  cut a reading column narrower than half a screen. The foot cut (hiding the next stack item while the window's foot
  would cut it) applies only when the tape rests at a stop with no tween running.
- **Stack run and hold.** A pinned stack's run is the column's travel plus half a screen of hold, not a screen per
  item (`stackHold`, `stackKeeps` in tape-math). Where the column fits its window there is no run and the stack is not
  pinned. The window pages through the items: each stop heads the first item the stop before it did not show whole,
  so no press moves the column by one row. A stack with a stage (an svg, canvas, img, picture or `[data-rc-scene]`
  in the aside, as History's drawing) keeps a screen per item and a stop per item. `<Stack hold="none">`
  (`data-rc-hold`) gives a stack no hold at all: the run is the column's travel, the trailing items share the one
  stop at its end, where the last is current, and the frame lets go there (the transaction page's story stack). On touch the box pages the same
  way, masked down to the item's top rule. The current item is in full ink and the others at 45%
  (`rc-stack-item--plain` opts an item out). A native (phone) stack's Back arrives at its last rest, and Forward at
  its first.
- **Wheel settle.** After wheel input has been idle 150ms, the tape eases (jumps under reduced motion) so no strip of
  one ground narrower than a third of a screen stays at either edge, whether it is the ground the reader left or the
  one they are entering. It first carries the reader on (a boundary at the inline start when moving on, at the end
  when moving back); only if that leaves a strip elsewhere, falls outside the tape or cuts more text does it take the
  other whole place. A wheel idle with part of the end panel on screen settles to a whole rest either way (`endSettle`). A `data-rc-panel` with no width is a layer, not a place, and is ignored by the stops. It does nothing on a stop, at the tape's end, during a link's travel or on touch. Keyboard, rail and touch moves are untouched.
- **Link travel on touch.** `travelTo` turns scroll snap off for the length of the travel, or around an instant
  jump, so the snap points do not pull each write of the tween back; it restores snap on completion and in
  `stopTween`.
- **Phones.** At 390x844 a panel is one screen wide and the screen is tall. Use it from top to bottom: put two or
  three blocks in each screen-wide panel (heading at the top, the supporting block or the actions at the foot with
  `rc-end`, which sets `margin-block-start: auto`). No phone screen should be more than about a third empty, and none
  should hold a single short block. It still only moves sideways.
- **Grid.** Content starts at `--rc-pad` from the panel's edge at the shared top offset. Ticks sit on one baseline
  along the foot. Use logical properties only: `inline`/`block`, `start`/`end`. RTL mirrors itself through
  `--rc-dir`.
- **Words.** New wording uses new keys in the `c-rmh-capital` namespace, prefixed `ax-<page>-` (or `ax-chrome-` for
  chrome), with a literal `defaultValue`. Changed wording needs a new key. Use sentence case: no all-caps, no
  eyebrows and no arrow after the text of a link or button.
- **Imports.** Nothing from `@/components/(ui|shell|feed|site|shared)/` or `@/hooks/`, and no `var(--site-…)`. No
  hand-written `requestAnimationFrame` (a test greps for it): frames come from `gsap.ticker` (import `gsap` from
  `tape/gsap`), the tape's own updates from its scroll events, and the rest is CSS.
- **Styles.** Each page has its own sheet in `styles/<page>.css`. `rmh-capital.css` `@import`s every sheet, so the
  site links one stylesheet and in-site navigation never waits for CSS. Scope every rule under `.rmhc-root`.

## The bars: glass over the ground

The top bar and the rail are glass (`rc-glass rc-glass--bar`, refracting along their inner edge through
`useGlass(ref, 'bar-top' | 'bar-bottom')`), tinted with `--rc-bar-ground` at 0.92 so their text keeps 4.5:1 over any
ground. They take the ground under the middle of the screen (`.rc-rail[data-rc-ground]`, written by useTape): paper,
or deep once a deep ground (the Transactions chapter, a deep panel, the end panel) fills half the screen. Crossing into
Transactions, both bars turn deep at the halfway point and ease over 280ms; a deep bar over the paper still on one side
reads as one dark bar. Under `prefers-reduced-transparency` and forced colours the bars are opaque. The Menu pill is
line glass. The bottom bar is a capsule (see [The bottom bar](#the-bottom-bar)) with Back and Forward as round glass.
Panel text stays out of the bars' bands (`--rc-bt`, `--rc-bb`).

## Glass

`glass/`: SVG displacement refraction in Chromium after hydration, frosted glass everywhere else and in server HTML.

- **Classes.** `.rc-glass` plus at most one modifier: `--solid` (the one filled control in a view), `--line` (clear
  with a hairline), `--round` (a 44px circle), `--chip` (a toggle pill; `aria-pressed`, `-selected`, `-checked` or
  `-current` turns it accent), `--field` (input, select, textarea: frost only, never refracts, no hook) and `--bar`.
  `.rc-glass` alone is clear glass without a hairline. With no JS every control is finished frosted glass.
- **Hook.** Call `useGlass(ref, preset)` once per control, from a client component: `'control'` (44 to 48px pills and
  circles), `'cta-hero'` (the one largest CTA per view), `'chip'`, `'flag'`, `'bar-top'`, `'bar-bottom'`, or `null`
  (frost only). Or use `<Glass as variant preset>` and `glassClass(variant)` (glass/Glass.tsx); `<Cta>` is no longer glass: it is a ledger line (see `ui/Cta.tsx`); glass solid and line are still read by the Menu button and the menu's close button (the end panel link is a ledger line).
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
- Ready to place: `ArcRibbon` (the six businesses on the company arc, riding a pinned stack: `stackId`, `current`;
  the Businesses chapter no longer uses it, the status page does), `HexMark` (the firm's mark: `tone`, decorative
  unless given `label`), `Globe` (`office` or `lon`, or `stackId` and `stops`) and `Tombstone`
  (a deal page's acrylic deal toy; fine pointers 820px and wider only).
- `Globe` is the site's liquid globe in line drawing (scene/globe/liquid.ts, the laws of `lib/globe/engine.ts` and
  the wave of `lib/fluid.ts`). A mouse or pen takes hold and turns it freely; let go, it keeps the release speed and
  rides one spring home to the meridian the page asks for. A press sends the Ricker wave over every part of the
  surface from the spot under the pointer (body, grid, dots, route, pins and the outline move together), rocks the
  ball a few degrees and, held, sinks a soft dimple. A finger's tap ripples but never takes the scroll. No frames
  are asked for at rest. A globe with `stackId` turns with the tape: it reads `StackState.at`, the item on the
  reading line as a fraction (`stackAt` in tape-math, `faceAtIndex` in globe-math), whole at each item's stop, and
  follows it with `FOLLOW` (critically damped, 0.25s); after a drag it coasts home on `SETTLE`. The lit city follows
  the row at once; its small drop wave lands only once the page has stayed on it for `DROP_DWELL` (0.3s).

## The bottom bar

`chrome/Rail.tsx`: a centred glass capsule (52px tall, `clamp(360px, 36vw, 560px)` wide) over the tape. Back and
Forward are 44px buttons at its ends. Between them are the chapter (on the journey, in a quieter ink; on a phone the
place alone) and the readout, which wraps and is never cut with an ellipsis, over a 2px track (`chrome/track.ts`).
The track is cut into one segment per chapter on the journey (at least 32px each) and one per rest stop on any other
page (at least 12px each), with an 8px signal dot at the reader's place; the travelled part is in the ink gradient
and the rest in the muted line colour. A press on the track, or a release of the dot, ends on a rest stop, never
between stops: `tapeStore.rests` is the sorted list of every rest and `controls.nearest(pos)` gives the one nearest a
position; a chapter segment goes to the chapter's first rest. `.rc-rail` is only the band the bar sits in; it takes
the ground under the middle of the screen (`data-rc-ground`).

- **Assistive tech.** The middle part is the page's one slider at every width: `role="slider"`, `aria-valuemin` 1,
  `aria-valuemax` the stop count, `aria-valuenow` the stop, `aria-valuetext` "{readout}, n of m". The arrows step a
  stop (mirrored under RTL; up is forward), Home and End go to the ends; PageUp and PageDown take the larger step (the previous or next chapter on the journey, three stops elsewhere).
- **Hooks.** `[data-rc-readout]`, `[data-rc-count]` (hidden, the server's count), `[data-rc-back]`,
  `[data-rc-forward]` and `[data-rc-mark]` (where the reading line is) stay for the engine; `tapeStore` carries
  `stop`, `stopCount`, `rests`, `readout`, `chapter` and `chapters[]`.
- **Counts.** The server prints one stop per panel and stack item; the client's count is the number of Forward
  presses, after stops merge or share a place, so on a desktop it can be lower. The slider takes the client's number at
  mount.
