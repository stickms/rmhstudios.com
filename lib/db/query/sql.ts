/** Turns a call's arguments (or their template, see shape.ts) into Drizzle SQL. */
import { aliasedTable, and, or, not, Param, Placeholder, sql, type SQL } from 'drizzle-orm';
import type { PgColumn, PgTable } from 'drizzle-orm/pg-core';
import { type ColumnMeta, type ModelMeta, modelOf } from './meta';
import { JsonSentinel } from '../json';
import { isPlain, type Node, Slot } from './shape';

type Table = Record<string, PgColumn>;
type Encode = (value: unknown) => unknown;

/* ── Values ──────────────────────────────────────────────────────────────── */

const isoOf = (value: unknown): string => {
  const date = value instanceof Date ? value : new Date(value as string | number);
  if (Number.isNaN(date.getTime())) throw new TypeError(`Invalid date: ${String(value)}`);
  return date.toISOString();
};
const jsonOf = (value: unknown): string | null => {
  if (value instanceof JsonSentinel) return value.name === 'JsonNull' ? 'null' : null;
  return JSON.stringify(value);
};
const ENCODE: Partial<Record<ColumnMeta['kind'], Encode>> = {
  timestamp: isoOf,
  date: (value) => isoOf(value).slice(0, 10),
  json: jsonOf,
  bigint: String,
  decimal: String,
  bytes: (value) => (Buffer.isBuffer(value) ? value : Buffer.from(value as Uint8Array)),
};
const same: Encode = (value) => value;
const each =
  (encode: Encode): Encode =>
  (values) =>
    Array.isArray(values) ? values.map((v: unknown) => (v === null ? null : encode(v))) : [encode(values)];

const scalarOf = (column: ColumnMeta): Encode => ENCODE[column.kind] ?? same;
/** How a whole column's value is sent. */
const valueOf = (column: ColumnMeta): Encode => (column.list ? each(scalarOf(column)) : scalarOf(column));

/** A value, or the place of one, with how it is sent. */
export function bind(value: unknown, encode: Encode = same): SQL {
  const param =
    value instanceof Slot
      ? new Param(new Placeholder(String(value.index)), { mapToDriverValue: encode })
      : new Param(value === null || value === undefined ? null : encode(value));
  return sql`${param}`;
}
export const bindColumn = (column: ColumnMeta, value: unknown): SQL => bind(value, valueOf(column));

/* ── Filters ─────────────────────────────────────────────────────────────── */

const FALSE = sql`false`;
const TRUE = sql`true`;

const COMPARE: Record<string, SQL> = { lt: sql`<`, lte: sql`<=`, gt: sql`>`, gte: sql`>=` };
const PATTERN: Record<string, Encode> = {
  contains: (v) => `%${v}%`,
  startsWith: (v) => `${v}%`,
  endsWith: (v) => `%${v}`,
};

/** Whole values compared without regard to case: `%` and `_` in them stand for themselves. */
const literal: Encode = (v) => (typeof v === 'string' ? v.replace(/[\\%_]/g, '\\$&') : v);

function jsonFilter(target: SQL | PgColumn, filter: unknown): SQL | undefined {
  if (filter === null) return sql`${target} is null`;
  if (filter instanceof JsonSentinel) {
    if (filter.name === 'DbNull') return sql`${target} is null`;
    if (filter.name === 'JsonNull') return sql`${target} = 'null'::jsonb`;
    return sql`(${target} is null or ${target} = 'null'::jsonb)`;
  }
  if (filter instanceof Slot || !isPlain(filter)) return sql`${target} = ${bind(filter, jsonOf)}::jsonb`;
  const { path, mode, ...ops } = filter;
  const at = path === undefined ? target : sql`(${target} #> ${bind(path)}::text[])`;
  const text = path === undefined ? sql`(${target} #>> '{}')` : sql`(${target} #>> ${bind(path)}::text[])`;
  const like = mode === 'insensitive' ? sql`ilike` : sql`like`;
  return and(
    ...Object.entries(ops).map(([op, value]) => {
      switch (op) {
        case 'equals':
          return jsonFilter(at, value);
        case 'not':
          return sql`not (${jsonFilter(at, value)})`;
        case 'string_contains':
          return sql`(jsonb_typeof(${at}) = 'string' and ${text} ${like} ${bind(value, PATTERN.contains)})`;
        case 'string_starts_with':
          return sql`(jsonb_typeof(${at}) = 'string' and ${text} ${like} ${bind(value, PATTERN.startsWith)})`;
        case 'string_ends_with':
          return sql`(jsonb_typeof(${at}) = 'string' and ${text} ${like} ${bind(value, PATTERN.endsWith)})`;
        case 'array_contains':
          return sql`(jsonb_typeof(${at}) = 'array' and ${at} @> ${bind(value, jsonOf)}::jsonb)`;
        case 'array_starts_with':
          return sql`(${at} -> 0) = ${bind(value, jsonOf)}::jsonb`;
        case 'array_ends_with':
          return sql`(${at} -> -1) = ${bind(value, jsonOf)}::jsonb`;
        case 'lt':
        case 'lte':
        case 'gt':
        case 'gte':
          return sql`(jsonb_typeof(${at}) = jsonb_typeof(${bind(value, jsonOf)}::jsonb) and ${at} ${COMPARE[op]} ${bind(value, jsonOf)}::jsonb)`;
        default:
          throw new Error(`Unknown JSON filter "${op}"`);
      }
    }),
  );
}

