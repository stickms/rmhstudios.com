# Left by claude/port-q-api-developer-rest

## RMexcHange (`endpoints/exchange.rs`)

- Carried over from Node: a banned member's session can still place and cancel orders through `/api/v1/exchange`.
- `RMX_URL` and `RMX_INTERNAL_SECRET` must be in `rmh-web`'s environment, as in Node's. Without them every route
  answers 503.
- The comparison is against a stand-in (`testing/integration/rust-api/exchange.ts`), not against rmx-server.
- The share preview goes on to Node, after counting the request, for a fill's time that is not an ISO date or a number,
  and for a figure past eighteen digits.
- Two orders at once were compared without an `Idempotency-Key`; with one, the key is claimed by the same code as elsewhere.
