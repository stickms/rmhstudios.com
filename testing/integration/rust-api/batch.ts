import type pg from "pg";

/**
 * `insert`, many rows in one statement, for a case that puts its rows back before every request. Rows that name the same
 * columns go together; a column a row does not name keeps its default.
 */
export async function insertAll(
  db: pg.Pool,
  table: string,
  rows: Record<string, unknown>[],
) {
  const alike = new Map<string, Record<string, unknown>[]>();
  for (const row of rows) {
    const names = Object.keys(row)
      .map((name) => `"${name}"`)
      .join();
    alike.set(names, [...(alike.get(names) ?? []), row]);
  }
  for (const [names, group] of alike)
    await db.query(
      `insert into "${table}" (${names}) select ${names} from json_populate_recordset(null::"${table}", $1) on conflict do nothing`,
      [JSON.stringify(group)],
    );
}
