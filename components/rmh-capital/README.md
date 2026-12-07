# RMH Capital: building a page on the tape

Every RMH Capital page reads sideways. The document never scrolls. Each page renders one `<Tape>`, whose scroller is
the only scroll container. Inside it, `<Panel>`s sit side by side, and the site footer is the last panel. The axis
rail runs along the bottom. Wheel, keys, touch and the rail's Back and Forward buttons all move the tape. On narrow
screens it still moves sideways: panels shrink to the screen's width, and touch snaps to them.

`Layout.tsx` provides the root (`.rmhc-root`), the skip link and the top bar. A page provides only its tape.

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
        <Panel key={d.id} id={d.id} size="col" tick={d.tomb.date} x={Math.log10(DEAL_AMOUNT_USD[d.id])} className="rc-enter">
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
  the menu agree, and make it true for the whole page, not only part of it. `readout(x)` prints the rail's flag for
  panels that carry an `x`, interpolating between them. Without `readout`, or on a panel without `x`, the flag
  prints the panel's `tick`. The server prints the first readout and the stop count, so nothing changes on
  hydration. `count: false` drops the stop count ("3 / 11") for a page whose readout already counts, so the rail
  never shows two numbers that disagree: the article passes it, because its readout is "Page n of m".
- **`Panel`** is one stretch: full height, content `--rc-pad` in from its edges, one top offset everywhere. `tick`
  is its label on the axis. It is hidden from assistive tech (an echo of the panel's heading or position), so put
  nothing in a tick the panel does not also say. `id` or `tick` makes it a stop for Back, Forward, PageUp, PageDown
  and Space. A stop move goes at most 80% of a screen, so a wide panel is read, not skipped. `tone="deep"` re-maps
  the ink tokens, so every primitive inside it follows. The tick label under the rail's flag hides while the flag
  is beside it (`data-rc-covered`), so the readout never prints twice.
- **Motion** is CSS classes only. Each one is a no-op without scroll-driven animation support, under reduced
  motion and under the site's Still setting:
  - `rc-enter`: a wipe from the inline end as the element enters, running back against the travel so it is seen.
    The element is blank until about 40% of it is on screen and whole at 70%: put it on a slip, a figure or a
    drawing, never on text a reader needs. Under RTL it (and the arc's drawing) stays still: Chrome runs the
    timeline in physical order there.
  - `rc-drift`: a small parallax. Set `--rc-drift` to change it.
  - `rc-shift`: emerald to cobalt ink, for large type and figures only.
  - The company arc (`ArcSegment`) draws itself forward from each station with no class to add.
- **Input.** Wheel, keys, touch, the rail and keyboard focus all move the tape. The keys are heard on the
  document, so they work with focus on `<body>` (a fresh load, after a click on blank space, after a client-side
  navigation); never inside a field or while the menu is open. Keyboard focus that lands on something clipped at a
  side of the screen brings it into view with a 32px margin (pointer focus does not). A malformed `#hash` is read as
  it stands.

## Components and primitives

| Import                     | Props                                                                                                                                                        | Renders                                                                                                                                             |
| -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| `tape/Tape`                | `axis {label, readout?, initial?}`, `footer = true`, `tone 'paper'\|'deep'`, `className`                                                                     | `.rc-tape[data-tone]` > `.rc-scroller` > `.rc-track`, plus `.rc-rail`                                                                               |
| `tape/Panel`               | `id`, `tick`, `x`, `stop`, `tone 'paper'\|'tint'\|'deep'`, `size 'lead'\|'read'\|'col'\|'screen'\|'auto'`, `as`, `labelledBy`, `label`, `className`, `style` | `.rc-panel.rc-panel--{size}.rc-tone-{tone}` with `data-rc-panel`, `data-tick`, `data-x` and `data-stop`, then `.rc-tick`                            |
| `ui/Columns`, `ui/Column`  | Columns: `as 'div'\|'ul'\|'ol'\|'dl'`, `label`. Column: `as 'div'\|'li'\|'article'`, `size 'col'\|'read'\|'narrow'`                                         | `.rc-cols` > `.rc-col.rc-col--{size}`, separated by hairlines                                                                                       |
| `ui/Figure`                | `value`, `unit`, `label`, `amount`, `magnitude`, `size 'giant'\|'large'\|'medium'\|'small'`, `shift`, `transitionName`                                       | `.rc-figure.rc-figure--{size}` > `.rc-figure-n` (+ `.rc-figure-unit`) and `.rc-figure-k`. Width (`font-stretch`) encodes `magnitude` (0 to 1)       |
| `ui/Ticket`                | `deal`, `id`, `heading 'h2'\|'h3'\|'h4'`, `travel = true`                                                                                                    | `a.rc-ticket`: the whole card links to the deal, named by its heading (the parties) with the date, amount, what and role as its description; the date is `<time dateTime>` (`deal.iso`); its figure shares a view-transition name with the deal page |
| `ui/Cta`                   | `to`, `search`, `hash`, `variant 'solid'\|'line'\|'text'`, `onClick`                                                                                         | `a.rc-cta.rc-cta--{variant}`, or `button` without `to`; `.rc-cta-label` and `.rc-cta-arrow`                                                         |
| `ui/CapLink`               | anchor attributes plus `to`, `search`, `hash`                                                                                                                | The router `Link`, with the page-slide view transition. `aria-current` is only what you pass: the router's own active marking is dropped. The top bar and menu pass `isCurrent(pathname, to)`: `page` on the page itself, `true` on its section's children |
| `ui/Prose`                 | `paras` or `children`, `split`, `size 'read'\|'col'`                                                                                                         | `.rc-prose`; `split` lays out one column per paragraph (`.rc-prose-split`)                                                                          |
| `ui/Quote`                 | `text`, `by`, `role`, `size 'large'\|'medium'`                                                                                                               | `figure.rc-quote`                                                                                                                                   |
| `ui/ArcSegment`            | `index`, `count`                                                                                                                                             | One station's piece of the company arc (`.rc-arc`). Put `.rc-arc-host` on its panel                                                                 |
| `ui/SatireNotice`          | none                                                                                                                                                         | `p.rc-notice`                                                                                                                                       |
| `content/amounts`          | `DEAL_AMOUNT_USD`, `usdInWords(t, dollars, i18n.language)`, `usdParts(dollars)`                                                                              | Dollars in words for an axis readout or a label ("$3.2 thousand"), the number in the reader's locale, the sign and unit through `t()`             |

Type classes: `rc-t-mega`, `rc-t-display`, `rc-t-title`, `rc-t-head`, `rc-t-body`, `rc-t-small`, `rc-t-axis` and
`rc-t-figure`. Under 820px `rc-t-mega` and `rc-t-display` are capped by the screen's width as well (13.5vw and
11.5vw), so every page's h1 and closing heading share one phone size and a long word fits: do not add a page's own
`min(…, vw)` cap. Helpers: `rc-actions` (a row of CTAs), `rc-end` (to the foot of the panel) and
`rc-visually-hidden` (text for assistive tech only, such as a table's `<caption>`).

## Rules

- **Height.** A panel's content must fit between the top bar and the rail: `var(--rc-h)` minus the tick band
  (`--rc-foot`). Check at 1280x620 and 390x844. When content is too tall, add a panel or a column. Do not scroll it.
- **Short screens.** Below 31.25em of height (a phone on its side, 200% zoom, a large default text size) the top
  bar and rail shrink to 44px and 48px and the display sizes follow the panel's height. As the last resort there,
  and below 21.25em of width, a panel whose content is still taller than the screen (useTape marks it
  `data-rc-tall`) scrolls down inside itself: the wheel and the up and down arrows scroll it first, then move the
  tape at its end; touch pans it down and the tape sideways; keyboard focus inside it is scrolled into view. Check
  at 844x390 and 640x400. A panel that needs this at 1280x620 or 390x844 is a bug in the page.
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
  `requestAnimationFrame`: GSAP drives the tape, and CSS drives the rest.
- **Styles.** Each page has its own sheet in `styles/<page>.css`. `rmh-capital.css` `@import`s every sheet, so the
  site links one stylesheet and in-site navigation never waits for CSS. Scope every rule under `.rmhc-root`.