/** `target <op> value` for every operator in the filter. `encode` is for one element. */
export function compare(target: SQL | PgColumn, encode: Encode, filter: unknown, list = false): SQL | undefined {
  if (filter === null) return sql`${target} is null`;
  const whole = list ? each(encode) : encode;
  if (filter instanceof Slot || !isPlain(filter)) return sql`${target} = ${bind(filter, whole)}`;
  const { mode, ...ops } = filter;
  const insensitive = mode === 'insensitive';
  return and(
    ...Object.entries(ops).map(([op, value]) => {
      switch (op) {
        case 'equals':
          if (value === null) return sql`${target} is null`;
          return insensitive ? sql`${target} ilike ${bind(value, literal)}` : sql`${target} = ${bind(value, whole)}`;
        case 'not': {
          if (value === null) return sql`${target} is not null`;
          if (!isPlain(value))
            return insensitive
              ? sql`${target} not ilike ${bind(value, literal)}`
              : sql`${target} <> ${bind(value, whole)}`;
          const inner = compare(target, encode, mode ? { ...value, mode } : value, list);
          return inner && not(inner);
        }
        case 'in':
          return insensitive
            ? sql`${target} ilike any(${bind(value, each(literal))}::text[])`
            : sql`${target} = any(${bind(value, each(encode))})`;
        case 'notIn':
          return insensitive
            ? sql`${target} not ilike all(${bind(value, each(literal))}::text[])`
            : sql`${target} <> all(${bind(value, each(encode))})`;
        case 'lt':
        case 'lte':
        case 'gt':
        case 'gte':
          return sql`${target} ${COMPARE[op]} ${bind(value, encode)}`;
        case 'contains':
        case 'startsWith':
        case 'endsWith':
          return sql`${target} ${insensitive ? sql`ilike` : sql`like`} ${bind(value, PATTERN[op])}`;
        case 'has':
          return sql`${target} @> ${bind(value, each(encode))}`;
        case 'hasEvery':
          return sql`${target} @> ${bind(value, each(encode))}`;
        case 'hasSome':
          return sql`${target} && ${bind(value, each(encode))}`;
        case 'isEmpty':
          return value ? sql`${target} = '{}'` : sql`${target} <> '{}'`;
        default:
          throw new Error(`Unknown filter "${op}"`);
      }
    }),
  );
}

const columnFilter = (table: Table, column: ColumnMeta, filter: unknown): SQL | undefined =>
  column.kind === 'json' && !column.list
    ? jsonFilter(table[column.name]!, filter)
    : compare(table[column.name]!, scalarOf(column), filter, column.list);

const all = (parts: (SQL | undefined)[]): SQL | undefined => and(...parts);

const listOf = (value: unknown): unknown[] => (Array.isArray(value) ? value : [value]);

/**
 * The condition of a `where`, or its opposite when `negate`. The opposite is taken at each comparison, not of the whole:
 * inside a relation filter that decides what a null does, and it is what every query here was written against.
 */
export function whereSql(model: ModelMeta, table: Table, node: unknown, depth = 0, negate = false): SQL | undefined {
  if (!node) return undefined;
  const parts: (SQL | undefined)[] = [];
  const both = (conditions: (SQL | undefined)[]): SQL | undefined => (negate ? or(...conditions) : and(...conditions));
  for (const [key, value] of Object.entries(node as Node)) {
    if (value === undefined) continue;
    if (key === 'AND') parts.push(both(listOf(value).map((one) => whereSql(model, table, one, depth, negate))));
    else if (key === 'OR') {
      // An empty condition matches nothing inside an OR, and an OR of nothing is false.
      const options = listOf(value).map((one) => whereSql(model, table, one, depth, negate));
      const real = options.filter((one) => one !== undefined);
      parts.push(real.length ? (negate ? and(...real) : or(...real)) : negate ? TRUE : FALSE);
    } else if (key === 'NOT') parts.push(both(listOf(value).map((one) => whereSql(model, table, one, depth, !negate))));
    else if (model.columns.has(key)) {
      const test = columnFilter(table, model.columns.get(key)!, value);
      parts.push(test && (negate ? not(test) : test));
    } else if (model.relations.has(key))
      parts.push(relationFilter(model, table, key, value as Node | null, depth, negate));
    else parts.push(whereSql(model, table, value, depth, negate));
  }
  return both(parts);
}

