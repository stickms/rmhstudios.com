# What is left on claude/port-a-files

- `/api/elections/chat/stream`, `/api/elections/events/stream`: Node's. They need the election's rooms and source, and
  keep a history in each process.
- `/api/sohumtracker/stream`: Node's. It needs `getWatchState` (the whole activity sum).
- Pictures: AVIF is not written (a request for it gets WebP), and an embedded colour profile is dropped unapplied.
- `sweep.server.ts`, `clip-sweep.server.ts`, `sweep-jobs.server.ts` (deleting orphaned uploads) stay with the Node jobs
  worker and admin endpoints.
- Node's still: `POST /api/messages/$conversationId/voice`, `/api/admin/albums/$id/slides` (Rust reads no AVIF or TIFF)
  and its slide delete, the Slice It song upload, `/api/research/pdf`, `GET /api/worlds/$id/save` (`alternateAuth`),
  `/api/rmhladder/resume/$id` (encrypted).
- No successful picture upload, resize, unfurl, proxied image, Spotify search or Discord exchange is compared with Node:
  the harness sends text bodies and asks nothing outside.
- `endpoints/media_files/assets.rs` copies `GAME_ASSET_KINDS`; it wants a line in
  `scripts/web-rs/__tests__/rust-api.test.ts`.
- The image proxy leaves a picture Rust cannot read (SVG, AVIF, TIFF) to Node, which counts and fetches it again.
- The check of an Activity's token and instance (`discord.rs`) has no caller in Rust yet.
- api-outside, Node's still: research search, find, topic, work/neighbours, work/followups, library/connections, pdf,
  pdf/prepare, r-index (job queue); elections that need the results snapshot or their own sources (the board, ask,
  calendar, events and their stream, history, a league's page and picks, public, races.csv, summary, measures, news,
  offices, streams, swing); Deadlock assets and patches (every request asks outside).
- api-outside: no answer that needs a real outside service is compared with Node.
