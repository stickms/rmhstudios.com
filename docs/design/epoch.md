# The epoch: one space, and every page a look at it

> Owner, 2026-12-30: "update the design system, especially navigation, as if it were iterated for a million years, where
> each iteration has pushed the boundaries of web design and navigation, almost like the two are interlinked in a liquid
> spherical hypergeometry. I need this to be extremely performant, uniquely RMH, and unlike any other website that has
> been thought of or created before." And: "People should feel euphoria when they hear the phrase 'RMH Studios
> Presents…'".

## The idea

The site is one sphere of four dimensions, and a page is one look at it. Behind every page are the same 48 linked
circles (Hopf's picture of that sphere) seen from the page's own side and in the page's own colour. The
[globe](navigation.md) is the same sphere seen from outside. So going somewhere is a **turn**, not a load: the space
turns, the page swings out on the globe's arm and the next one swings in, and the document never goes away.

What follows from it:

- **A place has one colour, always.** On its page, in the globe when you point at it, and in the drop that opens when
  you press it. The colour is the reader's theme's ([sets](sets.md#the-ground)).
- **Nothing is laid over a page.** What is in the way fades; what is behind stays as it is. There is no veil, no scrim
  and no dark sheet in the navigation, so there is no flash of one either.
- **Nothing moves by itself.** The space moves because a hand did something: a press, a scroll, a visit that begins.

## The passage, from one page to the next

| When                  | What                                                                                                                                                                                                                                                                           |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| The press             | The place's colour opens as a drop under the hand and the space starts to turn. A page whose colour is its own (a profile, a tag) waits for the document. The page sets off on the globe's arm and fades to a third in 110 ms, which is where it waits for a page that is slow |
| The next page is here | This one goes the rest of the way, 3.5 degrees in all, and then comes [the swap](../web-rs.md#page-moves). The names on the globe keep the size and place they had                                                                                                             |
| Two frames later      | The next page swings in from the other side in 520 ms. Its first picture is the dearest one, so the swing starts after it and not under it                                                                                                                                     |

Back turns the other way. On a phone the arm is under the page and not beside it. Under Still the next page is there.

`lib/planet/space/space.ts` does it on the page and `worker.ts` draws. The page's own thread is asked for two compositor
animations; the canvas is drawn by a worker, so a page that is slow to build does not hold the picture.

The swap is the one moment nothing but the compositor moves, so it is kept short. The old page is taken out before the
next one's sheets go in, and from its end, or the browser works out the styles of a page nobody will see again: that was
two thirds of it (150 ms to 60 ms on a slow machine, 2026-12-30).

## The page: glass, and a poster

- **What lies on a page is glass** (`ground.css`): the space shows through at 40%, light runs along the top edge and the
  page's colour gathers at the foot. It is not blurred. What floats over a page, or sticks to the window while the page
  goes by, is whole ([the kit](kit.md)).
- **A page's name is a poster**: as large as fits its column on one line, 112px at most. `lib/title-ems.ts` and
  `layout::poster` say how wide a title is before any font is here, and the stylesheet does the rest.
- **A page React still draws has all of this**, with the space standing still (`components/shell/Ground.tsx`). What it
  does not have is a layout of the epoch. `lib/__tests__/epoch-pages.test.ts` is the list of those, and it only gets
  shorter.

## The birth: "RMH Studios Presents"

A visit that begins on Home begins with one point of light in the middle of the title. The space opens out of it and so
do the letters, each round its own arc, and the page unrolls under them. It is all CSS in the first stylesheet, so it
starts with the first paint and waits for no script; the canvas takes the picture over when it is done, or when the
reader goes on. The title is as large as the column, in the site's own heading face (owner: "just use the normal header
font"), and stays that large.

## The drawing

- **The mathematics** is one file twice: `lib/planet/space/fibres.ts` for the browser and
  `web-rs/crates/ui/src/fibres.rs` for the document, held equal by `fibres.json`. A circle of the sphere is seen as a
  circle, and a circle in perspective is an ellipse, so a thread is four numbers and not a string of points.
- **Where a page looks from** is `lib/planet/space/views.json`: twelve numbers a page, read by both. A new page gets a
  view nobody has. Its room is on the end side, under the title.
- **The document has it already.** The server draws the threads as an SVG under 12 KB, so the ground is there with the
  first paint and without a script.
- **Cost.** At rest nothing is drawn. While it turns, a frame of the space at 1440 by 900 is about 5 ms without a
  graphics card, on the worker. A machine that falls behind draws fewer pixels.

What made it dear, so that nobody puts it back: `clip()` on a 2D canvas makes every stroke under it about 15 times
dearer in Chromium. Two colours at once are put together by `destination-in` and `destination-over` instead (`layered`
in `globe/glass.ts`), and a gradient that does not change is painted once and laid down unscaled.

## References (SR1)

Ideas only; the projection, the drawing and the motion are our own.

- [Niles Johnson's Hopf fibration](https://nilesjohnson.net/hopf.html): that the circles over one ring of the ball are a
  torus, and that turning the ball turns the tori inside out.
- [Dimensions, chapter 7](http://www.dimensions-math.org/Dim_CH7_E.htm): a slow turn in the fourth dimension reads as
  breathing, not as spinning.
- [Philogb's Hopf page](https://philogb.github.io/page/hopf/): a few circles at full size say more than hundreds.
