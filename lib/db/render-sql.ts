/** A raw query's text, with a `?` where each value goes, and its values: for tests and `EXPLAIN` scripts. */
import type { SQL } from 'drizzle-orm';
import { dialect } from './query/session';
import { sql as template } from './query/raw';

export interface Rendered {
  sql: string;
  values: unknown[];
}

/**
 * Takes a query, or what a tagged `$queryRaw` call received (`renderSql(strings, ...values)`); a fragment among the
 * values becomes part of the text.
 */
export function renderSql(query: SQL | TemplateStringsArray, ...inserted: unknown[]): Rendered {
  const whole = Array.isArray(query) ? template(query as unknown as TemplateStringsArray, ...inserted) : (query as SQL);
  const { sql, params } = dialect.sqlToQuery(whole);
  return { sql: sql.replaceAll(/\$\d+/g, '?'), values: params };
}
