import type { World } from "./cases";

/** Inserts rows by their columns' names. A row that is there already stays as it is. */
export async function put(
  { db }: World,
  table: string,
  rows: Record<string, unknown>[],
) {
  for (const row of rows) {
    const names = Object.keys(row);
    await db.query(
      `insert into "${table}" (${names.map((name) => `"${name}"`).join()}) values (${names.map((_, i) => `$${i + 1}`).join()}) on conflict do nothing`,
      Object.values(row),
    );
  }
}

/** One moment for the whole run: what a `before` puts back has the same times for the second server as for the first. */
const BEGUN = Date.now();

/** So many days ago, and some minutes more. */
export const ago = (days: number, minutes = 0) =>
  new Date(BEGUN - days * 86_400_000 - minutes * 60_000);
