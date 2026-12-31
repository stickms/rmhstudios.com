/** What the seeds of several domains need: rows by their columns, and members beyond the five readers. */
import type pg from "pg";

/** The columns whose type is an enum, which a parameter must be cast to. */
const ENUMS: Record<string, string> = {
  "community_member.role": "CommunityRole",
  "community_join_request.status": "CommunityJoinRequestStatus",
  "coin_transaction.type": "CoinTxnType",
  "user_profile.dmPrivacy": "DmPrivacy",
  "notification.type": "NotificationType",
  "rmheet.audience": "RMHarkAudience",
  "user_inventory.kind": "ShopItemKind",
};

/** A row that is there already, from another domain, stays as it is. */
export async function put(
  db: pg.Pool,
  table: string,
  rows: Record<string, unknown>[],
) {
  for (const row of rows) {
    const names = Object.keys(row);
    const places = names.map((name, i) => {
      const kind = ENUMS[`${table}.${name}`];
      return `$${i + 1}${kind ? `::text::"${kind}"` : ""}`;
    });
    await db.query(
      `insert into "${table}" (${names.map((name) => `"${name}"`).join()}) values (${places.join()}) on conflict do nothing`,
      Object.values(row),
    );
  }
}

export const people = (db: pg.Pool, rows: Record<string, unknown>[]) =>
  put(
    db,
    "user",
    rows.map((row) => ({ updatedAt: new Date(), ...row })),
  );

/** One moment for all rows, so that a row that is put back is the row that was there. */
const start = Date.now();
/** So long ago, in milliseconds or with a unit: `ago(3, 'day')`. */
export const ago = (n: number, unit: "ms" | "minute" | "hour" | "day" = "ms") =>
  new Date(
    start -
      n * { ms: 1, minute: 60_000, hour: 3_600_000, day: 86_400_000 }[unit],
  );
