/** What a JSON column holds when read. */
export type JsonValue = string | number | boolean | JsonObject | JsonArray | null;
export type JsonObject = { [key in string]?: JsonValue };
export interface JsonArray extends Array<JsonValue> {}

/** What may be stored in one: anything JSON can write, read-only values included. A bare null is `Db.JsonNull`. */
export type InputJsonValue = string | number | boolean | InputJsonObject | InputJsonArray | { toJSON(): unknown };
export type InputJsonObject = { readonly [key in string]?: InputJsonValue | null };
export interface InputJsonArray extends ReadonlyArray<InputJsonValue | null> {}

/** A JSON column's two nulls, and the filter that means either. */
export class JsonSentinel {
  constructor(readonly name: 'DbNull' | 'JsonNull' | 'AnyNull') {}
}
export const DbNull = new JsonSentinel('DbNull');
export const JsonNull = new JsonSentinel('JsonNull');
export const AnyNull = new JsonSentinel('AnyNull');
