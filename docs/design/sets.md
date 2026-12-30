# Sets: every main page is its own production

> The direction for the redesign of the site's main pages (owner, 2026-12-29: "I want each page to feel truly unique,
> unlike any other website experience and I want most pages to have their own identity that is still 'uniquely RMH'").
> And all of it: "all aspects of the website must be redesigned" (owner, 2026-12-29). That is the frame and the
> navigation ([navigation.md](navigation.md)), the shared controls and rows, and every page, the small ones included. No
> part is done because it already looked fine. Games and apps with their own shell are not part of it.
> [design.md](../../design.md) section 1 still binds every page, and [design sources](../design-sources.md) SR1 to SR7
> still say how work starts.

## The idea

The site is a studio, and a studio **presents**. Each main page is a set built on the same lot: a real thing you could
walk up to, with its own material, its own lettering and one thing it does that no other page does. Home is a scroll
that unrolls from its title. The store is a vending machine. The library is a card catalogue.

**Bold, and useful first.** (Owner, 2026-12-29: "the pages should be as bold as possible while still remaining utility
(usability-first) and aesthetically pleasing and uniquely RMH".) What that means here, so that it can be checked:

- **Told apart at a glance.** Shrink the first screen to 200px wide and blur it: which page it is must still be plain.
  If it could be any page of the site, it is not done.
- **One thing at a scale nobody expects.** One element three to six times the size of what is around it: the sign, the
  chosen poster, the balance, the headline. The rest is calm so that it can be loud.
- **Colour over an area, not on an edge.** The set's colour fills the page's ground or a large part of it, in Day and in
  Night, and text on it holds 4.5:1. A small accent on the site's grey is not a set.
- **The content is the spectacle.** Posters, items, covers, faces and numbers at size. Never empty ornament around small
  content.
- **The task comes first.** What the reader came for is in the first screen at 390x844 and at 1280x800, takes no more
  presses than before, and never waits for an animation. No scroll is taken over.
- **Drawn, not dressed up.** The object is reduced to its geometry: flat shapes, a strong grid, exact motion. No fake
  wood, enamel, rivets or glare, and no period lettering.

A set is not a skin. Its form does the page's work: the slots of the machine ARE the products, the drawers ARE the
shelves. If the metaphor makes a task slower or a word less clear, the metaphor loses.

## What makes it RMH (the same on every set)

1. **The frame.** [The globe](navigation.md) with the places on it, the search and the account menu do not move or
   change size from page to page. A reader never has to find the site again. A page whose content earns the room may run
   to the window's far edge (932px in place of 640 at 1280, 1252px at 1920); reading text stays at 640. It says so with
   `<span hidden data-shell-margin="off" data-shell-wide>`, or `wide` on `PageLayout`; the shell does the rest, the
   scroll ruler included. The content then has to fill it: more columns, bigger pictures, never one column in a void.
2. **The title card.** Every set opens with its name, in the site's heading face. On Home the owner turned down a
   copperplate script and then two quiet humanist cuts for it (2026-12-29: "just use the normal header font"), so a page
   gets its character from its set, its scale and the way its title arrives: ink is written, a flap board flips, a stamp
   lands. The title may be as large as the page can hold. No other display face.
3. **The space is behind every page.** The same sphere of four dimensions, seen from the page's own side
   ([epoch.md](epoch.md)), and the globe that is that sphere from outside, in the same place with the same names.
4. **The hands.** Text is the reader's own face from the token, 4.5:1 or better. Buttons, fields, menus, dialogs and
   toasts are the shared kit, drawn as [one liquid](kit.md). A set styles what it is made of, not what a control is.
5. **The colour.** One colour of its own per set, at full strength in Day and in Night, mixed from `--site-*` tokens so
   that the reader's own themes and both editions follow. No set has a fixed background picture. The colour is
   [the ground](#the-ground) of the whole window, not of a box in it.
6. **The mark.** Something of the site's own drawing is in the set's geometry: the six petals of the mark, the globe's
   dots and orbit, the dial with its ember point. It is why the page could be no one else's.

## The ground

No page stands on blank white or black (owner, 2026-12-29: "ensure we're coloring the background and adding interesting
backgrounds to fit the page"). Every page of the site has a ground: one colour over the whole window and, in two more
tones of it, the page's own look at [the space](epoch.md). `web-rs/crates/ui/src/ground.rs` says which page has which
(`lib/planet/space/sets.ts` for a page React draws), `web-rs/crates/ui/sheets/ground.css` the colours and
`lib/planet/space/views.json` where each looks from.

- **It is the page's own.** Until the epoch each page had a drawing of its own (a tide, stage lamps, a quilt). They were
  25 unrelated pictures, and none could turn into the next. Now there is one thing, and no two pages see it from the
  same side: a new page gets a view nobody has, not a neighbour's.
- **The colour is the theme's** (owner, 2026-12-29: "try to enforce color schemes according to the site theme the user
  has selected"). A theme has four colours of its own, `--site-glow-1` to `-4`, and its accent. Day and Night have gold,
  rose, sea and night blue; a bought theme has its three glows and its accent. A page says which of them it takes
  (`--set-glow`) and how far it is turned from it (`--set-turn`, 30 degrees at most), and never a hue. A test holds it.
- **So are the large shapes on it.** The library's case, the departures board, the slate, the settings desk and the
  store's front are `oklch(from var(--set-hue) …)`: they say how light and how strong they are, and the theme says the
  colour. A chroma is `min(calc(c*1.2),…)`, so a grey theme gives grey and not red.
- **A thing keeps its colour in Day and Night, and gives way to a chosen theme.** A post has its writer's name colour, a
  community its own, Games the poster on stage: the page gives a hue and a chroma (`Head::ground`). In a bought theme
  the page is the theme's, and so is what draws a hue from its name (a poster with no picture, a plate in the store, a
  section of the news): write it as `var(--theme-dye, oklch(.6 .17 var(--h)))`. A colour that somebody picked, a
  community's or a member's, stays on the thing itself.
- **Mixed, never picked.** `--ground` and its two tones come from `--site-bg` and that colour. How light it is comes
  from the theme too (`--site-ground-l`). The quiet inks and the cards are mixed with it.
- **It holds 4.5:1.** Everything written straight on the ground, on all three tones, in both editions and in bought
  themes. `testing/e2e/rust-pages.mjs` measures it on every page.
- **It turns, slowly.** Three sheets of inline SVG, under 12 KB together, painted once and moved by the compositor
  ([the drawing](epoch.md#the-drawing)). Past 1024px it stays behind the page as it scrolls; on a phone, and always on
  iOS, it is at the top of the page and fades out, so that Safari's bars take the plain colour. It is gone in forced
  colours, more contrast and print.

## What every set must hold

- The page is complete and in its place in the server's HTML and first stylesheet. No flash, no late sheet, no layout
  shift; the arrival is CSS and plays once, content readable within 700ms.
- One signature mechanic, on transform and opacity. Nothing of the set runs at rest: only the space behind it moves.
  Under Still everything is where it ends.
- Its own sheet, loaded by that page only: at most 12 KB compressed. No picture that CSS or an inline SVG can draw. A
  script part only for something the reader does.
- Its words are never `--site-surface`, which is glass on a page: `--on-surface` is the solid tone.
- Works by keyboard and with a screen reader exactly as a plain list would. Decoration is hidden from both.
- Phone first: at 390px the set is as good as at 1280px, not a remnant of it. Arabic mirrors it.
- Three references named at the top of the sheet (SR1), and nothing taken from them but ideas (SR2).
- Built in Rust, once. A page is not first copied and then redesigned.

## The sets

| Page                    | The set                                   | What it does                                                                                                              |
| ----------------------- | ----------------------------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| Home                    | The studio's name, as large as the column | The title and the space behind every page are born out of one point ([epoch](epoch.md)); updates and feed unroll under it |
| Games & Apps            | A cinema marquee over a wall of posters   | The chosen game's name is set on the marquee, and Play is under it                                                        |
| News                    | A broadsheet coming off the press         | The front page prints line by line; sections are folds                                                                    |
| Library                 | A card catalogue                          | Shelves are drawers that pull out; a book is its card, with stamps of when you read it                                    |
| Communities             | A wall of patches                         | Flat geometry from each community's name, not embroidery; joining stitches the edge                                       |
| Store                   | A vending machine                         | Every item has a slot code; you can type it, and what you buy drops into the tray                                         |
| Predictions             | A departures board                        | Odds are flaps that turn when they change; a settled market has departed                                                  |
| Explore                 | An observatory (the nebula stays)         | Results are plotted on the chart                                                                                          |
| Create                  | A call sheet and its clapperboard         | Choosing what to make claps the board and fills the sheet in                                                              |
| Inbox                   | A sorting office                          | Conversations are pigeonholes; a new letter slides in; answering stamps it                                                |
| Notifications           | A ticker tape                             | One tape, newest first, torn off when read                                                                                |
| Profile                 | A backstage pass                          | The pass hangs and turns: the front is who, the back is what they did                                                     |
| Settings                | A mixing desk                             | Sections are channels; a switch is a switch                                                                               |
| Study                   | Shelves of piles, a ranking and a year    | A deck is as thick as its cards; the year is a wheel of days in the ring of its own space                                 |
| Toolbox                 | A foam-cut tool drawer                    | Every tool sits in its own cutout; taking one leaves its shape                                                            |
| Developer               | A telephone switchboard                   | Endpoints are jacks; a cord joins a request to its answer                                                                 |
| Services                | A rolling card index                      | Cards turn on a drum                                                                                                      |
| Ventures                | Share certificates                        | Each venture's certificate has a guilloche drawn from its name                                                            |
| Site history            | A core sample                             | The site's past as strata; depth is time                                                                                  |
| Roadmap                 | A line map                                | Work is stations on lines; done ones are filled                                                                           |
| History (yours)         | A tape being rewound                      | Days are lengths of tape                                                                                                  |
| Help                    | A front desk with a bell                  | Answers hang on the key rack                                                                                              |
| Security                | A vault door                              | The bolts draw back as the page is read                                                                                   |
| Terms, privacy, credits | A typed contract                          | Clauses in carbon copy, the seal at the foot                                                                              |
| Post                    | A letter on the desk                      | Replies are clipped under it                                                                                              |
| Search, tags            | A luggage tag                             | The query is the tag; results are what it was tied to                                                                     |
| Wallet, coins           | A mint                                    | A coin is struck with each day's reward                                                                                   |
| Achievements            | A medal cabinet                           | Ribbons drawn from what they were for                                                                                     |
| Sign in                 | A stage door                              | The light over the door comes on                                                                                          |
| Not found               | Film leader                               | The reel ran out; it counts back to home                                                                                  |
| Admin                   | The control room                          | Plain and fast: the one place without a performance                                                                       |

The table is the plan, not a contract: whoever builds a page looks at it with the page's real content and three
references first, and writes here what changed and why.

## Built

What each set became, and why it moved from the plan. The composition and its references are at the top of the sheet.
The other pages in `PAGES` (`web-rs/crates/ui/src/pages/mod.rs`) have no sheet there: they stand in the shared frame on
a ground of their own. `lib/__tests__/epoch-pages.test.ts` lists the pages React still draws.

| Page                     | Sheet (`web-rs/crates/ui/sheets/`) | What was built                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| ------------------------ | ---------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Home                     | `components/home/home-orbit.css`   | The studio's name as large as the column, born out of one point of light with the space behind it ([the birth](epoch.md#the-birth-rmh-studios-presents)); the updates and the feed unroll under it                                                                                                                                                                                                                                                                                                                                                                                                         |
| Games & Apps             | `games.css`                        | As planned: the title that is on fills a stage, its name set across its key art tile by tile, over a wall of posters                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| News                     | `news.css`                         | A front page off the press. The lead is set as large as its length allows on its section's ink; the section inks are the printer's colour strip that serves as the index                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| Post                     | `post.css`                         | The post is the page's title on a sheet of its author's colour, not a letter on a desk: the words are what the reader came for. Replies hang from it on one thread, not on clips                                                                                                                                                                                                                                                                                                                                                                                                                           |
| Communities              | `communities.css`                  | As planned: a wall of sewn patches drawn from each name, joined from the wall. A community's own page wears its patch at size                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| Library                  | `library.css`                      | The drawers stand open under one large card, the book you were last in: closed drawers hid every book behind a press. The date you read it is stamped on the card                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| Store                    | `store.css`                        | One item stands huge on the store's own colour with its slot code, and the shelves beside it are the goods worn. A code can be typed. Daily counts down to midnight over three bundle bays, and a seller's storefront is in their own colour                                                                                                                                                                                                                                                                                                                                                               |
| Predictions              | `predictions.css`                  | As planned: a departures board, dark in both editions. A market is a flight with its odds on split flaps, and under it the counter where a stake is bought                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| Profile                  | `profile.css`                      | As planned: a backstage pass on its strap in the person's own colour, their name as large as it fits. What they did stands beside the posts; on a phone the pass turns over                                                                                                                                                                                                                                                                                                                                                                                                                                |
| Followers and following  | `follows.css`                      | The door list of the pass: the two counts are its two sides, each person a sheet with their colour down its edge                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| Notifications            | `inbox.css`                        | As planned: one strip with sprocket holes under its reel, which stands large with the count of new ones. A new row is inked in the page's colour; reading it tears it flat. Drawn at `/messages?tab=notifications`                                                                                                                                                                                                                                                                                                                                                                                         |
| Explore's results        | `explore.css`                      | As planned: each result is a star on the chart, surer hits nearer the middle, under the number of its row                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| A tag                    | `explore.css`                      | A luggage tag as wide as the page in the tag's own hue, with what was tied to it in a grid under it                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| Messages                 | `inbox.css`                        | A sorting cabinet in the page's colour, one pigeonhole a conversation: an unread one is a sealed letter with a stamped count. An open one stands beside the cabinet on a wide window: theirs are slips at the start, yours folded letters at the end. A waiting request is a slip on a desk of its own. What a conversation is set to, passing a message on, a new poll or list and the saved replies open as dialogs                                                                                                                                                                                      |
| Group chats              | `inbox.css`                        | The same cabinet as the messages, and a page for the invite link                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| Create and analytics     | `create.css`                       | As planned: a slate. The clapperboard's face is where Page, Widget, a build or a persona is chosen (the sticks clap) and the prompt written; the made pages are the call sheet under it, numbered. /analytics puts its figures on the same board, the engagement rate largest                                                                                                                                                                                                                                                                                                                              |
| The studio's three rooms | `create.css`, `studio.css`         | /create/builds is a marquee with Submit on it over a wall of posters, the best one hung wide; /create/personas a casting board of numbered headshots, the new one filling in as it is written; /create/earnings a box office: what can be redeemed as the ticket, takings by month, the cash window, and the tiers as admission tickets                                                                                                                                                                                                                                                                    |
| The studio's back rooms  | `create.css`, `office.css`         | /create/builds/manage is a shelf of numbered takes with each action named; a build's insights are a strip board, one strip a day, and the same figures as a table; the submit form is a shooting script of four numbered scenes with Save held at the foot; /drafts is the shooting schedule by date, each post edited where it lies, time capsules as sealed cans                                                                                                                                                                                                                                         |
| Toolbox and its tools    | `tools.css`, `tool.css`            | As planned: a foam drawer, a tray a category and a cutout a tool. A pinned tool is lifted to the tray at the top and leaves its cutout bright. A tool's page is that tool out of its cutout, with the work on sheets under it and its neighbours at the foot                                                                                                                                                                                                                                                                                                                                               |
| Settings and the trash   | `settings.css`                     | As planned: a mixing desk. Each destination is a channel strip with its number, the three groups are its buses, and a switch says On or Off beside it. Appearance answers on a screen beside the controls, and the theme studio is a strip of named swatches with the page under them. The other sections are plain rows in modules, because people come to change one thing: nothing turns or slides to reach it                                                                                                                                                                                          |
| Study                    | `study.css`                        | Three looks at a card, not an examination hall. /study is shelves: a deck is as thick as its cards, the shelf line lets the edges compare, and what is due is one leaf as wide as the page that is the Review all link (without a deck of your own, the first public one is that leaf). /study/browse is a ranking whose figures are as large as what they say. /study/stats is the year as a wheel of 365 dots with its months, the streak in the middle, and the space of the page is the ring round it; two linked rings are retention. A deck, its editor, its test and the reviewer are still React's |
| Webrings                 | `rings.css`                        | A ring is a circle. In the directory each one is, with a bead for every member; a ring's own page seats the faces round one as wide as the page, the count large in the middle, and lists everyone in join order under it                                                                                                                                                                                                                                                                                                                                                                                  |
| Series                   | `series.css`                       | Numbered volumes. A series is a spine with its number of parts large on it, and on its own page that count stands beside the title while each part is numbered in the margin                                                                                                                                                                                                                                                                                                                                                                                                                               |
| Saved                    | `saves.css`                        | A box of files. The folders are the tabs standing up out of it, and what was kept is filed inside with its note under it. The wishlist is the same box                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| Feeds                    | `feeds.css`                        | A feed is a recipe: each is a block of what it gathers, its tags, words and people set large. Its own page leads with the recipe and pours out the posts; the kept searches and alerts are two more tabs                                                                                                                                                                                                                                                                                                                                                                                                   |
| Lists                    | `feeds.css`                        | The same blocks, led by the number of people in the list; a list's page is its faces over its timeline                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| Admin                    | `admin.css`                        | As planned: the control room. One desk for every page: the index of all of them beside the work (`.` searches it), filters and tabs in the address, sortable tables, queues acted on where they stand. Guide: `crates/ui/src/pages/admin/desk.rs`. References: Linear, Stripe, Height (ideas only)                                                                                                                                                                                                                                                                                                         |
| Connections              | `connections.css`                  | The board is the page: sixteen tiles as large as the window takes, and each group found a band across it. The form is the same four bands of four, and your own grids are little boards filled by how often they are solved                                                                                                                                                                                                                                                                                                                                                                                |

## Order

Home; then what a visitor meets first (Games & Apps, News, Communities, Store, Library, Explore, post, profile); then
what a member uses daily (Inbox, Notifications, Settings, Create, Predictions, Study); then the rest.
