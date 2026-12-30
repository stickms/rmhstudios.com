# The water set: the shared controls

> Buttons, fields, tabs, switches, lists, menus and toasts, drawn in the language of [the globe](navigation.md) (owner,
> 2026-12-29: "all aspects of the website must be redesigned"). Written in `components/ui/liquid.css`; the ground and
> its glass are in `web-rs/crates/ui/sheets/ground.css`, the page head in `components/feed/feed/base.css`. React and
> Rust pages read the same sheets, so a change there is a change to both. The markup is written twice: `components/ui/`
> for React, `web-rs/crates/ui/src/ui/` and `islands/` for Rust.

## The idea

The site is navigated by [a globe of light](navigation.md). Everything you touch is one liquid, in one of four states.

| State      | What it is                                                                                                    | Where                                                           |
| ---------- | ------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------- |
| **Sheet**  | The globe's glass laid flat: the space shows through, light along the top edge, the page's colour at the foot | Posts, settings, lists, cards, dialogs                          |
| **Vessel** | An outline waiting to be filled                                                                               | Every button but the primary                                    |
| **Basin**  | A sheet with a waterline along its foot                                                                       | Fields, selects, the search                                     |
| **Dark**   | The reader's ink, `--planet-ink` in every theme (the ink for a chosen tab)                                    | The chosen tab, a menu, a list to pick from, a tooltip, a toast |

What is dark is what you just touched. What is orange is where you are, or the one thing to do.

## How each part behaves

- **Lists cling.** The sheets of one list lie 3px apart (`--lq-gap`) on 6px corners (`--lq-cling`), so they read as one
  body; its outer corners are 28px. The sheet under the pointer beads up: all its corners go to 28px (`--lq-bead`) in
  350ms on the spring. That is the hover, so a row needs no fill. A list that is not made of links does not bead.
- **Buttons fill.** The tide rises from under the button with a curved surface and the word turns to the ground's colour
  as it goes under, in 460ms. The primary is already full, of the accent, and the ink rises through it. Danger fills
  with the danger colour. On touch there is no hover, so a press is the tide.
- **The chosen tab is a drop.** When the choice changes the drop travels under the words to the new one
  (`components/ui/tab-glide.ts`), in three slices so its round ends never squash.
- **A switch is a moon.** Off, a new moon at the start of an empty track; on, a full one at the end of a dark track. It
  waxes as it crosses, so the state is place, shape and tone.
- **A radio** is a drop in a ring. **A checkbox** is a small vessel that fills.
- **An empty state** is a moon coming up over a horizon.
- **A page's title is a poster**: its name on the space itself, as large as the column holds on one line (34px at least,
  112px at most).
- **The ground is [the space](epoch.md)** in the page's own colour. A page without a set has its plain colour and one
  low light above the title (`components/shell/orbit-signature.css`).
- **What floats is whole.** Glass is for what lies on the page. A menu, a dialog, a bar that sticks to the window: these
  have words under them, so they keep the solid surface (`data-solid` asks for it by hand).
- **Words are never glass.** Inside `.site-main` and `.site-margin` `--site-surface` is see-through. Text on a dark fill
  takes `--on-surface`; a test in `web-rs/crates/ui/src/ground.rs` holds the sheets to it.

## What it must hold

- **Text.** 4.5:1 on every state, both ends of a tide included. On dark water: text 17.5:1, muted 7.9:1, danger 8.6:1.
- **Edges.** A control's own boundary is 3:1: a vessel's outline is the ink, a basin's waterline and a switch's ring are
  `--site-edge`.
- **Cost.** Shapes, never a filter. A blur over a container is the usual way to draw this and stutters on phones. A tide
  is one gradient moved for 460ms, a bead one radius for 350ms, a switch one inset shadow. Nothing runs at rest.
- **Still.** The tide is there at once, nothing beads, the moon changes phase without crossing.
- **Forced colours.** A field's clear border and a checkbox's own picture come back.
- **44px** on every pointer, whatever is painted.

## Using it

- Use the components; they carry it. A page's own list takes the three tokens and `--lq-beading`: `gap: var(--lq-gap)`,
  `border-radius: var(--lq-cling)`, and on hover `var(--lq-bead)`.
- The controls look like this inside `.site-shell`. A dialog stands outside it, in `<body>`, and has `data-orbit-scope`
  on its content to take the same form (`components/ui/dialog.tsx` sets it).
- A surface that floats is `.surface-overlay`. With `role="menu"` or `role="listbox"` it is dark water by itself: the
  `--site-*` tokens are set again on it, so what stands on it needs no dark version of its own. Anything read for longer
  than a moment (a dialog, a card about a person) stays a sheet.
- A set ([sets.md](sets.md)) styles what it is made of and leaves these alone.

The references are listed at the top of `components/ui/liquid.css`.
