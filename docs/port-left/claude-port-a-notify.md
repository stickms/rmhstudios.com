# Left of `api-notify`

- Flushing the pushes held over quiet hours, webhook retries and the mail digests stay with the Node jobs worker.
- Tracking and untracking an achievement, the closest ones and rarity belong to the achievement endpoints.
- Referral codes and their claim, the battle pass's claims and premium belong to their endpoints; `awardXp` writes the
  season's XP.
- `emitPersonalBest` writes the recipe's job itself; should `pg-boss` change its table, this insert changes with it.
- The score limit counts in Redis, across processes; Node's counts in each process.
- Nothing here has run behind a real endpoint yet, only in `testing/integration/rust-effects.test.ts`.
