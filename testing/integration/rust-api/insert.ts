import type pg from "pg";

/** Writes rows as JSON has them: Postgres reads each value as its column's type. A row that is there already stays. */
export async function insert(
  db: pg.Pool,
  table: string,
  rows: Record<string, unknown>[],
) {
  for (const row of rows) {
    const names = Object.keys(row).map((name) => `"${name}"`);
    await db.query(
      `insert into "${table}" (${names.join()}) select ${names.join()} from json_populate_record(null::"${table}", $1) on conflict do nothing`,
      [JSON.stringify(row)],
    );
  }
}
