# What is left on claude/port-a-files

- `/api/elections/chat/stream`, `/api/elections/events/stream`: Node's. They need the election's rooms and source, and
  keep a history in each process.
- `/api/sohumtracker/stream`: Node's. It needs `getWatchState` (the whole activity sum).
