# RMH Cars references

The coach-house scheme (lacquer, claret boards, gilt as a line only, Marcellus and Lora, the coach-door motion) is
recorded in `docs/superpowers/specs/2026-12-07-cars-site-scheme.md`. These are the references it was measured against.
Ideas and measurements only (SR2): no markup, styles, script, pictures, fonts or copy came from any of them.

- [Coachman Luxury Transport](https://coachmanluxury.com/): took the idea that the fleet pictures carry the page, and
  the timing of the menu and page change. A census of its running transitions (1,175 in use) put the bulk at 250 to
  300 ms on `ease`, which set the coach door's two leaves at 240 ms, one beat under it, so a navigation never waits on
  the door.
- [Pyzhevsky](https://pyzhevsky.estate/): took the keylined, framed photograph (the arched gilt mount of the albumen
  pictures) and the house easing. Its 247 running transitions sit on `cubic-bezier(0.25, 0.74, 0.22, 0.99)` at 0.4 to
  0.8 s for reveals and `cubic-bezier(0.7, 0, 0.4, 1)` for wipes. Both are the house curves as measured: `--c-ease`
  for every reveal and settle (the fare unroll, the showroom rows, the route draw, the 520 ms `--c-t-reveal`) and
  `--c-door` for every door leaf and wipe (the coach-door page change, the arrival, the index doors' swing, the
  ownership stamps), a hard start and a soft landing.
- [Celebrity Hotels](https://www.celebrity-hotels.com/): took the serif-led editorial head over a photograph (the page
  head recipe: small-caps kicker, display title, reading lede) and the short hover answer, 180 to 300 ms on transform
  and colour. `--c-t-hover` is its short end, 180 ms, for the gilt underline, the livery chips and every hover.
- [Rivian](https://rivian.com/): took the rule that a vehicle state is shown by shape and word as well as colour, for
  the Drive app's lamps (ring, disc, square, diamond, each with its word).

Measured on 2026-12-08 with a computed-style census of each live page in Chromium at 1280 by 800 (the Awwwards MCP's
`get_motion_dna` needs a browser this machine's MCP does not have, and its motion corpus was empty for these sites).
