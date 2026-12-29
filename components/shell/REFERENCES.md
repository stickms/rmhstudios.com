# References: Orbit (the site tier, 2026-12-14)

The navigation has been [the planet](../../docs/design/navigation.md) since 2026-12-29; its references are there. What
is said here of the stem and the globe is what came before it.

Orbit is the site tier's look since the owner asked for an interactive, technologically forward but clean design that
stays legible and puts design first. Four schemes were built as prototypes and scored by three independent design
judges; Orbit won, with grafts from the runners-up. These are the references it was drawn from (docs/design-sources.md
SR1). Ideas and measurements only: no code, assets or screenshots from any of them are in this repository.

- [ZIRKA Interceptor](https://www.zrk.technology/): took the instrument restraint (white plates on a pale ground, one
  hot signal colour for the primary action and for state), the scroll-driven 3D product object on a pedestal, and the
  live local clock in the chrome.
- [iyO](https://iyo.audio/): takes the floating search capsule in the margin and the soft-lit hero object, lifted off
  the page by a long, low shadow (`--site-depth-lift`).
- [Quiet Cubes](https://quietcubes.com/): the laptop-on-plinth staging Home had until 2026-12-29 (a procedural model,
  not theirs) was taken from its product shots. Home has no hero now; its references are in
  `components/home/home-orbit.css`.
- [Sidewave](https://sidewave.it/): took the section index rail idea, the current place marked by a short bar on the
  inline-start edge, which Orbit uses for the stem's current place and the settings index.

Measurements taken: 44px pills and fields, a 14px field curve, 20px cards, a 28px pool, a 3px tab bar, durations of 160,
240, 420 and 620ms on one ease-out (`cubic-bezier(0.2, 0.8, 0.2, 1)`) and one spring.

## The Orbit interface (2026-12-14)

The owner asked for a site that does not lay out like every other one, that leaves people amazed, and that still puts
use first, "speeding up animations … if users are moving quickly, like apple-designed human interfacing with the swipe
up tab bar". Found through the Awwwards MCP (sites tagged for page transitions, unusual navigation and scroll motion).
Ideas only:

- FORMAT (Obys, Awwwards): took the idea that moving between pages is the site's signature, carried by the page itself
  rather than a loading veil. Not taken: its timings, its curtain, its type. Orbit's version turns the column round the
  planet (`lib/orbit-transition.ts`, orbit-signature.css section 6), in 340ms times the tempo.
- Mosby's Files (Awwwards): took the navigation as an object you handle rather than a list you read. Orbit already had
  the globe; the dock gestures (pull up to open, swipe across to step between places, now `lib/planet/gesture.ts`) make
  it handled.
- Shorthunt (Awwwards): took the page as a measured length, with where you are shown as a position along it. Orbit's
  altimeter (`Altimeter.tsx`) draws that as the globe bezel's ticks turned upright.
- Sidewave (above): the index rail again, here as the altimeter's section marks.
- iOS (not a site): the home indicator's projected release (a flick commits on where it would come to rest, not where
  the finger lifted) and the Photos fast-scroll grip that comes up only during a fast scroll.

Measurements taken: a decision after 10px of travel with a 1.2 axis margin, a 0.998 deceleration rate for the projected
release, a third of the travel (or 0.6 px/ms) to commit a pull, 72px or 0.5 px/ms to commit a swipe.

## The margin and the account's menu (2026-12-27)

The owner asked for a right column with more in it, each part titled and parted from the next, the globe always in
reach, the footer always last, and an account menu that is "one contiguous shape" growing out of the avatar. The first
two were found through the Awwwards MCP and looked at in their gallery previews, not measured. Ideas only:

- Niice (https://niice.nl/, Awwwards): took the strip that stays pinned at the window's end while the page moves beside
  it. Here only the column's head is pinned (search, account, globe); the rest rides with the page.
- Anish Soni Portfolio (https://anishdesignn.com/, Awwwards): took the short titled lists, one line to an entry, that
  read as an index. Not taken: its tabs.
- Prime Asia Leather (https://primeasialeather.com/, measured earlier for `components/ui/morph-menu.css`): took a
  trigger that becomes its panel. Ours keeps the avatar still and moves only the far edges.
- iOS (not a site): the Dynamic Island's growth, one outline whose corner stays full while its sides run out, width
  first.

Measurements, ours: 32 and 48px rows, a 14px title, 480ms open and 336ms closed for the menu, 540ms for the globe's
crossing and 420ms for everything it pushes (all after the site's tempo).
