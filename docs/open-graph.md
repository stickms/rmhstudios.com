# Open Graph cards & link previews

How a link to rmhstudios.com looks when it is pasted somewhere else: what the image is, where it comes from, and how to
add one for a new kind of page.

The short version: **every card is in the site's present look, and every card says something about the specific page it
points at.**

---

## 0. The rule: every page has its own title, description and picture

A page's link preview is part of the page ([`design.md`](../design.md) §7). No two pages share a title, a description or
a picture, and none shows the site's own except the home page:

1. **Through `buildMeta`.** `head()` calls `buildMeta`, or a helper built on it (`definePage`, `gameRouteHead`,
   `appRouteHead`, `appHubHead`). It never writes `og:*` or `twitter:*` tags by hand: `buildMeta` owns the absolute
   image URL, its declared size and the matching `twitter:card`.
2. **The picture is the page's.** With no `image`, `buildMeta` gives the page a card drawn from its own title,
   description and first large picture (section 4). A page with content or figures worth drawing names a card made for
   it, `image: ogCardPath(kind, id)`. No page points at a card another page uses.
3. **The words are the page's.** The title is its name and the description says what is on it, in 30 to 200 characters.
   The site tagline is the home page's alone.
4. **Private pages too.** A page the sitemap leaves out (`EXCLUDED_ROUTES`) still unfurls if a signed-out visitor can
   open it, so it gives `noindexHead` a description. `components/seo/page-preview.ts` fills in the tags of any page
   whose head gave none, from its title and description.

A page drawn by Rust says the same through `Head` (`web-rs/crates/ui/src/pages/page.rs`): title, description, path and,
where it has one, its own `image`. `rmh-web` writes the tags `buildMeta` writes, and with no `image` it names the card
of section 4 (`Bridge::card`). That card is drawn from the React version of the page, so the two keep one title and
description.

What holds it:

