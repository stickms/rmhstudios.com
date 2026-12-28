# Database migrations

One folder per migration, applied in name order by `scripts/db/migrate.mjs` (`pnpm db:migrate`). The tables themselves
are described in `lib/db/schema/`.

- Change the schema, then run `pnpm db:migration <name>` and read the SQL it writes here.
- It compares the schema with the schema at the last commit that touched this folder, so commit the two together.
- `pnpm db:verify` checks that this folder and the schema make the same database. A server with pgvector checks the
  `embedding` table too.
- Never edit a migration that has shipped: its checksum is recorded in every database it ran on.
