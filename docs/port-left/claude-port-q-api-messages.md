# Left to port or prove: claude/port-q-api-messages

- Admin desk, stays Node until `createNotification` is in Rust: appeal decisions, feedback edits and replies, API key suspensions, emoji pack decisions.
- Admin desk, stays Node until the queue can be written from Rust: linking a story's article, sending or resuming an email campaign.
- Admin desk, stays Node: recomputing cohorts (a statement of minutes), retrying an erasure, story suggestions (embeddings).
- `/api/admin/insights/errors` does not flush the 20 s of client errors that Node holds in memory.
- `/api/admin/feedback/$id` goes to Node for a context with error messages, which it scrubs again.
- Feature flags changed in Rust reach a Node process's own cache after at most 15 s.
- `/api/account/reports` and its withdraw are not ported (who may see each reported thing).
- The whole comparison suite in one run is not proven with these cases, which empty some desk tables; each file ran on its own.
