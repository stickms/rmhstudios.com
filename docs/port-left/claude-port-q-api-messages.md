# Left to port or prove: claude/port-q-api-messages

- Admin desk, stays Node until `createNotification` is in Rust: appeal decisions, feedback edits and replies, API key suspensions, emoji pack decisions.
- Admin desk, stays Node until the queue can be written from Rust: linking a story's article, sending or resuming an email campaign.
- Admin desk, stays Node: recomputing cohorts (a statement of minutes), retrying an erasure, story suggestions (embeddings).
- `/api/admin/insights/errors` does not flush the 20 s of client errors that Node holds in memory.
- Feature flags changed in Rust reach a Node process's own cache after at most 15 s.
- `/api/account/reports` and its withdraw are not ported (who may see each reported thing).
- The whole comparison suite in one run is not proven with these cases, which empty some desk tables; each file ran on its own.
- Admin desk a-f, stays Node for files and pictures: deleting an album or a slide, uploading a slide, a Log's media, curated builds' pictures.
- Admin desk a-f, stays Node for calls to outside services: generating or replacing a daily puzzle, the email designer, rewriter and picture maker.
- Admin desk a-f, stays Node: previewing, rendering, testing, sending and resuming an email campaign (the audience, design and mail code).
- TypeScript fault, ported as it is: deleting a Log that is not there answers 500, not 404; a new Log with a taken address answers 500, not 409.
- Admin desk g-o, stays Node for calls to the watchdog and its remediations: `/api/admin/oncall`, `/oncall/alarm`, `/oncall/remediate`.
- Admin desk g-o, stays Node: recomputing cohorts, previewing and running a media sweep (files), correcting a school's secondary prompts (text parsing), content moderation (strikes, timeouts, hashtags, feed events).
- `GET /api/admin/jobs` goes to Node for a schedule that is not a plain five-field expression in UTC, and until Node has made pg-boss's tables.
- Jobs retry, cancel and delete run pg-boss 12's statements themselves: an upgrade of pg-boss is a change to `admin_jobs.rs`.
- Admin desk a-f: the DeepSeek balance is compared without a key only, so reading and storing a real balance is unproven.
- Notices from the admin desk send no web push until `push.rs` does.
