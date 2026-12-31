# Left after `claude/port-g-altair`: Altair and the economy endpoints

## Altair, not proven

- Victory and boss fights: not played in a browser.
- Co-op drop-in and revive: not tried with two players.
- A real phone: not tried.
- Safari: not tried.
- Firefox: not run again after the last merge of the main line.
- `pnpm check:consistency --base main`: not run.
- `pnpm typecheck` stops at `lib/__tests__/gen-route-tree.test.ts`, line 64 (the About route's type reads as `any`).

## Economy, left to Node

- `GET /api/news/article/$slug`: the main line gave it stories, previews and a glossary, so the older copy here is gone.
- Tips, coin gifts and bets; gifting a membership and a drawn partner's gift.
- Buying in the shop and on the market, listing on the market and making a product.
- Making, accepting and reporting a wager; the list of wagers while a challenge has run out.
- The list of prediction markets (reading it settles those that are due).
- The exchange's draw.

## Economy, not proven

- The guard of a member's own stake limit (`STAKE_LIMIT_REACHED`) has no comparison with Node.
- The fallback to Node for an expired wager has no comparison.
- `valid::text` and its kin count UTF-16 units where Zod 4.6.7 counts code points: `min(2)` takes a single emoji that
  Node refuses.
