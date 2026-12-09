# RMH Study references

The lamp (a reading room at night: the timer is a dark disc whose rim of light burns down with the session, the people
in the room sit around it as small lights, Day is ink on warm paper, Literata for the numerals and the room's voice, and
a breath that runs only while the room is focusing) is recorded in
`docs/superpowers/specs/2026-12-09-rmhstudy-redesign.md`. These are the references it was measured against. Ideas and
measurements only (SR2): no markup, styles, script, pictures, fonts or copy came from any of them.

- [Trío de Eclipses](https://divulgacion.trioeclipses.es/): took the timer as a dark disc with a lit rim and the
  breathing tempo. Its corona scales from 1 to 1.05 over 6 s ease-in-out, alternating (a 12 s breath, five a minute),
  which became `rmhstudy-breath` at 1 to 1.035 on the same 6 s half-cycle, run only while a focus phase is running and
  visible. Its countdown sets large numerals beside small muted units, taken for the lamp's large minutes and small
  seconds. Its two corona layers drift against the pointer by about 1.7 px and 4.3 px across the window, taken for the
  lamp's pointer depth (fine pointers only, off under Still). Its scene change is a cross-fade with blur over 1100 to
  1400 ms on `cubic-bezier(0.65, 0, 0.35, 1)`, the site's `--ease-in-out`, taken for the move into lamp view
  (`--rms-t-scene`, 1400 ms). Its light comes from one place only, which is the scheme's rule that only the ring and the
  people around it carry phase colour. Its unit grey measured about 4:1, so ours is lifted to 4.5:1 or more.
- [TYSHA, Architecture of Silence](https://tyshahello.win/): took the quiet measure at the window edge, the reveals and
  the paper. Its decibel badge is a pill at the right edge with tabular figures and a 1 px rim, and each new value swaps
  with a 400 ms fade on `ease`: that is the edge readout (a small ring and the minutes left) that shows when the lamp is
  out of view, and the 400 ms minute swap (`rmhstudy-step`, a 24 px step from its `m-step`). Its arriving headings fade
  and unblur over 1100 ms and move over 1300 ms on `cubic-bezier(0.16, 0.84, 0.24, 1)`, rows 90 ms apart, which became
  `--rms-ease-reveal`, `--rms-t-reveal`, `--rms-t-rise` and `--rms-stagger`. Its `m-breathe` scale of 1.035 sets the
  breath's depth. Its warm paper ground with a sand ground one step darker and near-black ink is the Day relation (paper
  ground, sand desk); its muted numeral tone measured about 3.4:1 on paper, so our muted step is darker (6.01:1). Its
  mono folios in small capitals are the labels and counts.
- [SevenGrid](https://sevengrid.app/): took the week as vessels filled to a level, the loop that ends and the UI timing.
  Its habit week draws each partial day as a cell filled to a liquid line, with today outlined; that is the focus
  history's week shelf. Today's border breathes between the accent and a 30% mix over 2.4 s, twice only, then stops
  (`rmhstudy-today`). Its cells pop from scale 0.78 with 62 ms per column and 36 ms per row on a 520 ms base, taken for
  the shelf's fill and the planner's rows (`--rms-stagger-col`, `--rms-stagger-row`). Its year band wipes in with a
  clip-path over 1100 ms (`rmhstudy-wipe`). 586 of its roughly 750 transition slots use `cubic-bezier(0.32, 0.72, 0, 1)`
  (the site's `--ease-morph`, our `--rms-ease-ui`) at 140 to 340 ms, most often 200 ms, and its transforms use
  `cubic-bezier(0.2, 0, 0, 1)` (our `--rms-ease-press`); its spring `cubic-bezier(0.34, 1.56, 0.64, 1)` appears on seven
  small pops only, taken for a presence pip arriving. Its accent appears in two places a view at most, which is the rule
  for phase colour here.

Flashcards (`/study`, the spec's chunk 4) takes from the same three, on the site's own tokens and faces rather than the
room's palette. From Trío de Eclipses, the ring that is the session: a 28 px ring beside the card count whose arc is the
share of the batch graded, drawn from 12 o'clock. From TYSHA, the reveal, shortened for a screen a reader passes a
hundred times in a session (the answer rises 8 px and unblurs from 4 px over 320 ms on its
`cubic-bezier(0.16, 0.84, 0.24, 1)`, after a 64 px rule draws), and its 24 px step for the next card, here 240 ms. From
SevenGrid, the UI timing (`--ease-morph` at 240 and 320 ms) and its habit of letting colour mark one thing a view at
most, which is why the four grade buttons lose their per-grade colours and are told apart by word and key.

Runners-up, measured and set aside: [Casa Momo](https://www.casamomo.at/) (the warm cream-on-lamplit-brown relation; 183
animation frames a second at rest and no CSS transitions, and TYSHA covers the relation without a constant loop) and
[The Way Meditation](https://thewayapp.com/) (a blurred 600 to 800 ms reveal; the page is gated behind "click anywhere
to listen", and audio first does not suit a shared room).

Found on 2026-12-09 through the Awwwards MCP (`search_sites` by tag, colour and technology, then `get_site_details`),
and measured with a computed-style census of each live public home page in Chromium at 1280 by 800: every element's
transitions and animations, `document.getAnimations()` at rest and during six 500 px wheel steps, keyframe bodies,
animation frames per second at rest and a pointer sweep, with no form, shop or sign-in touched. Colours are described as
relationships; no palette, screenshot or score from any site is kept in the repository.
