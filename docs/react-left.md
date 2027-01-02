# What React still answers

Written by `node scripts/web-rs/react-left.mjs` (after `pnpm gen`). Do not edit the tables; change the script, whose
`PARTLY` list holds what a script cannot see. React goes when all are empty.

570 addresses in the router, 478 of them answered by Rust, 92 not.

## Rust's, but not for every request

| Address | Left to React |
| --- | --- |
| /elections/*, /library, /library/:slug, /study/:deckId/edit, … | Cases written in docs/web-rs.md, “What React still draws” |
| every page | `WEB_RS_MEMBERS=0` and `WEB_RS=0`, the switches back. They go with React, area by area |
| a page that `asks` | An answer that is not what the page expects (`Answers::said` gives None) |
| a game | A member Node does not name in time (`Site::game`) |
| a game for members (`members` in its page.json) | A visitor, whom the React route sends to sign in |
| /v, /v/new, /v/:slug | `?react=1` (`reactQuery` in its page.json) |
| an address with nothing | Node still answers it, and Rust replaces its 404 page: when React goes, Rust must tell an unknown address itself |
| /admin/* | Anyone not an admin is sent away by React |
| /spaces/:id | A site admin (moderating a room) |
| /compete | A member who shut themselves out of money games, at `?tab=wagers` |
| /wager/:id | The same member |
| /rmexchange/trade/:id | A card the reader may not read (React says not found) |
| /news/:slug | A story written for the site, in a build without its island widgets |
| /personas/:id | A site admin who does not own the persona (moderation button) |
| /c/:slug, /thread/:rootId, /u/:userid/post/:postid | What is no post at all (`Post::can_draw`) |

## Pages not in Rust

| Under | Addresses |
| --- | --- |
| `/adaptive-intelligence` | `/adaptive-intelligence/fly` `/adaptive-intelligence/lab` |
| `/black-lives-matter` | `/black-lives-matter` |
| `/deadlock` | `/deadlock` `/deadlock/ask` `/deadlock/b/$slug` `/deadlock/editor` `/deadlock/my-builds` `/deadlock/player/$accountId` |
| `/design` | `/design` |
| `/discord` | `/discord` `/discord/lights-out` `/discord/rmhbox` |
| `/elections` | `/elections` |
| `/embed` | `/embed/post/$id` `/embed/replay/$id` |
| `/hearthworks` | `/hearthworks` |
| `/homes` | `/homes` `/homes/compare` `/homes/listing/$id` `/homes/manage` `/homes/rent-split` `/homes/submit` |
| `/mjify` | `/mjify` |
| `/rebar-rutabaga` | `/rebar-rutabaga` `/rebar-rutabaga/cellar` `/rebar-rutabaga/house` `/rebar-rutabaga/kitchen` `/rebar-rutabaga/menu` `/rebar-rutabaga/menu/$course` `/rebar-rutabaga/private-dining` `/rebar-rutabaga/reservations` `/rebar-rutabaga/rooms` `/rebar-rutabaga/visit` |
| `/ref` | `/ref/$code` |
| `/replays` | `/replays/$id` |
| `/rmh-cars` | `/rmh-cars` `/rmh-cars/$page` `/rmh-cars/drive` `/rmh-cars/models` `/rmh-cars/models/$model` `/rmh-cars/ride` |
| `/rmh-fashion` | `/rmh-fashion` `/rmh-fashion/appointments` `/rmh-fashion/atelier` `/rmh-fashion/collections` `/rmh-fashion/collections/$id` `/rmh-fashion/lookbook` `/rmh-fashion/maison` `/rmh-fashion/studio` |
| `/rmh-research` | `/rmh-research/read/$paperId` |
| `/rmhcode` | `/rmhcode` `/rmhcode/auth` |
| `/rmhladder` | `/rmhladder` `/rmhladder/$page` `/rmhladder/alerts` `/rmhladder/companies` `/rmhladder/health` `/rmhladder/insights` `/rmhladder/jobs` `/rmhladder/jobs/$jobId` `/rmhladder/offers` `/rmhladder/pipeline` `/rmhladder/referrals` `/rmhladder/resume` `/rmhladder/review` `/rmhladder/settings` |
| `/rmhtube` | `/rmhtube/$roomId` |
| `/rmhtype` | `/rmhtype/lessons/$lessonId` |
| `/sohumbum` | `/sohumbum` |
| `/sohumtracker` | `/sohumtracker` `/sohumtracker/$date` `/sohumtracker/month/$month` `/sohumtracker/week/$week` |
| `/tf2` | `/tf2/hud-editor/editor` |

## Files Node still writes

| Under | Addresses |
| --- | --- |
| `/.well-known` | `/.well-known/apple-app-site-association` `/.well-known/assetlinks.json` |
| `/ads.txt` | `/ads.txt` |
| `/blog` | `/blog/rss.xml` |
| `/builds` | `/builds/$slug/rss.xml` |
| `/c` | `/c/$slug/rss.xml` |
| `/games` | `/games/$gameId/updates/rss.xml` |
| `/handle` | `/handle` |
| `/news` | `/news/rss.xml` `/news/stories/$slug/rss.xml` |
| `/oauth` | `/oauth/ask` `/oauth/sign-in` |
| `/sitemap.xml` | `/sitemap.xml` |
| `/sitemaps` | `/sitemaps/$name` |
| `/tag` | `/tag/$tag/rss.xml` |
| `/u` | `/u/$handle/rss.xml` |
| `/vibe-frame` | `/vibe-frame` |
