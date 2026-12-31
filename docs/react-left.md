# What React still answers

Written by `node scripts/web-rs/react-left.mjs` (after `pnpm gen` and a fetch). Do not edit the tables; change the
script, whose `PARTLY` list holds what a script cannot see. React goes when both are empty.

607 addresses in the router, 327 of them drawn by Rust on this branch, 280 not.

## Rust's, but not for every request

| Address | Left to React | Writing it |
| --- | --- | --- |
| /login, /reset-password, /oauth/consent, /account/connect | WebAssembly off or a file lost (the `rmh-react` cookie): these cannot yet sign in with plain JavaScript, so React cannot go | nobody |
| /elections/*, /library, /library/:slug, /study/:deckId/edit, … | Cases written in docs/web-rs.md, “What React still draws” | their writers |
| every page | `WEB_RS_MEMBERS=0` and `WEB_RS=0`, the switches back | goes with React |
| a game | A member Node does not name in time (`Site::game`) | nobody |
| an address with nothing | Node still answers it, and Rust replaces its 404 page: when React goes, Rust must tell an unknown address itself | port-admin-b |
| /blog/:slug | A signed-in reader, `?p=`, a draft or a 404, a Log with glossary links, marked passages or public notes, an `article-end` ad build | port-admin-b |
| /admin/* | Anyone not an admin is sent away by React | port-admin-b |
| /spaces/:id | A site admin (moderating a room) | nobody |
| /compete | A member who shut themselves out of money games, at `?tab=wagers` | nobody |
| /wager/:id | The same member | nobody |
| /rmexchange/trade/:id | A card the reader may not read (React says not found) | nobody |
| /news/:slug | A story written for the site, in a build without its island widgets | nobody |
| /personas/:id | A site admin who does not own the persona (moderation button) | nobody |
| /c/:slug, /thread/:rootId, /u/:userid/post/:postid | What is no post at all (`Post::can_draw`) | nobody |

## Not in Rust on this branch

| Under | Writing it | Addresses |
| --- | --- | --- |
| `/altair` | nobody | `/altair/multiplayer` `/altair/multiplayer/$lobbyId` |
| `/deeplink` | nobody | `/deeplink` `/deeplink/atlas` `/deeplink/atlas/$region` `/deeplink/bibliography` `/deeplink/capabilities` `/deeplink/capabilities/$id` `/deeplink/charter` `/deeplink/co-scientist` `/deeplink/ethics` `/deeplink/glossary` `/deeplink/instrument` `/deeplink/methods` `/deeplink/open-problems` `/deeplink/overview` |
| `/discord` | nobody | `/discord` `/discord/lights-out` `/discord/rmhbox` |
| `/homes` | nobody | `/homes` `/homes/compare` `/homes/listing/$id` `/homes/manage` `/homes/rent-split` `/homes/submit` |
| `/join` | nobody | `/join` `/join/$code` |
| `/med` | nobody | `/med` `/med/$slug` `/med/ask` `/med/lists` `/med/lists/build` `/med/live` `/med/practice` `/med/stats` `/med/tracker` |
| `/rmexchange` | nobody | `/rmexchange/account` `/rmexchange/api` `/rmexchange/leaderboard` `/rmexchange/street` |
| `/rmh-capital` | nobody | `/rmh-capital` `/rmh-capital/businesses` `/rmh-capital/businesses/$id` `/rmh-capital/careers` `/rmh-capital/careers/apply/$track` `/rmh-capital/contact` `/rmh-capital/deals` `/rmh-capital/deals/$id` `/rmh-capital/firm` `/rmh-capital/history` `/rmh-capital/insights` `/rmh-capital/insights/$slug` `/rmh-capital/platform` `/rmh-capital/team` |
| `/rmh-datacenter` | nobody | `/rmh-datacenter` `/rmh-datacenter/contact` `/rmh-datacenter/cooling` `/rmh-datacenter/facilities` `/rmh-datacenter/facilities/$campus` `/rmh-datacenter/network` `/rmh-datacenter/platform` `/rmh-datacenter/power` `/rmh-datacenter/sla` `/rmh-datacenter/sustainability` `/rmh-datacenter/tour` |
| `/rmh-internal-affairs` | nobody | `/rmh-internal-affairs` `/rmh-internal-affairs/$page` |
| `/rmh-pmc` | nobody | `/rmh-pmc` `/rmh-pmc/capabilities` `/rmh-pmc/capabilities/$id` `/rmh-pmc/careers` `/rmh-pmc/command` `/rmh-pmc/contact` `/rmh-pmc/newsroom/$slug` `/rmh-pmc/operations` |
| `/rmhbox` | nobody | `/rmhbox/$lobbyId` `/rmhbox/minigames` `/rmhbox/minigames/$minigameId/history` `/rmhbox/players/$userId` |
| `/rmhladder` | nobody | `/rmhladder` `/rmhladder/$page` `/rmhladder/alerts` `/rmhladder/companies` `/rmhladder/health` `/rmhladder/insights` `/rmhladder/jobs` `/rmhladder/jobs/$jobId` `/rmhladder/offers` `/rmhladder/pipeline` `/rmhladder/referrals` `/rmhladder/resume` `/rmhladder/review` `/rmhladder/settings` |
| `/rmhmusic` | nobody | `/rmhmusic/credits` `/rmhmusic/daily` `/rmhmusic/friends` `/rmhmusic/history` `/rmhmusic/insights` `/rmhmusic/lesson/$lessonId` `/rmhmusic/practice` `/rmhmusic/r/$token` `/rmhmusic/songs` `/rmhmusic/songs/$songId` `/rmhmusic/songs/$songId/edit` `/rmhmusic/songs/import` `/rmhmusic/songs/new` `/rmhmusic/songs/transcribe` `/rmhmusic/sprint` `/rmhmusic/today` `/rmhmusic/tuner` |
| `/rmhtube` | nobody | `/rmhtube/$roomId` `/rmhtube/party/$roomId` |
| `/rmhtype` | nobody | `/rmhtype/$roomId` `/rmhtype/challenges` `/rmhtype/daily` `/rmhtype/lessons` `/rmhtype/lessons/$lessonId` `/rmhtype/multiplayer` `/rmhtype/progress` `/rmhtype/solo` `/rmhtype/texts` |
| `/sitemaps` | nobody | `/sitemaps/$name` |
| `/slice-it` | nobody | `/slice-it/edit/$songId` |
| `/.well-known` | shares | `/.well-known/apple-app-site-association` `/.well-known/assetlinks.json` |
| `/adaptive-intelligence` | claimed: research | `/adaptive-intelligence` `/adaptive-intelligence/careers` `/adaptive-intelligence/compute` `/adaptive-intelligence/contact` `/adaptive-intelligence/credits` `/adaptive-intelligence/emulator` `/adaptive-intelligence/ethics` `/adaptive-intelligence/fly` `/adaptive-intelligence/lab` `/adaptive-intelligence/ledger` `/adaptive-intelligence/method` `/adaptive-intelligence/models` `/adaptive-intelligence/models/$model` `/adaptive-intelligence/neuromorphic` `/adaptive-intelligence/open-problems` `/adaptive-intelligence/simulations` `/adaptive-intelligence/simulations/$simulation` |
| `/ads.txt` | shares | `/ads.txt` |
| `/black-lives-matter` | claimed: dunesday | `/black-lives-matter` |
| `/blog` | shares | `/blog/rss.xml` |
| `/builds` | shares | `/builds/$slug/rss.xml` |
| `/c` | shares | `/c/$slug/rss.xml` |
| `/controller` | port-circles | `/controller/$code` |
| `/csgo` | port-g-gl, port-q-tf2-a | `/csgo` |
| `/deadlock` | claimed: research | `/deadlock` `/deadlock/ask` `/deadlock/b/$slug` `/deadlock/builds` `/deadlock/editor` `/deadlock/heroes` `/deadlock/heroes/$heroId` `/deadlock/items` `/deadlock/leaderboard` `/deadlock/match/$matchId` `/deadlock/my-builds` `/deadlock/patches` `/deadlock/player/$accountId` `/deadlock/stack` |
| `/design` | claimed: dunesday | `/design` |
| `/dunesday` | port-g-casino | `/dunesday` |
| `/elections` | claimed: research | `/elections` |
| `/elections` | port-g-void | `/elections/$section` |
| `/embed` | claimed: dunesday | `/embed/post/$id` `/embed/replay/$id` |
| `/games` | port-g-slice-it | `/games/$gameId` `/games/$gameId/guides/$guideId` `/games/$gameId/guides/$guideId/history` `/games/hub/$gameId` `/games/hub/$gameId/t/$threadId` `/games/inventory` `/games/market/$gameId/$cardIndex` `/games/profile/$id` `/games/slice-it` `/games/store` `/games/store/$gameId` `/games/trades/new/$id` |
| `/games` | shares | `/games/$gameId/updates/rss.xml` |
| `/half-life-2` | port-g-gl, port-q-tf2-a | `/half-life-2` |
| `/handle` | shares | `/handle` |
| `/hearthworks` | port-g-med | `/hearthworks` |
| `/im` | port-circles | `/im/join` `/im/join/$code` |
| `/kaikaidebtcounter` | claimed: dunesday | `/kaikaidebtcounter` |
| `/mjify` | port-g-characters | `/mjify` |
| `/news` | shares | `/news/rss.xml` `/news/stories/$slug/rss.xml` |
| `/oauth` | shares | `/oauth/ask` `/oauth/sign-in` |
| `/offline` | claimed: dunesday | `/offline` |
| `/portal` | port-g-gl, port-q-tf2-a | `/portal` |
| `/rebar-rutabaga` | port-g-rebar | `/rebar-rutabaga` `/rebar-rutabaga/cellar` `/rebar-rutabaga/house` `/rebar-rutabaga/kitchen` `/rebar-rutabaga/menu` `/rebar-rutabaga/menu/$course` `/rebar-rutabaga/private-dining` `/rebar-rutabaga/reservations` `/rebar-rutabaga/rooms` `/rebar-rutabaga/visit` |
| `/ref` | claimed: dunesday | `/ref/$code` |
| `/replays` | claimed: dunesday | `/replays/$id` |
| `/rmh-cars` | port-g-rebar | `/rmh-cars` `/rmh-cars/$page` `/rmh-cars/drive` `/rmh-cars/models` `/rmh-cars/models/$model` `/rmh-cars/ride` |
| `/rmh-fashion` | port-g-rebar | `/rmh-fashion` `/rmh-fashion/appointments` `/rmh-fashion/atelier` `/rmh-fashion/collections` `/rmh-fashion/collections/$id` `/rmh-fashion/lookbook` `/rmh-fashion/maison` `/rmh-fashion/studio` |
| `/rmh-research` | port-tools | `/rmh-research` |
| `/rmh-research` | claimed: research | `/rmh-research/authors` `/rmh-research/authors/$authorId` `/rmh-research/authors/$authorId/works` `/rmh-research/fields` `/rmh-research/fields/$fieldId` `/rmh-research/library` `/rmh-research/paper/$paperId` `/rmh-research/paper/doi/$` `/rmh-research/psychology` `/rmh-research/r-index` `/rmh-research/read` `/rmh-research/read/$paperId` `/rmh-research/reports` `/rmh-research/reports/feature-leak` `/rmh-research/reports/optimization` `/rmh-research/search` `/rmh-research/sources` `/rmh-research/topics` |
| `/rmhcode` | claimed: dunesday | `/rmhcode` `/rmhcode/auth` |
| `/rmhstudy` | claimed: reader | `/rmhstudy/$roomId` |
| `/rmhstudy` | port-g-rebar | `/rmhstudy/history` `/rmhstudy/planner` |
| `/sitemap.xml` | shares | `/sitemap.xml` |
| `/slice-it` | port-g-slice-it | `/slice-it/artist/$key` `/slice-it/player/$handle` |
| `/sohumbum` | claimed: dunesday | `/sohumbum` |
| `/sohumtracker` | claimed: dunesday | `/sohumtracker` `/sohumtracker/$date` `/sohumtracker/month/$month` `/sohumtracker/week/$week` |
| `/strategies` | claimed: dunesday | `/strategies` `/strategies/incidents` `/strategies/profile` `/strategies/profile/reputation` `/strategies/profile/settings` `/strategies/profile/xp` `/strategies/puzzles` `/strategies/puzzles/$mode` `/strategies/puzzles/archive` `/strategies/puzzles/leaderboard` `/strategies/safehouse` `/strategies/safehouse/drops` `/strategies/safehouse/recruit` `/strategies/sahur` |
| `/tag` | shares | `/tag/$tag/rss.xml` |
| `/tf2` | claimed: tf2-hud, tf2-c | `/tf2/hud-editor/editor` `/tf2/hud-editor/h/$slug` `/tf2/hud-editor/mine` `/tf2/hud-editor/s/$token` `/tf2/loadout/l/$slug` `/tf2/loadout/mine` `/tf2/play` `/tf2/workshop` |
| `/u` | shares | `/u/$handle/rss.xml` |
| `/v` | claimed: dunesday | `/v/$slug` `/v/new` |
| `/vibe-frame` | shares | `/vibe-frame` |
