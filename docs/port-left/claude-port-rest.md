# Left over on claude/port-rest

- Node answers for now, since Rust said something else: `GET /api/news/article/$slug` (written stories and the admin
  preview are not in Rust), `GET /api/library/front` (hidden books for an admin), `POST /api/follows/remove` (counts
  differ), `POST /api/webrings/$slug/membership` (Rust keeps unknown showcase keys), `GET /api/feeds/$id` (a keyword
  alert needs Node's matcher), `GET /api/awards` (no `Vary: Cookie`).
- `POST /api/communities/$slug/join`: one comparison of a refused request flips between runs (Node or Rust answers 500).
- `POST /api/stamps/$id/wall`: of two at the same moment Node answers one with 500 and Rust with 200.
- `community_guard.rs` and `guard.rs` do the same work twice.
- Communities endpoints that send notifications, pay or take coins, need files, streams or time zones are still Node's.
- `GET /api/birthday/next?handle=%25` matches any member, in Node and so in Rust.
- Pages: nothing was looked at in Arabic, and most controls were not pressed.
