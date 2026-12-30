# The epoch: one space, and every page a look at it

> Owner, 2026-12-30: "update the design system, especially navigation, as if it were iterated for a million years, where
> each iteration has pushed the boundaries of web design and navigation, almost like the two are interlinked in a liquid
> spherical hypergeometry. I need this to be extremely performant, uniquely RMH, and unlike any other website that has
> been thought of or created before." And: "People should feel euphoria when they hear the phrase 'RMH Studios
> Presents…'".

## The idea

The site is one sphere of four dimensions, and a page is one look at it. Behind every page are the same 48 linked
circles (Hopf's picture of that sphere) seen from the page's own side and in the page's own colour. The
[globe](navigation.md) is that sphere from outside, with the fire at its heart. So going somewhere is a **turn**, not a
load: the space turns, the page swings out on the globe's arm and the next one swings in, and the document never goes
away.

What follows from it:

- **A place has one colour, always.** On its page, in the globe when you point at it, and in the drop that opens when
  you press it. The colour is the reader's theme's ([sets](sets.md#the-ground)). While a page comes the globe takes its
  colour together with the space.
- **Nothing is laid over a page.** What is in the way fades; what is behind stays as it is. There is no veil, no scrim
  and no dark sheet in the navigation, so there is no flash of one either.
- **The space is alive.** It turns and leans slowly behind every page from the first paint, and a hand adds to that: a
  press, a scroll. It and the light in the globe are all that moves by itself. Until 2026-12-30 the rule here was
  "nothing moves by itself", which was ours and not the owner's, who asked for the site to be "fully animated and
  interactive and optimized", with the animated parts there "alongside the website smoothly instead of popping in". What
  a page says still stands still: only what is behind it and beside it moves. Under Still nothing does.

## The passage, from one page to the next

This is the move from a page that Rust draws to another ([page moves](../web-rs.md#page-moves)). From one to a page it
does not draw a document is loaded. From a page that React draws every move in the site stays with React's router, and
from one place to another the column swings round the globe in a view transition (`lib/orbit-transition.ts`).

| When                  | What                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| --------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| The press             | The place's colour opens as a drop under the hand and the space starts to turn. Over the drop comes the next page's own space, so a page that is slow leaves no empty window. A page whose colour is its own (a profile, a tag) waits for the document. The page sets off on the globe's arm and fades to a third in 110 ms, which is where it waits for a page that is slow. All of that is one animation, held until the page is let go: Chromium drops one that ended while the page's thread was busy, and the page stood there whole again |
| The next page is here | This one goes the rest of the way, 3.5 degrees in all, and then comes [the swap](../web-rs.md#page-moves). The names on the globe keep the place they had, and its light goes on                                                                                                                                                                                                                                                                                                                                                                |
| Two frames later      | It takes over the space that is there already, as it stands. The next page swings in from the other side in 520 ms. Its first picture is the dearest one, so the swing starts after it and not under it                                                                                                                                                                                                                                                                                                                                         |

Back turns the other way, and has its page's space in the drop too, unless that page comes back scrolled, where the
space is elsewhere. Under the open phone globe the page is hidden already and stays hidden while it goes. On a phone the
arm is under the page and not beside it. Under Still the next page is there.

What it costs without a graphics card: every sheet that turns is about 5 ms of drawing a frame at 1280 by 800, 17 to 20
ms for the three. A scroll has a frame to draw already, so the space holds still under a page that is being scrolled and
goes on 160 ms after (`data-rmh-held`); on a desktop only two of the three turn, over the largest. Before both it
dropped 11 to 34% of a scroll's frames there, now 2 to 3%, which is what this page drops with nothing moving at all. The
page's own thread pays nothing for it.

`lib/planet/space/space.ts` does it, with animations of `transform`, `scale`, `rotate` and `opacity` alone, each of
something that is painted once. So it goes on while the page's own thread builds the next page. No easing in it is a
`linear()` with points: Safari runs those on the page's thread, at 60 frames of a screen's 120.

The swap is the one moment nothing but the compositor moves, so it is kept short. The old page is taken out before the
next one's sheets go in, and from its end, or the browser works out the styles of a page nobody will see again: that was
two thirds of it (150 ms to 60 ms on a slow machine, 2026-12-30).

## The page: glass, and a poster

- **What lies on a page is glass** (`ground.css`): the space shows through at 40%, light runs along the top edge and the
  page's colour gathers at the foot. It is not blurred. What floats over a page, or sticks to the window while the page
  goes by, is whole ([the kit](kit.md)).
- **A page's name is a poster**: as large as fits its column on one line, 112px at most. `lib/title-ems.ts` and
  `layout::poster` say how wide a title is before any font is here, and the stylesheet does the rest.
- **A page React still draws has all of this**, its space too (`components/shell/Ground.tsx`). What it does not have is
  a layout of the epoch. `lib/__tests__/epoch-pages.test.ts` is the list of those, and it only gets shorter.

## The birth: "RMH Studios Presents"

A visit that begins on Home begins with one point of light in the middle of the title. The space opens out of it and so
do the letters, each round its own arc, and the page unrolls under them. It is all CSS in the first stylesheet, so it
starts with the first paint and waits for no script. The space is turning already while it is born, so there is no
moment when one picture takes over from another. The title is as large as the column, in the site's own heading face
(owner: "just use the normal header font"), and stays that large.

## The drawing

- **The mathematics** is one file twice: `lib/planet/space/fibres.ts` for the browser and
  `web-rs/crates/ui/src/fibres.rs` for the document, held equal by `fibres.json`. A circle of the sphere is seen as a
  circle, and a circle in perspective is an ellipse, so a thread is four numbers and not a string of points.
- **Where a page looks from** is `lib/planet/space/views.json`: twelve numbers a page, read by both. A new page gets a
  view nobody has. Its room is on the end side, under the title. Its name goes with its address in
  `web-rs/crates/ui/src/ground.rs` and in `lib/planet/space/sets.ts` (`NEAR`, where the address is another word), and
  its colour is a `[data-set='…']` rule in `web-rs/crates/ui/sheets/ground.css`.
- **The document has it already.** The server draws it as three sheets of SVG, under 12 KB together: the ribbons and the
  two families of threads. It is there with the first paint and without a script, and it is the only picture there is:
  until 2026-12-30 a worker's canvas took its place a moment later, as large as the window and at 60 frames a second.
- **Its life** is in `ground.css`. The sheets turn against each other, once round in two to four minutes, and each leans
  as it turns; because they are apart, that reads as depth and as the slow turn in the fourth dimension. They hold still
  while a page is scrolled. On a phone, where the space goes by with the page, scrolling moves them against each other
  in Chromium, which does that on the compositor.
- **Cost.** Three layers, painted once at half and a third of the screen's own grain: 24 MB on a phone at 3x, 16 MB on a
  1440 by 900 window at 2x, and three rectangles for the graphics card to put together on every frame. Nothing on the
  page's own thread: with that thread held for two seconds the space goes on turning in Chromium and in Firefox (WebKit
  on Linux runs no animation at all then, so Safari has to show it). On a machine without a graphics card a page at rest
  is at 56 to 60 frames a second in all three engines, and scrolling is the dear part (Firefox, a phone's window at 3x:
  37).
- **What keeps it on the compositor**, so that nobody takes it away (measured 2026-12-30; without it a page at rest was
  at 3 frames a second in WebKit and 8 in Firefox):
  - No `mask`, `clip-path`, `filter` or `backdrop-filter` on what holds the sheets. They melt at their rims through a
    mask inside their own SVG, painted once, and the foot of the space goes under a gradient of the page's colour.
  - One animation to an element, and none of them `reverse`.
  - Nothing that hangs on the scroll in WebKit or Firefox.
  - A box around the sheets that clips, or WebKit makes a layer of everything that comes after them.
  - In Firefox a sheet no larger than the window's longer side and an eighth.

## References (SR1)

Ideas only; the projection, the drawing and the motion are our own.

- [Niles Johnson's Hopf fibration](https://nilesjohnson.net/hopf.html): that the circles over one ring of the ball are a
  torus, and that turning the ball turns the tori inside out.
- [Dimensions, chapter 7](http://www.dimensions-math.org/Dim_CH7_E.htm): a slow turn in the fourth dimension reads as
  breathing, not as spinning.
- [Philogb's Hopf page](https://philogb.github.io/page/hopf/): a few circles at full size say more than hundreds.
