/** Turns `select` / `include` and the paging arguments into Drizzle's relational query, which is one SQL statement. */
import { sql, type SQL } from 'drizzle-orm';
import { type ModelMeta, modelOf } from './meta';
import { backOf, type Node, type Template } from './shape';
import {
  bind,
  cursorSql,
  distinctSql,
  orderKeys,
  orderSql,
  relationJoin,
  reversed,
  type Table,
  whereSql,
  withTieBreak,
} from './sql';

export interface ReadConfig {
  columns: Record<string, true>;
  with?: Record<string, ReadConfig>;
  extras?: Record<string, (table: Table) => SQL>;
  where?: { RAW: (table: Table) => SQL };
  orderBy?: (table: Table) => SQL[];
  limit?: SQL;
  offset?: SQL;
}

/** Every count in one array, named on arrival: a function call in Postgres takes at most 100 arguments. */
function countsSql(model: ModelMeta, table: Table, select: Node): SQL {
  const names = Object.keys(select).filter((name) => select[name]);
  const counts = names.map((name) => {
    const { target, aliased, on, from } = relationJoin(model, table, name, 'n0');
    const filter = select[name] === true ? undefined : whereSql(target, aliased, (select[name] as Template).where, 1);
    return sql`(select count(*) from ${from} where ${filter ? sql`${on} and ${filter}` : on})`;
  });
  return sql`to_json(array[${sql.join(counts, sql`, `)}]::bigint[])`.mapWith((value: unknown) => {
    const list = (typeof value === 'string' ? JSON.parse(value) : value) as number[];
    return Object.fromEntries(names.map((name, i) => [name, list[i]]));
  });
}

/** What to return: the columns, relations and counts a `select`, `include` or `omit` asks for. */
export function selectionConfig(model: ModelMeta, args: Template): ReadConfig {
  const config: ReadConfig = { columns: {} };
  const tree: Node = args.select ?? args.include ?? {};
  if (!args.select) for (const name of model.visible) if (!args.omit?.[name]) config.columns[name] = true;
  for (const [name, value] of Object.entries(tree)) {
    if (!value) continue;
    if (name === '_count') {
      const select =
        value === true
          ? Object.fromEntries([...model.relations.values()].filter((r) => r.many).map((r) => [r.name, true]))
          : (value as { select: Node }).select;
      (config.extras ??= {})._count = (table) => countsSql(model, table, select);
    } else if (model.columns.has(name)) config.columns[name] = true;
    else {
      const relation = model.relations.get(name);
      if (!relation) throw new Error(`${model.label} has no field "${name}"`);
      const nested = value === true ? {} : (value as Template);
      if (backOf(nested)) throw new Error(`${model.label}.${name}: a negative take is not supported here`);
      (config.with ??= {})[name] = readConfig(modelOf(relation.target), nested, false);
    }
  }
  return config;
}

/** The whole query of a read. `root` reads are paged stably: ties are broken by primary key. */
export function readConfig(model: ModelMeta, args: Template, root = true): ReadConfig {
  const config = selectionConfig(model, args);
  const back = backOf(args);
  const paged = args.take !== undefined || args.skip !== undefined || args.cursor !== undefined;
  let keys = orderKeys(model, args.orderBy);
  if (args.cursor !== undefined || (paged && (root || keys.length === 0))) keys = withTieBreak(model, keys);
  if (back) keys = reversed(keys);
  const { where, cursor, distinct } = args;
  const fields: string[] = distinct ? (Array.isArray(distinct) ? distinct : [distinct]) : [];
  if (where || cursor || fields.length) {
    config.where = {
      RAW: (table: Table) => {
        const parts = [
          whereSql(model, table, where),
          cursor && cursorSql(model, table, cursor, keys),
          fields.length > 0 && distinctSql(model, table, fields, where, keys),
        ].filter(Boolean) as SQL[];
        return parts.length ? sql.join(parts, sql` and `) : sql`true`;
      },
    };
  }
  if (keys.length) config.orderBy = (table: Table) => orderSql(table, keys);
  if (args.take !== undefined) config.limit = bind(back ?? args.take);
  if (args.skip !== undefined) config.offset = bind(args.skip);
  return config;
}
