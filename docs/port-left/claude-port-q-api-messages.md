# Left to port or prove: claude/port-q-api-messages

- Admin desk, stays Node until `createNotification` is in Rust: appeal decisions, feedback edits and replies, API key suspensions, emoji pack decisions.
- Admin desk, stays Node until the queue can be written from Rust: linking a story's article, sending or resuming an email campaign.
- Admin desk, stays Node: recomputing cohorts (a statement of minutes), retrying an erasure, story suggestions (embeddings).
- `/api/admin/insights/errors` does not flush the 20 s of client errors that Node holds in memory.
- `/api/admin/feedback/$id` goes to Node for a context with error messages, which it scrubs again.
- Feature flags changed in Rust reach a Node process's own cache after at most 15 s.
- `/api/account/reports` and its withdraw are not ported (who may see each reported thing).
- The whole comparison suite in one run is not proven with these cases, which empty some desk tables; each file ran on its own.
- Admin desk a-f, stays Node for files and pictures: deleting an album or a slide, uploading a slide, a Log's media, curated builds' pictures.
- Admin desk a-f, stays Node for calls to outside services: DeepSeek balance and refresh, generating or replacing a daily puzzle, saving a Log (IndexNow), the email designer, rewriter and picture maker.
- Admin desk a-f, stays Node: previewing, rendering, testing, sending and resuming an email campaign (the audience, design and mail code).
- TypeScript fault, ported as it is: deleting a Log that is not there answers 500, not 404.
- Admin desk g-o, stays Node for calls to the watchdog and its remediations: `/api/admin/oncall`, `/oncall/alarm`, `/oncall/remediate`.
- Admin desk g-o, stays Node: recomputing cohorts (a statement of minutes), previewing and running a media sweep (files), deleting a library book and the storage check (files; claude/port-a-files is not merged, its outbound.rs differs from the one here), correcting a school's secondary prompts (text parsing).
- `GET /api/admin/jobs` goes to Node for a schedule that is not a plain five-field expression in UTC, and until Node has made pg-boss's tables.
- Jobs retry, cancel and delete run pg-boss 12's statements themselves: an upgrade of pg-boss is a change to `admin_jobs.rs`.