- `testing/integration/page-previews.test.ts` (CI's integration job) opens every page in the sitemap and every fixed
  page outside it on the built server, and fails on a shared or missing title, description or picture, a description of
  an odd length, or a card that does not draw. It needs no list, so a new page is covered by existing. Pages written by
  members (posts, profiles, builds, decks) are held to their own picture only.
- `lib/__tests__/og-page-coverage.test.ts` reads the sources: no hand-written tags, no borrowed cards. It has no
  backlog.

To see a card before shipping it, open `/api/og/page/<path with ~ for />` on a dev server.

---

## 1. The design

A card is 1200×630 (1080×1920 for a story), and it is the site's Day edition ([`design.md`](../design.md) section 2):
the marks every page carries ([the kit](design/kit.md)) on a single picture.

| Part          | On the card                                                                                                                                                                                                                                            |
| ------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| The field     | The warm page (`--site-bg`) under one low accent light from the top.                                                                                                                                                                                   |
| The brand row | On the field: the favicon (`brandMark`), "RMH Studios" at 600, and the kind of page in the mono face after an ember.                                                                                                                                   |
| The panel     | One `--site-surface` sheet at the 28px pool radius with the site's soft depth.                                                                                                                                                                         |
| The title     | PP Neue Montreal 600 at -0.025em, as large as fits and at least 1.6 times the supporting line, which is 400 in `--site-text-muted`. Both end in an ellipsis past their room.                                                                           |
| The picture   | When the page has one (a post's attachments, a game's key art, a section's `art`, or a section's `gallery`: four catalog cards picked at random per render): it runs to the panel's end, 8px in, at the 20px radius that keeps the corners concentric. |
| The planet    | A panel with no picture has the dark planet coming in from the same end, with three drops on its limb, one of them the ember. Words never cross them.                                                                                                  |
| The footer    | On the field: stat pills, at most one filled with the accent, and the address in DM Mono.                                                                                                                                                              |

The palette is **the Day `:root` block, restated by hand** in `lib/og/shared.server.ts`, because a card is drawn outside
any page and has no CSS custom properties to read. `lib/og/__tests__/frame.test.ts` holds it equal to
`app/globals/tokens-themes.css`.

Geometry goes through `SCALE = 2`. A card is displayed at roughly half its rendered size in every unfurl that matters
(Discord ~500px, Twitter ~600px, iMessage ~340px), so the 28px radius is drawn at 56px in order to _arrive_ at 28. The
faces are the site's own files, copied into `public/fonts/og/`; 600 is drawn from the 500 file, as on the site.

References (SR1), for ideas and measurements only: Cardenden Boy (a rounded, soft-shadowed sheet on a quiet pale ground,
small data in the corners), MTX Finance (a dotted planet that runs off the edge) and Unfable Studio (pills, one filled,
under a large light headline). The planet itself was the navigation's until 2026-12-30, drawn as a still vector: the
same dark water, lights, limb and necks, with the ember as the drop that is chosen.

### Changing the design

Link-preview services cache an image by its URL, often for weeks. Every card URL therefore carries the design's version,
`?v=${OG_CARD_VERSION}` (`lib/og/static-card-index.ts`, added by `ogCardPath` and `staticCardImage`). When the look of
the cards changes, bump it so every page's `og:image` becomes a new URL, and run `pnpm og:cards` to redraw the one
pre-rendered file, `public/images/og/default.png`.

The elections card (`lib/og/elections-card.server.tsx`) keeps the elections app's own look, as the full-screen apps do
on the site (L8). So do the RMH Med Schools cards (`lib/og/med-card.server.tsx`: the school card and the `med` and
`med-live` section cards): the app's cream paper and painterly wash, DM Sans (`public/fonts/og/DMSans-*.ttf`), paper
tiles and the status colours, with the palette restated from `features/medschools/ui/medschools/palette.css` and held
equal by `lib/og/__tests__/med-school-card.test.ts`. A family drawn in its own design carries its own version
(`MED_CARD_VERSION`, through `cardVersionFor` in `lib/og/static-card-index.ts`), so redrawing it moves only its URLs.
RMH Deeplink's card is `lib/og/deeplink-card.server.tsx` (`DEEPLINK_CARD_VERSION`). Every Adaptive Intelligence page has
its own card in the microsite's keynote look (`lib/og/ai-card.server.tsx`, `AI_CARD_VERSION`, Inter from
`public/fonts/og/Inter-*.ttf`): the page's ground, the swirl mark, the hero line with its grey turn and the page's
photograph or plate, one `STATIC_CARDS` entry per page under `/adaptive-intelligence` (each model and study included,
named by its `$param` route), held to the page registry and the palette by `lib/og/__tests__/ai-card.test.ts`. RMH
Deadlock's cards are `lib/og/deadlock-card.server.tsx` (`DEADLOCK_CARD_VERSION`), in the tracker's look: the patina
night, the RMHLOCK wordmark in VALVE Oracle and every figure in VALVE Pulp (`public/fonts/og/ValveOracle-600.ttf`,
`ValvePulp-700.ttf`), a hero's collage behind the words and the hero's card cut to the game's card frame in brass. The
`deadlock` section card is drawn from the live stack (the leader the stack page leads with, today then the week, and the
stack's figures; the static copy when nobody has played this week), and the player and match pages have their own cards.
The palette is held equal to `features/deadlock/ui/deadlock.css` by `lib/og/__tests__/deadlock-card.test.ts`. RMH
Research's paper, researcher and field cards are `lib/og/research-card.server.tsx` (`RESEARCH_CARD_VERSION`), in the
paper's look and Literata, held to `components/rmh-research/paper/paper.css` by
`lib/og/__tests__/research-card.test.ts`. RMH Calculator's card is in the shared frame with a version of its own
(`CALC_CARD_VERSION`).

---

## 2. The modules

| File                                                 | What it is                                                                                                                                                                                                                                                                                                                                                                                                                  |
| ---------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `lib/og/card.server.ts`                              | **The one way to draw a card**, `renderCard(node, { width, height, fonts })`, on Takumi (`lib/og/__tests__/card.test.ts` fails a second import of the renderer). Sets `box-sizing: border-box` on every element, because the cards are written for it, draws emoji as pictures (`fallback-glyphs.server.ts`: Twemoji, fetched once and cached for a week), and fetches nothing else. A script its faces lack draws as boxes |
| `lib/og/fonts.server.ts`                             | Reads the cards' faces from `public/fonts/og/` (no network): PP Neue Montreal and DM Mono for the shared frame, Geist and the apps' own. Also used by `lib/discord-activity-image.tsx` and `scripts/gen-pwa-icons.tsx`. Rebuild with `python3 scripts/gen-og-fonts.py`                                                                                                                                                      |
| `lib/og/shared.server.ts`                            | The shared frame's faces (via `fonts.server.ts`), the avatar fetcher, `cardText`/`truncate`, the palette and `SCALE`                                                                                                                                                                                                                                                                                                        |
| `lib/og/media.server.ts`                             | **Pictures.** Resolves a stored object / `public/` path / remote URL to bytes, then re-encodes to the exact box the card draws                                                                                                                                                                                                                                                                                              |
| `lib/og/render.server.ts`                            | `dedupeOgRender`: callers asking for one card at once share its render, and every render waits its turn at the process's CPU gate                                                                                                                                                                                                                                                                                           |
| `lib/og/rate-limit.server.ts`                        | `OG_RATE_LIMIT`, one limit shared by nearly every card route (`elections`, `music`, `wiki` and `research` name `read` themselves)                                                                                                                                                                                                                                                                                           |
| `lib/og/collage.ts`                                  | The 1–4 photo grid, as geometry. Client-safe, so the "every tile is inside the box" rule is testable                                                                                                                                                                                                                                                                                                                        |
| `lib/og/post-visibility.ts`                          | **The one rule** deciding whether a post's card, description and title may show the post. Client-safe                                                                                                                                                                                                                                                                                                                       |
| `lib/og/chrome.server.tsx`                           | The design system: `brandMark` (the favicon), `cardFrame`, `paneBox` and `pane`, `meta`, `inset`, `statChips`, `avatarDisc`, `framedImage`, `mediaTag`, `verifiedBadge`, `kicker`, `fitText`, `linesOf`, `frameMetrics`                                                                                                                                                                                                     |
| `lib/og/page-card.server.tsx`                        | **The generic card.** Kicker + title + subtitle + byline + stats + optional `art`, landscape or story. Most cards are this                                                                                                                                                                                                                                                                                                  |
| `lib/og/post-image.server.tsx`                       | The post card — author, text, **the attached pictures**, poll, quote, engagement                                                                                                                                                                                                                                                                                                                                            |
| `lib/og/post-story.server.tsx`                       | The 1080×1920 post card for stories                                                                                                                                                                                                                                                                                                                                                                                         |
| `lib/og/profile-image.server.tsx`                    | The profile card — avatar, name, bio, followers/posts                                                                                                                                                                                                                                                                                                                                                                       |
| `lib/og/profile-card.server.tsx`                     | Not a link preview: the profile card a member downloads, with a QR code (`/api/profile/$id/card`)                                                                                                                                                                                                                                                                                                                           |
| `lib/og/stat-card.server.tsx`                        | Shared moments; a thin mapping onto the generic card                                                                                                                                                                                                                                                                                                                                                                        |
| `lib/og/static-card-index.ts`                        | Path to card, and every card family's version. In the browser's bundle, so it holds no copy                                                                                                                                                                                                                                                                                                                                 |
| `lib/og/page-facts.server.ts`, `lib/og/page-copy.ts` | The page card's title, description and picture, read off the page                                                                                                                                                                                                                                                                                                                                                           |
| `lib/og/static-cards.ts`                             | **Data**: the cards written for the sections' front pages. Client-safe                                                                                                                                                                                                                                                                                                                                                      |
| `scripts/gen-og-cards.tsx`                           | Renders the home page's card, `public/images/og/default.png` (`pnpm og:cards`)                                                                                                                                                                                                                                                                                                                                              |
| `lib/seo.ts`                                         | `buildMeta`, `buildCanonical`, `ogCardPath`, `absoluteUrl`, and the section-card lookup                                                                                                                                                                                                                                                                                                                                     |

### Card routes

Dynamic cards are `GET /api/og/<kind>/<id>`, registered endpoints in `lib/og/api/`, all `auth: 'none'`, all returning
`image/png` with a long `Cache-Control`:

`page` (any page, from itself: section 4) · `post` · `post/$id/story` · `profile` · `replay` · `moment` · `game` · `app`
· `blog` · `job` · `section` · `build` · `story` · `album` · `music` (a shared RMH Music result: ten minutes, not
immutable, and a 404 once the link is stopped, expired or hidden, so stopping a link takes its card down; every answer
is `X-Robots-Tag: noindex`, so a capability link's card never lands in image search) · `med-school` (an RMH Med Schools
page, in the app's design: the school's crest or initials, name, degree and place, the newest entering class's MCAT and
GPA exactly as the Facts tab prints them, the reported interview invites only when the k floor lets the public page show
them, and the newest public event the index row shows; absent facts are left out; a 404 for an unknown or inactive slug)
· `rmexchange-trade` (a shared RMexcHange trade, `lib/og/trade-card.server.ts`: the generic page card with the trade's
mini chart drawn as SVG art in the gain or loss colour; read as nobody, so a 404 unless the post is public, live and
carries no content warning; ten minutes, not immutable, so deleting the post takes the card down) · `world` (an invite
to a hosted world: its name, whose it is, its places and the art of its game from `lib/worlds/games.ts`; a 404 for a
code that no world has, counted as a lookup of one; ten minutes) · `deadlock-player` (an RMH Deadlock player page, in
the tracker's design: the name, rank, all-time matchmade win rate, KDA, souls a minute and games, the last ten results
and the most played hero; a 404 for an id that is not an account or an account the upstream does not know) ·
`deadlock-match` (an RMH Deadlock match page: the winning side, mode and length, whether the stack took it, and both
sides' players by souls) · `research/<kind>/<id>` (`lib/rmh-research/api/`, named by `lib/rmh-research/og.ts`)

Three take no id and are not in `ogCardPath`: `elections`, `sohumtracker` (the page and any period of it) and `wiki`
(`?page=Title`, for the pages of the wiki, which points its own `og:image` here).

Reference the rest through **`ogCardPath(kind, id)`** rather than by writing the path — that keeps the set of pages with
a real card greppable, and stops a route pointing at an endpoint that no longer exists.

---

## 2b. Pictures on a card

A card that says "2 photos" where the photos go is describing the page instead of showing it, and for a social post —
where the picture very often _is_ the post — that is the single most wrong thing an unfurl can do. Cards draw the real
image now. Three things make that safe:

1. **One resolver, three sources.** `readImageSource` takes any reference the site produces. A feed image
   (`/api/feed/image/x.png` **or** its `cdn.rmhstudios.com/rmharks/x.png` form) and an uploaded avatar are read out of
   object storage with `getObject` — no HTTP, because the process rendering the card is the process that serves those
   bytes. A `public/`-relative path (game and app key art) is read off disk, from `public/` or `.output/public`.
   Anything else is a user-supplied URL and goes through `safeFetch` with a byte cap on top of its timeout.
2. **Always re-encoded, never passed through.** Every picture goes through sharp and comes back at exactly the pixel box
   it will be drawn in — cropped with the attention strategy, EXIF-rotated, flattened onto card white, JPEG (PNG when
   alpha has to survive, i.e. avatars). Handing the renderer a 2048px source for a 200px tile would base64 the whole
   thing and decode it at full size before scaling it back down, per image, per render. Cropping first also means the
   layout can trust the size it asked for instead of relying on `objectFit`.
3. **The grid is geometry, not a guess.** `collageTiles` in `lib/og/collage.ts` returns the boxes: one fills, two split,
   three is tall-plus-stacked, four is 2×2. It is client-safe so `lib/__tests__/og-cards.test.ts` can assert the one
   thing the renderer will not — that every tile is inside the box — and tiles are laid out from both edges so integer
   rounding widens the gutter rather than overhanging the pane.

A post that is only a picture or a GIF has nothing for the left column to say but who posted it, so the picture takes
the wider share (`MEDIA_ONLY_SHARE`), the author stacks above the name, and the column ends in "Shared a photo" (or
"Shared 3 photos", "Shared a GIF") instead of a "view this post" placeholder. A quote-repost keeps its quote under the
text beside the picture: the quoted post is usually the point. The post card carries its own `?v=`
(`POST_CARD_VERSION`), so redrawing it moves only post URLs.

The count is still drawn when the pictures can't be: an attachment that has been swept from storage re-lays the grid for
the survivors, and a post whose images all fail falls back to the "2 photos" line it used to show unconditionally.

## 3. Nothing clips

Text that overflows its box paints straight over the rows around it. Size type with **`fitText`** against
**`frameMetrics`**, and cap the input length as well: the estimate protects the layout, the cap protects the estimate.
Emoji in user text are drawn as pictures, but label figures with words ("replies", not "💬").

---

## 4. How a page gets its card

In order of preference:

1. **A dynamic card**, when the page has content, figures or art worth showing: `image: ogCardPath('game', id)`. This is
   now the answer for anything with a picture _of its own_ too — pass the picture to the card as `art` (or, for a post,
   as its attachments) rather than pointing `og:image` at it. A rendered card declares its dimensions, says which site
   it came from, and exists even for the entries that have no art; a raw asset does none of those. The apps were the
   last catalog entries pointing `og:image` straight at a screenshot, and the several with no `imagePath` unfurled
   indistinguishably from each other as a result. The one exception is a catalog app with a link-preview image **drawn
   for the unfurl** at 1200×630 by its art pipeline (RMH Music's manuscript page,
   `scripts/game-art/rmhmusic.mjs --only og`): it declares `ogImagePath` (and `ogImageAlt`) in its catalog entry,
   `appRouteHead` points `og:image` at that file with the same declared 1200×630 and large Twitter card, and
   `/api/og/app/<id>` 302s to it so the old card URL shows the same picture. Such a file lives in `public/images/og/`
   (outside the image-variants manifest), is a PNG under ~400 KB, and `og-cards.test.ts` checks its size.
2. **A raw picture**, when the page has one that is its own: a blog post's cover, a news article's photo, a community's
   icon. Pass it as `image` and `imageSize: null`, since it is not 1200×630.
3. **A section card**, on a section's front page: an entry in `lib/og/static-cards.ts` whose `path` is exactly the
   page's. Section cards are **rendered on request** by `/api/og/section/$file`, with the figures read live
   (`lib/og/catalog-stats.ts`, `lib/og/live-stats.server.ts`): "25 to play" is the catalog's number, not the one that
   was true when a PNG was last committed. A section that belongs to one thing with key art may name it (`art`).
4. **The page card**, for every other page, with nothing to write. `cardImageForPath` (`lib/og/static-card-index.ts`)
   gives `/games/store/altair` the image `/api/og/page/games~store~altair`, and that route
   (`lib/og/api/og.page.$path.server.ts`) renders the page inside the server as a signed-out visitor gets it
   (`lib/og/page-facts.server.ts`) and draws what it finds:
   - the `<title>` without the site's name, with the app or part it names as the line above (`lib/og/page-copy.ts`);
   - the description, cut at a sentence;
   - the catalog's key art for a game's or app's pages, otherwise the first large picture the page preloads or shows
     that is a file of ours. Marks, crests, avatars, small sizes, uploads and other sites' pictures are passed over.

   `/deeplink`, `/deadlock`, `/med` and `/rmh-research` pages are drawn in those apps' own card designs. Nothing in the
   URL becomes text, only an address to look up, so the route can't put words on our image host. A page that redirects,
   needs a session or fails to render answers with its section's card, and a shared cache keeps a drawn card for a day.

5. **The site's card**, `/images/og/default.png`: the **home page's**, and what a card that fails to render falls back
   to. It is the one card that is still a committed file, because `__root.tsx` advertises it.

`buildMeta` also guarantees three things no route has to remember:

- `og:image` is **absolute** (a relative one is ignored by crawlers);
- `og:image:width`/`height` are declared, so consumers pick the large-image layout immediately instead of reflowing when
  the fetch lands;
- `twitter:card` follows the **image size**, not the route — a `summary_large_image` pointing at a 400px avatar renders
  as a blurry crop.

### Adding a section card

Add an entry to `STATIC_CARDS`, and its row to `lib/og/static-card-index.ts`. No route changes and no PNG. The copy is
held to a size an unfurl can show (`og-cards.test.ts`: eyebrow ≤ 28, title ≤ 48, subtitle ≤ 100 characters), a card's
copy cannot contradict another card on the same `file`, and the title carries no numbers — a count is a figure, and
figures come from `catalogStatsFor` / `liveStatsFor`. Only `default` is a file; the test still fails if _that_ is
missing, which is the bug (`default.png` referenced for months while `public/images/og/` did not exist) that once made
every uncustomised share broken. `pnpm og:cards` re-renders it, with the catalog's current counts.

### Titles and descriptions

The title is **the page's name**, not a tagline: `TF2 Workshop | RMH Studios`, not
`TF2 Workshop — community HUDs and loadouts | RMH Studios`. A game is `${title} | RMH Studios` (`lib/seo-catalog.ts`);
the description is where the one idea about it goes. Descriptions are one short, literal sentence — about 100
characters, because that is what an unfurl shows before it truncates — with no marketing filler ("A relaxing…", "Party
game madness!") and no second sentence that restates the first.

### Adding a dynamic card

1. Add `lib/og/api/og.<kind>.$id.server.ts`: `apiRoute` with
   `defineHandler({ auth: 'none', rateLimit: OG_RATE_LIMIT })`. Run `pnpm api:routes`.
2. Build a `PageCardData` and call `renderPageCard` — reach for a bespoke renderer only when the layout genuinely isn't
   kicker/title/subtitle/stats.
3. Add the kind to `ogCardPath`'s union in `lib/seo.ts`.
4. Point the page's `head()` at it via `ogCardPath`, and the `image` of its Rust page's `Head` at the same address.

**Cache keys must contain everything drawn.** Most callers use an id plus an `updatedAt`; the post and profile cards
bucket their engagement counts so ordinary churn doesn't re-render a card whose visible figure hasn't changed.

---

## 5. Privacy

Card routes are public and uncredentialed, so they apply the page's own visibility rules and then some:

- **Posts**: the text, the poll and **the attached pictures** are rendered only for posts that are public, free, not
  deleted **and not marked sensitive** — an unfurl is exactly the surface a content warning exists to gate. Everything
  else gets the card with the author and the counts but no content. That is one function, `postCardShowsContent`, and
  not a condition re-typed per caller: the landscape card, the story card and the post page's own `head()` all ask it,
  which is what makes "the images are hidden under the same rule as the text" true rather than aspirational. (The page
  `head()` was the one that had drifted — it hid a _paid_ post's body from `og:description` but quoted a _sensitive_ one
  verbatim, two tags below the card image that was hiding it.) A quoted post is a different post with a different
  audience, so it is asked separately: quoting something does not republish it.
- **Replays**: non-public replays 404 rather than rendering.
- **Moments**: deleting the moment 404s its card.
- **Jobs**: the route goes through `getJobDetail`, so an expired, unverified or non-early-career posting 404s here
  exactly as it does on the page.

---

## 6. oEmbed

`/api/embed/oembed` is the oEmbed _provider_ for posts. Its payload carries `thumbnail_url` pointing at the post's own
card, so a consumer that will not run our iframe still gets a picture.

`/api/oembed` is the opposite direction — it scrapes _other_ sites' OG tags for link previews inside posts, and has
nothing to do with this system.
