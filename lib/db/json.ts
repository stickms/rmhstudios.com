/** What a JSON column holds when read. */
export type JsonValue = string | number | boolean | JsonObject | JsonArray | null;
export type JsonObject = { [key in string]?: JsonValue };
export interface JsonArray extends Array<JsonValue> {}

/** What may be stored in one: anything JSON can write, read-only values included. A bare null is `Db.JsonNull`. */
export type InputJsonValue = string | number | boolean | InputJsonObject | InputJsonArray | { toJSON(): unknown };
export type InputJsonObject = { readonly [key in string]?: InputJsonValue | null };
export interface InputJsonArray extends ReadonlyArray<InputJsonValue | null> {}

const BRAND = Symbol.for('rmh.db.JsonSentinel');
/**
 * A JSON column's two nulls, and the filter that means either.
 *
 * The production build holds two copies of this module, one for Nitro's plugins and one for the app, and one client that
 * either of them makes. `instanceof` therefore goes by a mark both copies know: without it the app's `Db.DbNull` was an
 * object like any other to the client, and was stored as `{"name":"DbNull"}`.
 */
export class JsonSentinel {
  readonly [BRAND] = true;
  constructor(readonly name: 'DbNull' | 'JsonNull' | 'AnyNull') {}
  static [Symbol.hasInstance](value: unknown): boolean {
    return typeof value === 'object' && value !== null && BRAND in value;
  }
}
export const DbNull = new JsonSentinel('DbNull');
export const JsonNull = new JsonSentinel('JsonNull');
export const AnyNull = new JsonSentinel('AnyNull');
