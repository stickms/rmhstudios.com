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
