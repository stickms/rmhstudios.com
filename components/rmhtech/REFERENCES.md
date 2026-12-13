# Adaptive Intelligence: references (SR1)

The unit is the `/adaptive-intelligence` microsite (`components/rmhtech`, routes under
`app/routes/adaptive-intelligence*`). Its scheme since 2026-12-13 is "the keynote" (`shell.css`, header): the site in
memory of Steve Jobs (1955–2011), a modern take on Apple. The chrome is flat and quiet (a light ground, a white sheet, a
black stage, semibold Inter in two tones, a blue pill), and the depth comes from the pieces the references below gave
it: the neuron portrait drawn on a canvas, the hall of prints on a turning 3D ring with their reflections, and prints
that lean toward the pointer. Its photographs are in `public/adaptive-intelligence/keynote/CREDITS.md`. Ideas and
measurements were taken; no markup, styles, script, pictures, fonts or copy (SR2). References were found with the
Awwwards MCP (`search_sites`, `get_site_details`) on 2026-12-13; its live motion capture needs a global Playwright
install, so motion was measured with the small Playwright census below instead.

- Apple's own pages, as ideas: the tribute that filled apple.com on 5 October 2011 (a white page, one black-and-white
  portrait centred, the name and "1955–2011" under it, nothing else) is the memorial's layout; the product page is the
  chrome's (a #f5f5f7 ground and #1d1d1f ink, 17px text, semibold titles with a grey second tone, a 52px bar of 12px
  links, an #0071e3 pill, 18px card radii). Values were read off the published pages; SF Pro is not used (Inter stands
  in) and nothing was copied.