/** `on` and the aliased target of a relation, for a correlated subquery. */
export function relationJoin(model: ModelMeta, table: Table, name: string, alias: string) {
  const relation = model.relations.get(name);
  if (!relation) throw new Error(`${model.label} has no relation "${name}"`);
  const target = modelOf(relation.target);
  const aliased = aliasedTable(target.table, alias) as unknown as Table;
  const on = all(relation.from.map((from, i) => sql`${aliased[relation.to[i]!]} = ${table[from]}`))!;
  return { relation, target, aliased, on, from: sql`${target.table} as ${sql.identifier(alias)}` };
}

function relationFilter(
  model: ModelMeta,
  table: Table,
  name: string,
  value: Node | null,
  depth: number,
  negate: boolean,
): SQL | undefined {
  const { relation, target, aliased, on, from } = relationJoin(model, table, name, `f${depth}`);
  const exists = (filter: unknown, opposite = false): SQL =>
    sql`exists (select 1 from ${from} where ${all([on, whereSql(target, aliased, filter, depth + 1, opposite)])})`;
  const absent = (): SQL =>
    relation.owns ? or(...relation.from.map((f) => sql`${table[f]} is null`))! : sql`not ${exists(undefined)}`;
  const one = (filter: unknown, opposite: boolean): SQL | undefined => {
    if (filter === null) return opposite ? not(absent()) : absent();
    if (!opposite) return exists(filter);
    return whereSql(target, aliased, filter, depth + 1) ? or(absent(), exists(filter, true)) : absent();
  };
  // Raw arguments come as written; a template always names the quantifier.
  if (value === null) return one(null, negate);
  const quantified = ['some', 'every', 'none', 'is', 'isNot'].filter((op) => op in value && !target.columns.has(op));
  // `{ user: {} }` asks nothing.
  if (!quantified.length) return whereSql(target, aliased, value, depth + 1) ? one(value, negate) : undefined;
  const parts = quantified.map((op) => {
    const filter = value[op];
    if (filter === undefined) return undefined;
    if (op === 'is') return one(filter, negate);
    if (op === 'isNot') return one(filter, !negate);
    if (op === 'some' || op === 'none') return negate === (op === 'some') ? not(exists(filter)) : exists(filter);
    if (!whereSql(target, aliased, filter, depth + 1)) return negate ? FALSE : TRUE;
    return negate ? exists(filter, true) : not(exists(filter, true));
  });
  return negate ? or(...parts) : and(...parts);
}

/* ── Order and cursor ────────────────────────────────────────────────────── */

export interface OrderKey {
  /** The key as seen from any alias of the root table: the cursor's row needs it too. */
  of: (table: Table) => SQL | PgColumn;
  field: string | undefined;
  desc: boolean;
  nullsFirst: boolean;
  nullable: boolean;
}

export function orderKeys(model: ModelMeta, orderBy: unknown): OrderKey[] {
  const out: OrderKey[] = [];
  for (const one of listOf(orderBy ?? [])) {
    for (const [name, value] of Object.entries(one as Node)) {
      if (value === undefined) continue;
      const column = model.columns.get(name);
      if (column) {
        const { sort, nulls } =
          typeof value === 'string' ? { sort: value } : (value as { sort: string; nulls?: string });
        const desc = sort === 'desc';
        out.push({
          of: (table) => table[name]!,
          field: name,
          desc,
          nullsFirst: nulls ? nulls === 'first' : desc,
          nullable: column.nullable,
        });
        continue;
      }
      const relation = model.relations.get(name);
      if (!relation) throw new Error(`${model.label} cannot be ordered by "${name}"`);
      const count = (value as Node)._count;
      if (count !== undefined) {
        out.push({
          of: (table) => {
            const { on, from } = relationJoin(model, table, name, 'o0');
            return sql`(select count(*) from ${from} where ${on})`;
          },
          field: undefined,
          desc: count === 'desc',
          nullsFirst: count === 'desc',
          nullable: false,
        });
        continue;
      }
      for (const key of orderKeys(modelOf(relation.target), value)) {
        out.push({
          ...key,
          of: (table) => {
            const { aliased, on, from } = relationJoin(model, table, name, `o${name}`);
            return sql`(select ${key.of(aliased)} from ${from} where ${on})`;
          },
          field: undefined,
          nullable: true,
        });
      }
    }
  }
  return out;
}

