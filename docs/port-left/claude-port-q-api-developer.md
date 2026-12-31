# Left by claude/port-q-api-developer

## Not ported: stays with Node

- `POST /api/v1/posts`, comments, likes, follows, `POST` bookmark: they queue jobs, send webhooks and notifications.
- `GET /api/v1/posts/$id` (a ranked poll's result is computed in TypeScript), its comments, `GET /api/v1/feeds/$id/posts`
  (`readFeedPage`), `communities/$slug/posts`, `modqueue`, `sanctions`, `leaderboards/$game`, `slice-it/*`,
  `me/characters`, `me/parties`, `me/scheduled`, `openapi.json`: not written.
- Webhook test send and redelivery: they call an address outside.

## Differences and what is unproven

- A date in a cursor or `since` in a form other than ISO 8601 is refused by Rust; `new Date()` takes more.
- An idempotent `204` replayed answers `204`; Node would likely fail to build that reply (not reproduced).
- The order of rows that tie in a list is by primary key; Node names no order there.
- Rows of two requests at the same moment were compared for no `/api/v1` write.
- No browser run; the pages that use these keys were not opened.
- `GET /api/v1/me/feeds/$id` reads at most 500 members, the number in `lib/lists/constants.ts` written again.
