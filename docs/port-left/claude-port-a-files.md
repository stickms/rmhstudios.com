# What is left on claude/port-a-files

- `/api/elections/chat/stream`, `/api/elections/events/stream`: Node's. They need the election's rooms and source, and
  keep a history in each process.
- `/api/sohumtracker/stream`: Node's. It needs `getWatchState` (the whole activity sum).
- Pictures: AVIF is not written (a request for it gets WebP), and an embedded colour profile is dropped unapplied.
- `sweep.server.ts`, `clip-sweep.server.ts`, `sweep-jobs.server.ts` (deleting orphaned uploads) stay with the Node jobs
  worker and admin endpoints.