/** Whether some prefix of these columns is unique, so the order is already total. */
const isTotal = (model: ModelMeta, keys: OrderKey[]): boolean => {
  const fields = new Set(keys.map((k) => k.field));
  return model.primaryKey.every((name) => fields.has(name));
};

export function withTieBreak(model: ModelMeta, keys: OrderKey[]): OrderKey[] {
  if (isTotal(model, keys)) return keys;
  const used = new Set(keys.map((k) => k.field));
  return [
    ...keys,
    ...model.primaryKey
      .filter((name) => !used.has(name))
      .map((name) => ({
        of: (table: Table) => table[name]!,
        field: name,
        desc: false,
        nullsFirst: false,
        nullable: false,
      })),
  ];
}

export const reversed = (keys: OrderKey[]): OrderKey[] =>
  keys.map((k) => ({ ...k, desc: !k.desc, nullsFirst: !k.nullsFirst }));

export const orderSql = (table: Table, keys: OrderKey[]): SQL[] =>
  keys.map((k) => {
    const direction = k.desc ? sql`desc` : sql`asc`;
    // Only said when it is not what the direction means anyway, so an index on the column still matches.
    const nulls = k.nullable && k.nullsFirst !== k.desc ? (k.nullsFirst ? sql` nulls first` : sql` nulls last`) : sql``;
    return sql`${k.of(table)} ${direction}${nulls}`;
  });

/** Rows at or after the cursor's row, in the given order. */
export function cursorSql(model: ModelMeta, table: Table, cursor: Node, keys: OrderKey[]): SQL {
  const row = aliasedTable(model.table, 'c') as unknown as Table;
  const from = sql`from ${model.table} as ${sql.identifier('c')} where ${whereSql(model, row, cursor, 50)}`;
  if (keys.every((k) => !k.nullable && k.desc === keys[0]!.desc)) {
    // One row comparison, which an index on the same columns answers directly.
    const mine = sql.join(
      keys.map((k) => sql`${k.of(table)}`),
      sql`, `,
    );
    const theirs = sql.join(
      keys.map((k) => sql`${k.of(row)}`),
      sql`, `,
    );
    return keys.length === 1
      ? sql`${mine} ${keys[0]!.desc ? sql`<=` : sql`>=`} (select ${theirs} ${from})`
      : sql`(${mine}) ${keys[0]!.desc ? sql`<=` : sql`>=`} (select ${theirs} ${from})`;
  }
  const at = (k: OrderKey): SQL => sql`(select ${k.of(row)} ${from})`;
  const equal = (k: OrderKey): SQL =>
    k.nullable ? sql`${k.of(table)} is not distinct from ${at(k)}` : sql`${k.of(table)} = ${at(k)}`;
  const after = (k: OrderKey): SQL => {
    const beyond = sql`${k.of(table)} ${k.desc ? sql`<` : sql`>`} ${at(k)}`;
    if (!k.nullable) return beyond;
    return k.nullsFirst
      ? sql`(${beyond} or (${at(k)} is null and ${k.of(table)} is not null))`
      : sql`(${beyond} or (${k.of(table)} is null and ${at(k)} is not null))`;
  };
  const steps = keys.map((k, i) => and(...keys.slice(0, i).map(equal), after(k)));
  return sql`(exists (select 1 ${from}) and ${or(...steps, and(...keys.map(equal)))})`;
}

/** The first row, in the given order, of each combination of the named fields. */
export function distinctSql(
  model: ModelMeta,
  table: Table,
  fields: string[],
  where: Node | undefined,
  keys: OrderKey[],
): SQL {
  const inner = aliasedTable(model.table, 'u') as unknown as Table;
  const list = (t: Table, names: string[]): SQL =>
    sql.join(
      names.map((n) => sql`${t[n]}`),
      sql`, `,
    );
  const pk = model.primaryKey;
  const numbered = sql`select ${list(inner, pk)}, row_number() over (partition by ${list(inner, fields)} order by ${sql.join(orderSql(inner, withTieBreak(model, keys)), sql`, `)}) as "n" from ${model.table} as ${sql.identifier('u')}`;
  const filter = whereSql(model, inner, where, 20);
  const names = sql.join(
    pk.map((n) => sql`"k".${sql.identifier(model.columns.get(n)!.column.name)}`),
    sql`, `,
  );
  return sql`(${list(table, pk)}) in (select ${names} from (${numbered}${filter ? sql` where ${filter}` : sql``}) as "k" where "k"."n" = 1)`;
}

export type { PgTable, Table };
