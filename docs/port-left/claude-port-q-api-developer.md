- `/api/ai/*`, `/api/assistant`, `/api/wiki/assist` stay Node's: they call the AI service or stream, and claude/port-a-files has not landed.
- `GET /api/translate` and `POST /api/translate/suggest` stay Node's: they read every language's whole catalog, which the build does not give Rust.
- `POST /api/handles/impersonation` stays Node's: a new report notifies the admins (claude/port-a-notify has not landed).
- `GET /api/handles/impersonation` goes on to Node, after counting the request, when an account's profile links are still to be copied from its profile; no case covers it.
- `POST /api/rmhcode/auth/initiate` names the token with the day as an English server in UTC writes it; a Node with another `TZ` or locale would write another.
- Fault carried over: two tables booked at the same moment at Rebar & Rutabaga can pass the seating's 22 covers.
- Fault carried over: `POST /api/rmhcode/auth/validate` accepts a banned member's token, which `validateRmhCodeToken` refuses.
- `POST /api/handles/change` and `POST /api/services/rebar-reservations` stay Node's: not compared in full, so no Rust for them is committed (rebar's needs a 500 for a double booking, as Node answers).
- Fault in Node: booking a table one already holds answers 500, not the 409 `already-booked` that the code means.
- `GET /api/handles/change`, `/history`, `/impersonation`: the comparison stopped at timestamps made anew by the cases (since fixed); not run again.
- `/api/v1/exchange/*` (all 15 routes) stays with Node: 14 forward to the exchange engine, and `stream-token` needs the exchange's own wrapper (key or session) and `RMX_INTERNAL_SECRET`.
- `/api/rmexchange/share/preview` stays with Node: it prices the card from the exchange engine.
- `web-rs/crates/api/src/ledger.rs` is a copy, byte for byte, of the one on `claude/port-g-altair`, for the datacenter's purchase; a later change to either is a change to both.
- A second compute pack of one kind within a minute is answered with what is held and no second pack (as Node does; listed, not mended).
- Writes left to Node for want of notifications: `POST /api/v1/events`, `PATCH /events/$id`, its `cancel`, `rsvp` and `updates`; `communities/$slug/sanctions` (+`$id`) and `modqueue/$itemId`; a tournament match's `claim` and `claim/confirm`.
- Writes left to Node for want of webhooks or jobs: `PUT /me/shelves/$slug` (`reading.finished`), `POST /me/scheduled`, `PATCH /me/scheduled/$id` (community gate, AutoMod, media) and its `publish`.
- Writes left to Node for want of R2 or the deck editor: `DELETE /me/decks/$id`, every card write under `/me/decks/$id/cards`, and a card's `review`.
- A list's members: a handle ending in a backslash is a 500 in Node (its `ilike`) and is skipped in Rust.
- Ladder dates: Rust refuses the odd time forms `new Date` reads (`T1:2`, a time with no colon); ISO forms are alike.
- The writes' own 30-a-minute budgets are counted in each process, so a member has one in Node and one in Rust while both run.
- rideshare: POST /api/rideshare/rides, /rides/$id and /rides/$id/messages stay Node's: they send notifications, which the crate cannot yet.
- rideshare: GET directions, geocode and reverse stay Node's: they call OSRM and Nominatim.
- rideshare (as Node): a location heartbeat that races the trip's end can leave the point stored after Node cleared it; sync shows it to nobody outside that trip.
- rideshare (as Node): two saves of a place at once can pass the limit of 12, as the count is not locked.
- rideshare (as Node): rating tells a member who is no party whether a ride is completed (409 before 403), and fails with 500 when the driver has no driver row.
- rideshare: NEVER COMPARED with Node. The Rust endpoints and testing/integration/rust-api/rideshare.ts only build (clippy clean); run `machine.sh api rideshare` before shipping, or set WEB_RS_API_OFF for them.
- rideshare: at once requests (rating, location, saved places) are unproven, and scripts/web-rs/__tests__/rust-api.test.ts has not been run since its new test.
# Left by claude/port-q-api-developer

## Not ported: stays with Node

- `POST /api/v1/posts`, comments, likes, follows, `POST` bookmark: they queue jobs, send webhooks and notifications.
- `GET /api/v1/posts/$id` (a ranked poll's result is computed in TypeScript), its comments, `GET /api/v1/feeds/$id/posts`
  (`readFeedPage`), `leaderboards/$game` (the game adapters), `slice-it/*`, `me/parties`: not written.
- `GET /api/v1/me/scheduled` and `$id`: the list publishes what is due before it reads, and `held` runs a community's
  AutoMod matcher. `GET /api/v1/me/characters`: the sheets are read by TypeScript.
- Webhook test send and redelivery: they call an address outside.

## Differences and what is unproven

- A date in a cursor or `since` in a form other than ISO 8601 is refused by Rust; `new Date()` takes more.
- An idempotent `204` replayed answers `204`; Node would likely fail to build that reply (not reproduced).
- The order of rows that tie in a list is by primary key; Node names no order there.
- Rows of two requests at the same moment were compared for no `/api/v1` write.
- No browser run; the pages that use these keys were not opened.
- `GET /api/v1/me/feeds/$id` reads at most 500 members, the number in `lib/lists/constants.ts` written again.
- `testing/integration/rust-api-developer.test.ts` was not rerun after the console, webhook, search and later reads.
- The developer domain's seed failed in `developer-writes.ts` (another writer's, unfinished: lowercase `HomeListingType`
  values, `library_document` without `pdfKey`), so no case of the domain runs until it is mended.
- Writes compared with Node: every case of them passed but the notification bodies after the list of 101 ids, which failed and was mended (an over-long array ends Zod's branch); those bodies are not compared again.