- [Continuance](https://continuance.ai/) (Awwwards Site of the Day, 8 Dec 2026, 3D tag): took objects lit on black with
  the depth in the scene, not in the chrome, which is how the hall and the bands stand on the stage. The census found no
  hover transitions on its controls and its document animations at 1000 to 1200ms linear; we kept our 300ms pointer
  answer and took the long hold only for the memorial's develop (900ms after a 2.6s gather). Left: its WebGL scene and
  its HUD typography.
- [Monet 100](https://100yearsmonet.com) (Awwwards Site of the Day, 6 Dec 2026, 3D tag): took a hall of prints on a dark
  stage that the reader walks along, each picture an exhibit with its year and a line under it: the Keynote hall's Cover
  Flow and the band under every page. Measured: one control eases `transform` over 700ms on
  `cubic-bezier(0.16, 0.84, 0.24, 1)` and links change colour over 300ms `ease`; the hall's prints move over 600ms on
  the keynote dissolve `cubic-bezier(0.25, 0.1, 0.25, 1)`, a little shorter because a reader steps through nine. Left:
  its water and its painted gallery.
- [RetroCast Now](https://weather.com/retro) (Awwwards nominee): took the period interface revived for what it meant
  rather than as pastiche: Cover Flow, the reflection under a print and the original Macintosh's 1-bit pictures are kept
  as ideas, drawn with today's means (CSS 3D, `-webkit-box-reflect`, a dithered WebP), while the chrome around them
  stays flat. Left: its broadcast palette and its pixel faces.
- [Studio Finity](https://studio-finity.com/) (Awwwards nominee, photography): took black-and-white photography with a
  particle field that gathers into an image, the idea behind the memorial's neuron portrait (halftone dots that fly in
  from a cloud in 3D and settle into the photograph). Measured: controls scale over 400ms on
  `cubic-bezier(0.16, 1, 0.3, 1)`; its intro runs 620ms on `cubic-bezier(0.22, 1, 0.36, 1)`, the curve our pointer
  already uses (`--ai-pen-ease`). Left: its serif and its film grain over type.
- Bill Atkinson's error diffusion (the original Macintosh, 1984;
  [Wikipedia](https://en.wikipedia.org/wiki/Dither#Atkinson_dithering)): took the 1-bit dither for the archive prints
  (1972, 1984 and one 2010 print), done by `pnpm shelf:build`'s `dither` step, not copied from any implementation.

## The page kit (2026-12-13, second pass)

The owner asked for a full redesign of every page, not only the scheme, so each page is now composed from one kit
(`kit.tsx`, `kit.css`): bands on the three grounds, a two-tone launch headline, bento tiles, large stats, numbered
chapters, ruled link rows, an oversize line, text that fills as it is read, and a centred close. Its references, found
with the Awwwards MCP (`search_sites` for Site of the Day winners in the technology category, then `get_site_details`)
and measured with the census below:

- Apple's product pages, as ideas: one idea per band, light (#f5f5f7, #fff) and black bands taking turns, a semibold
  headline with a grey second half, a short lede, a blue pill beside a text link with a chevron, and rounded tiles in a
  bento grid. Took the measure (a 1080px column, 120 to 160px between bands, 28px tile radii) and the order of a band.
- [CoffeeTech](https://coffee-tech.com/) (Awwwards Site of the Day, 16 Jul 2026): took the giant centred launch line
  (Inter 500 at about 216px on black), an oversize headline that runs off the edge of its band, product tiles on light
  grey, large ruled link rows with an arrow, and a centred "learn more" close with two actions. Measured: opacity over
  0.5s on `cubic-bezier(0.36, 0.15, 0, 0.99)` and transform over 0.7s on `cubic-bezier(0.36, 0, 0.15, 0.99)` for its
  arrivals, colour over 0.6s for its rows. Left: its photography, its copy and its 12.5px radii.
- [Wembi](https://wembi.ai/) (Awwwards Site of the Day, 1 Jul 2026, a digital-twin product): took the numbered chapter
  (01, 02) with its title in stacked lines each on a hairline, body text that fills from grey to ink as it is read, and
  a centred ruled list. Measured: transform over 1s on `cubic-bezier(0.19, 1, 0.22, 1)` with opacity over 0.5s `ease`,
  which is the kit's arrival (a 32px rise over 1s on that curve, the opacity over 0.6s). Left: its 3D scenes and its
  palette.

```text
https://coffee-tech.com/
28 opacity | 0.3s | ease
14 opacity | 0.5s | cubic-bezier(0.36, 0.15, 0, 0.99)
14 transform | 0.7s | cubic-bezier(0.36, 0, 0.15, 0.99)
color, border-color | 0.6s | cubic-bezier(0.6, 0.5, 0, 1)
transform | 1s | cubic-bezier(0.35, 0.01, 0, 0.99)
https://wembi.ai/
17 opacity | 0.5s | ease
15 transform | 1s | cubic-bezier(0.19, 1, 0.22, 1)
transform | 0.5s | cubic-bezier(0.5, 0, 0, 1)
```

The 2026-12-09 references of the previous scheme ("the recording": AI for Devs, Never Just a Building, Shelter Dog Wait
Times, the Atkins and Cajal plates, oscilloscope graticules) are kept below with their census: the spike rule, the bar's
pulse and the index's plotted blocks still follow them.

## The keynote census (2026-12-13)

Every visible link and button at 1440px, counted by computed transition, and the document's running animations, after 4s
on the page. Unedited output, trimmed to the rows quoted above.

```text
https://100yearsmonet.com
24 color | 0.3s | ease
1 color, background-color | 0.25s, 0.25s | ease, ease
1 background, color, border-color, transform | 0.5s, 0.5s, 0.5s, 0.7s | cubic-bezier(0.16, 0.84, 0.24, 1), ease, ease, cubic-bezier(0.16, 0.84, 0.24, 1)
https://studio-finity.com/
3 scale | 0.4s | cubic-bezier(0.16, 1, 0.3, 1)
1 scale | 0.1s | ease-out
animations: 380ms ease-out, 620ms cubic-bezier(0.22, 1, 0.36, 1)
https://continuance.ai/
(no controls with a transition)
animations: 100ms ease-out, 1000ms linear, 1200ms linear x6
```

## The hover census, kept

The Awwwards MCP's hover-census output was not saved with the first pass, so the pointer timing was measured again on
2026-12-09 with a small Playwright census: every visible link and button on the home page at 1440px, counted by its
computed transition (property, duration, curve). The lines below are its output, unedited.

AI for Devs, the source of the pen timing (`--ai-pen-dur`, `--ai-pen-ease` in `shell.css`):

```text
https://aifordevs.org/ elements with a transition: 58
18 text-decoration-color | 0.3s | ease-out
15 opacity | 0.2s | ease-out
6 color | 0.3s | ease-out
6 color | 0.3s | cubic-bezier(0.22, 1, 0.36, 1)
5 background-color, color | 0.4s, 0.4s | cubic-bezier(0.22, 1, 0.36, 1), cubic-bezier(0.22, 1, 0.36, 1)
4 background-size, color | 0.4s, 0.2s | cubic-bezier(0.22, 1, 0.36, 1), ease-out
4 background-color, color | 0.3s, 0.3s | cubic-bezier(0.22, 1, 0.36, 1), cubic-bezier(0.22, 1, 0.36, 1)
```

Never Just a Building, the source of the plot curve family (`--ai-plot-ease`): its one non-default curve is
`cubic-bezier(0.2, 0.8, 0.2, 1)` on the underline growth; ours flattens the tail to `(0.2, 0.7, 0.1, 1)`.

```text
https://neverjustabuilding.org/ elements with a transition: 54
12 color | 0.3s | ease
10 color, opacity | 0.3s, 0.3s | ease, ease
7 border-color, color | 0.25s, 0.25s | ease, ease
7 color, box-shadow | 0.35s, 0.35s | ease, ease
7 color, background, box-shadow | 0.25s, 0.25s, 0.25s | ease, ease, ease
6 border-color, color | 0.3s, 0.3s | ease, ease
2 border-color | 0.3s | ease
2 background-size, color | 0.5s, 0.3s | cubic-bezier(0.2, 0.8, 0.2, 1), ease
1 color | 0.35s | ease
```

What the site does with them (scheme section 5): every control's fill and ink change over 400ms on
`cubic-bezier(0.22, 1, 0.36, 1)` and one spike runs along its foot in the same time; the bar's rule carries one pulse
per navigation and the page's spike rule fires as it lands, 560ms on the plot curve; blocks on the index are plotted in
from the inline start over 720ms on the same curve.

## The fly arena (2026-12-13)

Three references for `/adaptive-intelligence/fly`, found with the Awwwards MCP. Ideas and measurements only; no code or
assets were taken.

- **Window to Mars**, https://windowtomars.com/ (nominee). Taken: the framed stage with corner brackets, ruled live
  readout cells with the label above the value, and a live status chip. Left: the photography, the planet imagery and
  the orange palette.
- **Never Just a Building**, https://neverjustabuilding.org. Taken: a dataset drawn as points of light on black, which
  became the brain map (one point per neuron, lit by its rate). Left: the serif type and the scroll story.
- **Strike Drive**, https://strikedrive.xyz/. Taken: the raised three-quarter camera on a low-poly diorama and a round
  pad ringed by a glowing line, which became the circular arena with its blue rim. Left: the driving game, the green
  palette and every asset.

## The brain lab (2026-12-13)

Three references for `/adaptive-intelligence/lab`. The Awwwards MCP had no node-editor or evolution sites, so these come
from the open web. Ideas only; no code or assets were taken.

- **TensorFlow Playground**, https://playground.tensorflow.org/ (Smilkov and Carter). Taken: Play, Pause, Step and Reset
  side by side, and an edge's thickness for its weight. Sign is drawn with a dash and a different end mark as well as
  colour, so it never rests on colour alone. Left: its palette, layout and code.
- **cables.gl**, https://cables.gl/. Taken: connecting two operators by dragging a cable from port to port, and
  select-to-edit in a side panel. Left: its interface and code.
- **HTML5 Genetic Cars**, https://rednuht.org/genetic_cars_2/ (after BoxCar2D). Taken: a generation counter, best and
  mean fitness per generation, a mutation-rate control, elite clones and a fast mode that stops drawing. Left: its
  graphics, physics and code.

## The floating bar and the menu (2026-12-13)

After the global navigation of a product site: a translucent bar kept at the top, and a menu that unfolds as a sheet
from under it, rows following it down a beat late. The curves are the system sheet's (`cubic-bezier(0.32, 0.72, 0, 1)`
going in, `(0.4, 0, 1, 1)` going out) and the numbers are in shell.css.

## The keynote carousel (2026-12-13)

The owner asked for the "One more thing" hall to pin and scroll sideways, its photographs turning on a 3D carousel. The
Cover Flow became a ring of nine prints that the page scroll turns while the stage is pinned (`keynote/KeynoteHall.tsx`,
`keynote.css`). References found with the Awwwards MCP (`search_sites` with the gallery and horizontal-layout tags,
`get_site_details`); its motion capture still needs a global Playwright install, so the census below was taken with the
same small Playwright script as above (1440px, after 5s and one 1200px wheel). Ideas and measurements only; no code or
assets were taken.

- [AVEA](https://avea.studio/) (Awwwards Honorable Mention, 21 Oct 2026): took the scroll that turns cards standing in
  CSS 3D around the reader rather than sliding them, with a reading of how far through the turn you are (ours is "5 of
  9" under the caption). Measured: two `perspective` and two `preserve-3d` elements carry the scene, and its cards ease
  `transform` over 0.7 to 0.9s on `cubic-bezier(0.16, 1, 0.3, 1)`; ours is moved by the scroll itself, frame by frame,
  and only the settle eases (the browser's smooth scroll). Left: its white ground, its cards and its type.
- [Gabriel Cualladó](https://gabriel-cuallado.com) (Awwwards Site of the Day, 3 Jul 2021, horizontal layout): took
  black-and-white photographs of one life, in order, on black, crossed sideways by the vertical wheel, with only the
  picture and a short line under it. Measured: no sticky or snap in the CSS (the wheel is taken by script, the document
  is one screen tall) and only `opacity 0.5s ease` on its controls. We keep the page's own scroll and pin with
  `position: sticky`, so the reader's scrollbar, keys and momentum still work. Left: its outline display type and its
  layout.
- [Markys11](https://www.markys11.co.uk/) (Awwwards nominee, a 3D gallery for Mark Staples): took prints hung in a dark
  room with two round arrow buttons and a count under the one in front, and the next print reached by a drag or the
  arrows. Measured: `transform 0.8s cubic-bezier(0.2, 0.8, 0.2, 1)` on its pieces and `opacity 0.45s` on that curve.
  Left: its graffiti, its WebGL room and its colour.

The ring's measures are ours: nine faces 40deg apart, a print 300px wide at most (half a phone, 36% of a short window's
height), a radius of the half width plus a 32px gap over tan(20deg), 1400px of perspective seen from 35% down, the axis
leaning 7deg so the ring reads as a ring, faces past a quarter turn hidden, and 40svh (240px at least) of page scroll
per print. Under Still the prints are a flat row with a snap point each.

```text
https://avea.studio/
9 opacity, transform | 0.55s, 0.65s | ease, cubic-bezier(0.16, 1, 0.3, 1)
7 transform | 0.7s | cubic-bezier(0.16, 1, 0.3, 1)
4 transform | 0.9s | cubic-bezier(0.16, 1, 0.3, 1)
perspective 2, preserve-3d 2, sticky 0, scroll-snap 0
https://gabriel-cuallado.com
4 opacity | 0.5s | ease
perspective 0, preserve-3d 0, sticky 0, scroll-snap 0, document 900px tall at 900px
https://www.markys11.co.uk/
7 transform | 0.8s | cubic-bezier(0.2, 0.8, 0.2, 1)
2 opacity | 0.45s | cubic-bezier(0.2, 0.8, 0.2, 1)
```
