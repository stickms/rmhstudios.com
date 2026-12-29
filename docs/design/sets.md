# Sets: every main page is its own production

> The direction for the redesign of the site's main pages (owner, 2026-12-29: "I want each page to feel truly unique,
> unlike any other website experience and I want most pages to have their own identity that is still 'uniquely RMH'").
> Games and apps with their own shell are not part of it. [design.md](../../design.md) section 1 still binds every page,
> and [design sources](../design-sources.md) SR1 to SR7 still say how work starts.

## The idea

The site is a studio, and a studio **presents**. Each main page is a set built on the same lot: a real thing you could
walk up to, with its own material, its own lettering and one thing it does that no other page does. Home is a scroll
that unrolls from its title. The store is a vending machine. The library is a card catalogue.

**Quiet first.** (The owner asked for "minimalistic and professional" of Home's title, 2026-12-29; it holds for the
rest.) A set shows in how the page is laid out and how it behaves, drawn in the site's own surfaces with one small
accent. No page-wide coloured cabinet, enamel, rivets, glare or heavy borders: if a screenshot looks like a theme park,
halve it.

A set is not a skin. Its form does the page's work: the slots of the machine ARE the products, the drawers ARE the
shelves. If the metaphor makes a task slower or a word less clear, the metaphor loses.

## What makes it RMH (the same on every set)

1. **The frame.** The stem, the margin, the 640px column, the globe, the search and the account menu do not move or
   change size from page to page. A reader never has to find the site again.
2. **The title card.** Every set opens with its name, in the site's heading face. On Home the owner turned down a
   copperplate script and then two quiet humanist cuts for it (2026-12-29: "just use the normal header font"), so a page
   gets its character from its set, its layout and the way its title arrives: ink is written, a flap board flips, a
   stamp lands. Lettering of another kind only where the set is made of it (the bulbs of a marquee, the flaps of a
   board), and then plain and professional; cut it to the letters it needs and embed it in the page's sheet.
3. **The planet plays every part.** The globe in the margin takes the set's material (`data-set` on the shell): a
   gumball, a wax seal, a plotted star. Same place, same size, same function.
4. **The hands.** Text is the reader's own face from the token, 4.5:1 or better. Buttons, fields, menus, dialogs and
   toasts are the shared kit. A set styles what it is made of, not what a control is.
5. **The colour.** One material colour of its own per set, mixed from `--site-*` tokens so all themes, the reader's own
   themes and both editions follow. No set has a fixed background picture.

## What every set must hold

- The page is complete and in its place in the server's HTML and first stylesheet. No flash, no late sheet, no layout
  shift; the arrival is CSS and plays once, content readable within 700ms.
- One signature mechanic, on transform and opacity. Nothing runs at rest. Under Still everything is where it ends.
- Its own sheet, loaded by that page only: at most 12 KB compressed with the title's letters in it. No picture that CSS
  or an inline SVG can draw. A script part only for something the reader does.
- Works by keyboard and with a screen reader exactly as a plain list would. Decoration is hidden from both.
- Phone first: at 390px the set is as good as at 1280px, not a remnant of it. Arabic mirrors it.
- Three references named at the top of the sheet (SR1), and nothing taken from them but ideas (SR2).
- Built in Rust, once. A page is not first copied and then redesigned.

## The sets

| Page                    | The set                                 | Title                                        | What it does                                                                           |
| ----------------------- | --------------------------------------- | -------------------------------------------- | -------------------------------------------------------------------------------------- |
| Home                    | A scroll                                | The heading face, written in ink             | The title's rule becomes a rod; updates and feed unroll from it                        |
| Games & Apps            | A cinema marquee over a wall of posters | Marquee letters on rails, set one by one     | The chosen game's name is set on the marquee; its poster lights                        |
| News                    | A broadsheet coming off the press       | Condensed wood type, inked unevenly          | The front page prints line by line; sections are folds                                 |
| Library                 | A card catalogue                        | Engraved label capitals in a brass frame     | Shelves are drawers that pull out; a book is its card, with stamps of when you read it |
| Communities             | A wall of embroidered patches           | Chain-stitch script                          | Each community is a patch sewn from its own name; joining stitches the edge            |
| Store                   | A vending machine                       | Enamel sign lettering                        | Every item has a slot code; you can type it, and what you buy drops into the tray      |
| Predictions             | A departures board                      | Split-flap                                   | Odds are flaps that turn when they change; a settled market has departed               |
| Explore                 | An observatory (the nebula stays)       | Star-chart capitals                          | Results are plotted on the chart                                                       |
| Create                  | A call sheet and its clapperboard       | Chalk and stencil                            | Choosing what to make claps the board and fills the sheet in                           |
| Inbox                   | A sorting office                        | Postmark lettering                           | Conversations are pigeonholes; a new letter slides in; answering stamps it             |
| Notifications           | A ticker tape                           | Dot-matrix                                   | One tape, newest first, torn off when read                                             |
| Profile                 | A backstage pass                        | The member's own name, typeset by their pass | The pass hangs and turns: the front is who, the back is what they did                  |
| Settings                | A mixing desk                           | Embossed label tape                          | Sections are channels; a switch is a switch                                            |
| Study                   | An examination hall                     | Typewriter and red pencil                    | Papers handed out, marked in pencil                                                    |
| Toolbox                 | A foam-cut tool drawer                  | Laser-cut stencil                            | Every tool sits in its own cutout; taking one leaves its shape                         |
| Developer               | A telephone switchboard                 | Engraved Bakelite                            | Endpoints are jacks; a cord joins a request to its answer                              |
| Services                | A rolling card index                    | Slab capitals                                | Cards turn on a drum                                                                   |
| Ventures                | Share certificates                      | Guilloche engraving                          | Each venture's certificate has a guilloche drawn from its name                         |
| Site history            | A core sample                           | Surveyor's hand                              | The site's past as strata; depth is time                                               |
| Roadmap                 | A line map                              | Transit signage                              | Work is stations on lines; done ones are filled                                        |
| History (yours)         | A tape being rewound                    | Cassette label pen                           | Days are lengths of tape                                                               |
| Help                    | A front desk with a bell                | Hotel key-fob enamel                         | Answers hang on the key rack                                                           |
| Security                | A vault door                            | Machined numerals                            | The bolts draw back as the page is read                                                |
| Terms, privacy, credits | A typed contract                        | Typewriter                                   | Clauses in carbon copy, the seal at the foot                                           |
| Post                    | A letter on the desk                    | None: the post is the title                  | Replies are clipped under it                                                           |
| Search, tags            | A luggage tag                           | Stencil                                      | The query is the tag; results are what it was tied to                                  |
| Wallet, coins           | A mint                                  | Coin legend, on the curve                    | A coin is struck with each day's reward                                                |
| Achievements            | A medal cabinet                         | Ribbon lettering                             | Ribbons drawn from what they were for                                                  |
| Sign in                 | A stage door                            | Neon tube, one stroke                        | The light over the door comes on                                                       |
| Not found               | Film leader                             | Countdown numerals                           | The reel ran out; it counts back to home                                               |
| Admin                   | The control room                        | None                                         | Plain and fast: the one place without a performance                                    |

The table is the plan, not a contract: whoever builds a page looks at it with the page's real content and three
references first, and writes here what changed and why.

## Order

Home; then what a visitor meets first (Games & Apps, News, Communities, Store, Library, Explore, post, profile); then
what a member uses daily (Inbox, Notifications, Settings, Create, Predictions, Study); then the rest.
