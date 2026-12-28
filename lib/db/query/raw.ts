/** Raw SQL with bound values. The result is Drizzle's `SQL`, so it also goes into Drizzle queries. */
import { sql as drizzleSql, SQL } from 'drizzle-orm';

const wrap = (value: unknown): unknown =>
  // An array is one parameter (`= ANY(${ids})`), not a list of them; `join` makes a list.
  value instanceof SQL ? value : drizzleSql.param(value);

export const sql = (strings: TemplateStringsArray, ...values: unknown[]): SQL =>
  drizzleSql(strings, ...values.map(wrap));

export const empty: SQL = drizzleSql``;
export const raw = (text: string): SQL => drizzleSql.raw(text);

export function join(values: readonly unknown[], separator = ',', prefix = '', suffix = ''): SQL {
  if (values.length === 0) throw new TypeError('Expected `join([])` to be called with at least one value');
  return drizzleSql`${raw(prefix)}${drizzleSql.join(values.map((v) => wrap(v) as SQL), raw(separator))}${raw(suffix)}`;
}
export { SQL };
