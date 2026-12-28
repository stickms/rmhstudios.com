/** The operations of one model: `db.user.findMany(…)` and the rest. */
import {
  type BuildRelationalQueryConfig,
  type BuildRelationalQueryResult,
  getTableName,
  isNoop,
  sql,
  type SQL,
} from 'drizzle-orm';
import type { PgColumn } from 'drizzle-orm/pg-core';
import { relations as relationsSchema } from '../schema/relations';
import { notFound } from './errors';
import { type ColumnMeta, type ModelMeta, modelOf } from './meta';
import { type ReadConfig, readConfig } from './read';
import { dialect, rethrow, type Session, type Statement, statement } from './session';
import { type Args, backOf, isDataOp, isPlain, type Node, type Select, ShapeWalk, Slot, type Template } from './shape';
import { bind, bindColumn, compare, orderKeys, orderSql, type Table, whereSql, withTieBreak, cursorSql } from './sql';

/** The first row, or all of them. */
type Mapper<First extends boolean> = (rows: unknown[][]) => First extends true ? Node | undefined : Node[];
type Selection = BuildRelationalQueryResult['selection'];
interface Compiled<First extends boolean> {
  statement: Statement;
  map: Mapper<First>;
  /** Return the rows the other way round (a negative `take`). */
  reverse?: boolean;
}

/* ── Compiled statements ─────────────────────────────────────────────────── */

/** Shapes seen lately. A call site has one or a few, so the site's fit; a runaway shape cannot grow it past this. */
const CACHE_LIMIT = 4_000;
const cache = new Map<string, unknown>();

function compiled<T>(op: string, model: ModelMeta, args: Args, build: (template: Template) => T): { plan: T; values: unknown[] } {
  const walk = new ShapeWalk(false);
  walk.key = `${op}|${model.name}`;
  walk.args(model, args);
  let plan = cache.get(walk.key) as T | undefined;
  if (plan === undefined) {
    plan = build(new ShapeWalk(true).args(model, args));
    if (cache.size >= CACHE_LIMIT) cache.delete(cache.keys().next().value!);
    cache.set(walk.key, plan);
  }
  return { plan, values: walk.values };
}

/** A list column that was never written is null in the table and an empty list to the reader. */
function fillLists(selection: Selection): ((row: Node) => void) | undefined {
  const lists: string[] = [];
  const nested: { key: string; many: boolean | undefined; fill: (row: Node) => void }[] = [];
  for (const one of selection) {
    if (one.fieldType === 'Column' && (one.field as PgColumn).dimensions && !one.field.notNull) lists.push(one.key);
    const fill = one.selection && fillLists(one.selection);
    if (fill) nested.push({ key: one.key, many: one.isArray, fill });
  }
  if (!lists.length && !nested.length) return undefined;
  return (row) => {
    for (const key of lists) row[key] ??= [];
    for (const { key, many: isMany, fill } of nested) {
      if (isMany) for (const one of row[key] as Node[]) fill(one);
      else if (row[key]) fill(row[key] as Node);
    }
  };
}

function relationalMapper<First extends boolean>(selection: Selection, isFirst: First): Mapper<First> {
  const map = drizzleMapper(selection, isFirst);
  const fill = fillLists(selection);
  if (!fill) return map;
  return (rows) => {
    const result = map(rows);
    if (!isFirst) for (const row of result as Node[]) fill(row);
    else if (result) fill(result as Node);
    return result;
  };
}

const drizzleMapper = <First extends boolean>(selection: Selection, isFirst: First): Mapper<First> =>
  dialect.mapperGenerators.relationalRows({
    selection,
    isFirst,
    parseJson: false,
    parseJsonIfString: false,
    rootJsonMappers: false,
    arrayModeRoot: true,
  }) as Mapper<First>;

function compileRead<First extends boolean>(model: ModelMeta, config: ReadConfig, first: First): Compiled<First> {
  const { sql: query, selection } = dialect.buildRelationalQuery({
    schema: relationsSchema,
    table: model.table,
    tableConfig: model.config,
    // Its types have a number or a placeholder for `limit` and `offset`; a bound value works as well.
    queryConfig: config as unknown as Exclude<BuildRelationalQueryConfig['queryConfig'], undefined>,
    mode: first ? 'first' : 'many',
  });
  return { statement: statement(query), map: relationalMapper(selection, first) };
}

/** `returning` for the named columns, and the mapper of its rows. */
function returning<First extends boolean>(
  model: ModelMeta,
  names: string[],
  first: First,
): { list: SQL; map: Mapper<First> } {
  const selection = names.map((key) => {
    const { column } = model.columns.get(key)!;
    return {
      key,
      field: column,
      fieldType: 'Column',
      codec: dialect.codecs.get(column as never, 'normalize'),
      arrayDimensions: column.dimensions,
    } as Selection[number];
  });
  return {
    list: sql.join(names.map((n) => identifier(model.columns.get(n)!)), sql`, `),
    map: relationalMapper(selection, first),
  };
}

const identifier = (column: ColumnMeta): SQL => sql`${sql.identifier(column.column.name)}`;

/* ── Values on the way in ────────────────────────────────────────────────── */

/** Fills in what the caller left out: ids, `now()` and update times. One operation has one time. */
function withDefaults(model: ModelMeta, data: Node, now: Date): Node {
  const out: Node = {};
  for (const [name, column] of model.columns) {
    const value = data[name];
    if (value !== undefined) out[name] = value;
    else if (column.now) out[name] = now;
    else if (column.column.defaultFn) out[name] = column.column.defaultFn();
    else if (column.column.onUpdateFn) out[name] = now;
  }
  for (const name in data) if (data[name] !== undefined && !model.columns.has(name)) out[name] = data[name];
  return out;
}

function withUpdateTimes(model: ModelMeta, data: Node, now: Date): Node {
  let out = data;
  for (const [name, column] of model.columns) {
    if (!column.column.onUpdateFn || data[name] !== undefined) continue;
    if (out === data) out = { ...data };
    out[name] = now;
  }
  return out;
}

const hasValues = (data: Node): boolean => Object.values(data).some((value) => value !== undefined);

function setSql(model: ModelMeta, data: Node): SQL {
  const parts: SQL[] = [];
  for (const [name, value] of Object.entries(data)) {
    if (value === undefined) continue;
    const column = model.columns.get(name);
    if (!column) throw new Error(`${model.label} has no column "${name}"`);
    const to = identifier(column);
    const from = sql`${model.table[name]}`;
    if (!(value instanceof Slot) && isDataOp(column, value)) {
      for (const [op, operand] of Object.entries(value)) {
        if (operand === undefined) continue;
        if (op === 'set') parts.push(sql`${to} = ${bindColumn(column, operand)}`);
        else if (op === 'push') parts.push(sql`${to} = ${from} || ${bindColumn(column, operand)}`);
        else {
          const sign = { increment: sql`+`, decrement: sql`-`, multiply: sql`*`, divide: sql`/` }[op];
          if (!sign) throw new Error(`Unknown update "${op}"`);
          parts.push(sql`${to} = ${from} ${sign} ${bindColumn(column, operand)}`);
        }
      }
    } else parts.push(sql`${to} = ${bindColumn(column, value)}`);
  }
  return sql.join(parts, sql`, `);
}

const unset = (value: unknown): unknown => (isPlain(value) && 'set' in value ? value.set : value);

/** Postgres takes at most 65,535 parameters in one statement. */
const MAX_PARAMS = 65_000;

function insertSql(model: ModelMeta, rows: Node[], conflict: SQL = sql``): SQL {
  const names = [...model.columns.keys()].filter((name) => rows.some((row) => row[name] !== undefined));
  if (!names.length) return sql`insert into ${model.table} default values${conflict}`;
  const columns = names.map((name) => model.columns.get(name)!);
  const tuples = rows.map((row) => {
    const cells = columns.map((c) => {
      if (row[c.name] === undefined) return sql`default`;
      const value = c.kind === 'json' ? row[c.name] : unset(row[c.name]);
      return bindColumn(c, value);
    });
    return sql`(${sql.join(cells, sql`, `)})`;
  });
  return sql`insert into ${model.table} (${sql.join(columns.map(identifier), sql`, `)}) values ${sql.join(tuples, sql`, `)}${conflict}`;
}

/* ── Nested writes ───────────────────────────────────────────────────────── */

const many = <T>(value: T | T[]): T[] => (Array.isArray(value) ? value : [value]);

/** The changes in a nested `update` of one row, which may be written alone or as `{ where, data }`. */
const updateOf = (arg: Args): Node => (arg.data && arg.where ? arg.data : arg);

function splitData(model: ModelMeta, data: Node): { columns: Node; nested: [string, Node][] } {
  const columns: Node = {};
  const nested: [string, Node][] = [];
  for (const [name, value] of Object.entries(data)) {
    if (value === undefined) continue;
    if (model.relations.has(name) && !model.columns.has(name)) nested.push([name, value as Node]);
    else if (model.columns.has(name)) columns[name] = value;
    else throw new Error(`${model.label} has no field "${name}"`);
  }
  return { columns, nested };
}

/** Flattens `{ a_b: { a, b } }` and keeps the rest. */
function flatWhere(model: ModelMeta, where: Node): Node {
  const out: Node = {};
  for (const [name, value] of Object.entries(where)) {
    if (value === undefined) continue;
    const compound = !model.columns.has(name) && !model.relations.has(name) && isPlain(value) && !/^(AND|OR|NOT)$/.test(name);
    if (compound) Object.assign(out, value);
    else out[name] = value;
  }
  return out;
}

/** What `createMany` takes: one row or a list of them. */
interface CreateManyArgs extends Select {
  data?: Node | Node[] | undefined;
  skipDuplicates?: boolean | undefined;
}
const selectOf = (args: Select): Select => ({ select: args.select, include: args.include, omit: args.omit });

/** Column names when the caller wants nothing but this row's columns. */
function columnsOnly(model: ModelMeta, args: Select): string[] | undefined {
  const tree = args.select ?? args.include;
  if (!tree) return model.visible.filter((name) => !args.omit?.[name]);
  if (args.include) return Object.values(args.include).some(Boolean) ? undefined : model.visible;
  const names = Object.keys(tree).filter((name) => tree[name]);
  return names.every((name) => model.columns.has(name)) ? names : undefined;
}

export class ModelOps {
  readonly model: ModelMeta;
  constructor(
    name: string,
    private readonly session: Session,
  ) {
    this.model = modelOf(name);
  }

  private on(session: Session, name = this.model.name): ModelOps {
    return session === this.session && name === this.model.name ? this : new ModelOps(name, session);
  }

  private async read(op: string, args: Args, first: true): Promise<Node | null>;
  private async read(op: string, args: Args, first: false): Promise<Node[]>;
  private async read(op: string, args: Args, first: boolean): Promise<Node | Node[] | null> {
    const { plan, values } = compiled<Compiled<boolean>>(first ? 'first' : 'many', this.model, args, (template) => ({
      ...compileRead(this.model, readConfig(this.model, template), first),
      reverse: !first && backOf(template) !== undefined,
    }));
    const rows = await this.session.rows(plan.statement, values);
    const result = plan.map(rows);
    return plan.reverse ? (result as Node[]).reverse() : (result ?? null);
  }

  /* ── Reads ── */

  findMany(args: Args = {}): Promise<Node[]> {
    return this.read('findMany', args, false);
  }

  findFirst(args: Args = {}): Promise<Node | null> {
    const { take, ...rest } = args;
    return this.read('findFirst', take !== undefined && take < 0 ? { ...rest, orderBy: flipOrder(this.model, rest.orderBy) } : rest, true);
  }

  async findFirstOrThrow(args: Args = {}): Promise<Node> {
    return (await this.findFirst(args)) ?? raise(notFound(`${this.model.label}.findFirstOrThrow`));
  }

  findUnique(args: Args): Promise<Node | null> {
    return this.read('findUnique', args, true);
  }

  async findUniqueOrThrow(args: Args): Promise<Node> {
    return (await this.findUnique(args)) ?? raise(notFound(`${this.model.label}.findUniqueOrThrow`));
  }

  /** One query for many `findUnique` calls that differ only in the value of one unique column. */
  async findUniqueBatch(field: string, wanted: unknown[], select: Select): Promise<(Node | null)[]> {
    const extra = select.select && !select.select[field];
    const args = {
      ...select,
      ...(extra ? { select: { ...select.select, [field]: true } } : {}),
      ...(select.omit ? { omit: { ...select.omit, [field]: false } } : {}),
      where: { [field]: { in: wanted } },
    };
    const rows = await this.read('findUnique', args, false);
    const byKey = new Map(rows.map((row) => [String(row[field]), row]));
    return wanted.map((value) => {
      const row = byKey.get(String(value));
      if (!row) return null;
      if (!extra && !select.omit?.[field]) return row;
      const { [field]: _, ...rest } = row;
      return rest;
    });
  }

  async count(args: Args = {}): Promise<unknown> {
    const { select, ...rest } = args;
    const result = await this.aggregate({ ...rest, _count: select ?? true });
    return result._count;
  }

  async aggregate(args: Args): Promise<Node> {
    const { plan, values } = compiled('aggregate', this.model, args, (template) => {
      const paged = template.take !== undefined || template.skip !== undefined || template.cursor !== undefined;
      const table = this.model.table as Table;
      const picks = aggregates(this.model, template, table);
      const from = paged
        ? sql`(${this.pagedSql(template)}) as ${sql.identifier(getTableName(this.model.table))}`
        : sql`${this.model.table}`;
      const where = paged ? undefined : whereSql(this.model, table, template.where);
      const query = sql`select ${sql.join(picks.map((p) => p.sql), sql`, `)} from ${from}${where ? sql` where ${where}` : sql``}`;
      return { statement: statement(query), picks };
    });
    const [row] = await this.session.rows(plan.statement, values);
    return assemble(plan.picks, row!, {});
  }

  private pagedSql(template: Template): SQL {
    const table = this.model.table as Table;
    let keys = withTieBreak(this.model, orderKeys(this.model, template.orderBy));
    const back = backOf(template);
    if (back) keys = keys.map((k) => ({ ...k, desc: !k.desc, nullsFirst: !k.nullsFirst }));
    const where = whereSql(this.model, table, template.where);
    const cursor = template.cursor && cursorSql(this.model, table, template.cursor, keys);
    const conditions = [where, cursor].filter(Boolean) as SQL[];
    return sql`select * from ${this.model.table}${conditions.length ? sql` where ${sql.join(conditions, sql` and `)}` : sql``} order by ${sql.join(orderSql(table, keys), sql`, `)}${
      template.take === undefined ? sql`` : sql` limit ${bind(back ?? template.take)}`
    }${template.skip === undefined ? sql`` : sql` offset ${bind(template.skip)}`}`;
  }

  async groupBy(args: Args): Promise<Node[]> {
    const { plan, values } = compiled('groupBy', this.model, args, (template) => {
      const table = this.model.table as Table;
      const by = many(template.by!);
      const picks: Pick[] = [
        ...by.map((name) => ({ path: [name], sql: sql`${table[name]}`, decode: decoderOf(this.model.columns.get(name)!) })),
        ...aggregates(this.model, template, table),
      ];
      const parts = [
        sql`select ${sql.join(picks.map((p) => p.sql), sql`, `)} from ${this.model.table}`,
        whereSql(this.model, table, template.where),
        sql.join(by.map((name) => sql`${table[name]}`), sql`, `),
        template.having && havingSql(this.model, table, template.having),
      ] as const;
      const order = groupOrder(this.model, table, template.orderBy);
      const query = sql`${parts[0]}${parts[1] ? sql` where ${parts[1]}` : sql``} group by ${parts[2]}${parts[3] ? sql` having ${parts[3]}` : sql``}${
        order.length ? sql` order by ${sql.join(order, sql`, `)}` : sql``
      }${template.take === undefined ? sql`` : sql` limit ${bind(template.take)}`}${template.skip === undefined ? sql`` : sql` offset ${bind(template.skip)}`}`;
      return { statement: statement(query), picks };
    });
    const rows = await this.session.rows(plan.statement, values);
    return rows.map((row) => assemble(plan.picks, row, {}));
  }

  /* ── Writes ── */

  /** Reads back a row just written, by primary key, when the caller wants more than its columns. */
  private async reread(row: Node, args: Select): Promise<Node | null> {
    const where: Node = {};
    for (const name of this.model.primaryKey) where[name] = row[name];
    return this.read('findFirst', { ...selectOf(args), where }, true);
  }

  /** The columns to return from a write, and whether that is all the caller asked for. */
  private returns(args: Select): { names: string[]; whole: boolean } {
    const names = columnsOnly(this.model, args);
    return names?.length ? { names, whole: true } : { names: this.model.primaryKey, whole: false };
  }

  private async insertOne(data: Node, names: string[], conflict?: { key: string; sql: () => SQL }): Promise<Node | null> {
    const row = withDefaults(this.model, data, new Date());
    const { plan, values } = compiled<Compiled<true>>(`insert:${names.join()}:${conflict?.key ?? ''}`, this.model, { data: row }, (t) => {
      const back = returning(this.model, names, true);
      return {
        statement: statement(insertSql(this.model, [t.data!], sql`${conflict ? conflict.sql() : sql``} returning ${back.list}`)),
        map: back.map,
      };
    });
    return plan.map(await this.session.rows(plan.statement, values)) ?? null;
  }

  async create(args: Args): Promise<Node | null> {
    const { columns, nested } = splitData(this.model, args.data ?? {});
    const { names, whole } = this.returns(args);
    if (!nested.length) {
      const row = (await this.insertOne(columns, names))!;
      return whole ? row : this.reread(row, args);
    }
    return this.session.transaction(async (tx) => {
      const ops = this.on(tx);
      const { parents, children } = ops.sides(nested);
      for (const [name, value] of parents) Object.assign(columns, await ops.writeParent(name, value, {}));
      const row = (await ops.insertOne(columns, this.model.visible))!;
      for (const [name, value] of children) await ops.writeChildren(name, value, row);
      return ops.reread(row, args);
    });
  }

  private async insertMany(args: CreateManyArgs, names?: string[]): Promise<{ count: number; rows: Node[] }> {
    const now = new Date();
    const rows = many(args.data ?? []).map((row) => withDefaults(this.model, row, now));
    if (!rows.length) return { count: 0, rows: [] };
    const conflict = args.skipDuplicates ? sql` on conflict do nothing` : sql``;
    const back = names && returning(this.model, names, false);
    const size = Math.max(1, Math.floor(MAX_PARAMS / this.model.columns.size));
    const out: Node[] = [];
    let count = 0;
    const run = async (session: Session): Promise<void> => {
      for (let i = 0; i < rows.length; i += size) {
        const chunk = rows.slice(i, i + size);
        const st = statement(insertSql(this.model, chunk, back ? sql`${conflict} returning ${back.list}` : conflict));
        if (back) out.push(...back.map(await session.rows(st, [])));
        else count += await session.affected(st, []);
      }
    };
    if (rows.length > size) await this.session.transaction(run);
    else await run(this.session);
    return { count: back ? out.length : count, rows: out };
  }

  async createMany(args: CreateManyArgs): Promise<{ count: number }> {
    const { count } = await this.insertMany(args);
    return { count };
  }

  async createManyAndReturn(args: CreateManyArgs): Promise<Node[]> {
    const { names } = this.returns(args);
    return (await this.insertMany(args, names)).rows;
  }

  /** @returns the updated rows' named columns, or without names how many there were. */
  private async updateRows(where: Node | undefined, data: Node, names: string[]): Promise<Node[]>;
  private async updateRows(where: Node | undefined, data: Node, names: undefined): Promise<number>;
  private async updateRows(where: Node | undefined, data: Node, names: string[] | undefined): Promise<Node[] | number> {
    const set = withUpdateTimes(this.model, data, new Date());
    const args = { where, data: set };
    const { plan, values } = compiled<Compiled<false>>(`update:${names?.join() ?? ''}`, this.model, args, (t) => {
      const back = names && returning(this.model, names, false);
      const filter = whereSql(this.model, this.model.table as Table, t.where);
      const query = sql`update ${this.model.table} set ${setSql(this.model, t.data!)}${filter ? sql` where ${filter}` : sql``}${back ? sql` returning ${back.list}` : sql``}`;
      return { statement: statement(query), map: back ? back.map : () => [] };
    });
    if (!names) return this.session.affected(plan.statement, values);
    return plan.map(await this.session.rows(plan.statement, values));
  }

  async update(args: Args): Promise<Node | null> {
    const op = `${this.model.label}.update`;
    const { columns, nested } = splitData(this.model, args.data ?? {});
    const { names, whole } = this.returns(args);
    if (!nested.length) {
      if (!hasValues(columns)) return (await this.read('findFirst', { ...selectOf(args), where: args.where }, true)) ?? raise(notFound(op));
      const [row] = await this.updateRows(args.where, columns, names);
      if (!row) throw notFound(op);
      return whole ? row : this.reread(row, args);
    }
    return this.session.transaction(async (tx) => {
      const ops = this.on(tx);
      const current = await ops.findFirst({ where: args.where });
      if (!current) throw notFound(op);
      const { parents, children } = ops.sides(nested);
      for (const [name, value] of parents) Object.assign(columns, await ops.writeParent(name, value, current));
      const key: Node = {};
      for (const name of this.model.primaryKey) key[name] = current[name];
      const [row] = await ops.updateRows(key, columns, this.model.visible);
      if (!row) throw notFound(op);
      for (const [name, value] of children) await ops.writeChildren(name, value, row);
      return ops.reread(row, args);
    });
  }

  async updateMany(args: Args): Promise<{ count: number }> {
    const { columns } = splitData(this.model, args.data ?? {});
    if (!hasValues(columns)) return { count: (await this.count({ where: args.where })) as number };
    return { count: await this.updateRows(args.where, columns, undefined) };
  }

  async updateManyAndReturn(args: Args): Promise<Node[]> {
    return this.updateRows(args.where, splitData(this.model, args.data ?? {}).columns, this.returns(args).names);
  }

  async upsert(args: Args): Promise<Node | null> {
    const key = flatWhere(this.model, args.where!);
    const create = splitData(this.model, args.create!);
    const update = splitData(this.model, args.update!);
    const { names, whole } = this.returns(args);
    const fields = Object.keys(key);
    const direct =
      !create.nested.length &&
      !update.nested.length &&
      fields.every((name) => {
        const column = this.model.columns.get(name);
        return column && key[name] !== null && !isPlain(key[name]) && sameValue(key[name], create.columns[name]);
      });
    if (!direct) {
      return this.session.transaction(async (tx) => {
        const ops = this.on(tx);
        const found = await ops.findFirst({ where: args.where, select: Object.fromEntries(this.model.primaryKey.map((n) => [n, true])) });
        return found
          ? ops.update({ ...selectOf(args), where: found, data: args.update })
          : ops.create({ ...selectOf(args), data: args.create });
      });
    }
    if (!hasValues(update.columns)) {
      // Nothing to change when it exists: look first, so the usual case writes nothing.
      const found = await this.read('findFirst', { ...selectOf(args), where: args.where }, true);
      if (found) return found;
      const row = await this.insertOne(create.columns, names, { key: `nothing:${fields.join()}`, sql: () => sql` on conflict (${targets(this.model, fields)}) do nothing` });
      if (row) return whole ? row : this.reread(row, args);
      return this.read('findFirst', { ...selectOf(args), where: args.where }, true);
    }
    const now = new Date();
    const data = withDefaults(this.model, create.columns, now);
    const set = withUpdateTimes(this.model, update.columns, now);
    const { plan, values } = compiled<Compiled<true>>(`upsert:${names.join()}:${fields.join()}`, this.model, { create: data, update: set }, (t) => {
      const back = returning(this.model, names, true);
      const conflict = sql` on conflict (${targets(this.model, fields)}) do update set ${setSql(this.model, t.update!)} returning ${back.list}`;
      return { statement: statement(insertSql(this.model, [t.create!], conflict)), map: back.map };
    });
    const row = plan.map(await this.session.rows(plan.statement, values))!;
    return whole ? row : this.reread(row, args);
  }

  private async deleteRows(where: Node | undefined, names: string[]): Promise<Node[]>;
  private async deleteRows(where: Node | undefined, names: undefined): Promise<number>;
  private async deleteRows(where: Node | undefined, names: string[] | undefined): Promise<Node[] | number> {
    const { plan, values } = compiled<Compiled<false>>(`delete:${names?.join() ?? ''}`, this.model, { where }, (t) => {
      const back = names && returning(this.model, names, false);
      const filter = whereSql(this.model, this.model.table as Table, t.where);
      const query = sql`delete from ${this.model.table}${filter ? sql` where ${filter}` : sql``}${back ? sql` returning ${back.list}` : sql``}`;
      return { statement: statement(query), map: back ? back.map : () => [] };
    });
    if (!names) return this.session.affected(plan.statement, values);
    return plan.map(await this.session.rows(plan.statement, values));
  }

  async delete(args: Args): Promise<Node> {
    const op = `${this.model.label}.delete`;
    const { names, whole } = this.returns(args);
    if (whole) {
      const [row] = await this.deleteRows(args.where, names);
      return row ?? raise(notFound(op));
    }
    return this.session.transaction(async (tx) => {
      const ops = this.on(tx);
      const row = await ops.read('findFirst', { ...selectOf(args), where: args.where }, true);
      if (!row) throw notFound(op);
      await ops.deleteRows(args.where, undefined);
      return row;
    });
  }

  async deleteMany(args: Args = {}): Promise<{ count: number }> {
    return { count: await this.deleteRows(args.where, undefined) };
  }

  /* ── Nested writes ── */

  sides(nested: [string, Node][]): { parents: [string, Node][]; children: [string, Node][] } {
    const owns = ([name]: [string, Node]): boolean => this.model.relations.get(name)!.owns;
    return { parents: nested.filter(owns), children: nested.filter((one) => !owns(one)) };
  }

  /** The other side of a foreign key this row holds. @returns the key's columns to store on this row. */
  async writeParent(name: string, value: Node, current: Node): Promise<Node> {
    const relation = this.model.relations.get(name)!;
    const target = this.on(this.session, relation.target);
    const keys = (row: Node): Node => Object.fromEntries(relation.from.map((from, i) => [from, row[relation.to[i]!]]));
    const linked = Object.fromEntries(relation.to.map((to, i) => [to, current[relation.from[i]!]]));
    for (const [op, asked] of Object.entries(value)) {
      if (asked === undefined) continue;
      const arg = asked as Args;
      if (op === 'create') return keys((await target.create({ data: arg }))!);
      if (op === 'connect') {
        const where = flatWhere(target.model, arg);
        if (relation.to.every((to) => where[to] !== undefined) && Object.keys(where).length === relation.to.length) return keys(where);
        return keys((await target.findFirst({ where: arg })) ?? raise(notFound(`${this.model.label}.${name}`)));
      }
      if (op === 'connectOrCreate')
        return keys((await target.findFirst({ where: arg.where })) ?? (await target.create({ data: arg.create }))!);
      if (op === 'disconnect') return asked === false ? {} : Object.fromEntries(relation.from.map((from) => [from, null]));
      if (op === 'update') {
        await target.update({ where: linked, data: updateOf(arg) });
        return {};
      }
      if (op === 'upsert') {
        const exists = Object.values(linked).every((v) => v !== null && v !== undefined);
        if (exists) await target.update({ where: linked, data: arg.update });
        else return keys((await target.create({ data: arg.create }))!);
        return {};
      }
      if (op === 'delete') {
        // The key must be let go before the row it names is.
        await this.updateRows(pick(current, this.model.primaryKey), Object.fromEntries(relation.from.map((f) => [f, null])), undefined);
        await target.delete({ where: linked });
        return {};
      }
      throw new Error(`${this.model.label}.${name}: unknown nested write "${op}"`);
    }
    return {};
  }

  /** Rows that hold a foreign key to this one. */
  async writeChildren(name: string, value: Node, row: Node): Promise<void> {
    const relation = this.model.relations.get(name)!;
    const target = this.on(this.session, relation.target);
    const link = Object.fromEntries(relation.to.map((to, i) => [to, row[relation.from[i]!]]));
    const free = Object.fromEntries(relation.to.map((to) => [to, null]));
    const within = (where: Node | undefined): Node => ({ AND: [link, where ?? {}] });
    for (const [op, arg] of Object.entries(value)) {
      if (arg === undefined) continue;
      const list = many(arg as Args | Args[]);
      switch (op) {
        case 'create':
          for (const one of list) await target.create({ data: { ...one, ...link } });
          break;
        case 'createMany':
          await target.createMany({ ...arg, data: many((arg as CreateManyArgs).data!).map((one) => ({ ...one, ...link })) });
          break;
        case 'connect':
          for (const where of list) await target.update({ where, data: link });
          break;
        case 'connectOrCreate':
          for (const one of list) {
            const found = await target.findFirst({ where: one.where });
            if (found) await target.update({ where: pick(found, target.model.primaryKey), data: link });
            else await target.create({ data: { ...one.create, ...link } });
          }
          break;
        case 'set':
          await target.updateMany({ where: link, data: free });
          for (const where of list) await target.update({ where, data: link });
          break;
        case 'disconnect':
          if (arg === true) await target.updateMany({ where: link, data: free });
          else if (arg) for (const where of list) await target.updateMany({ where: within(where), data: free });
          break;
        case 'update':
          if (!relation.many) await target.update({ where: link, data: updateOf(list[0]!) });
          else for (const one of list) await target.update({ where: within(one.where), data: one.data });
          break;
        case 'updateMany':
          for (const one of list) await target.updateMany({ where: within(one.where), data: one.data });
          break;
        case 'upsert':
          for (const one of list) {
            const found = await target.findFirst({ where: within(one.where) });
            if (found) await target.update({ where: pick(found, target.model.primaryKey), data: one.update });
            else await target.create({ data: { ...one.create, ...link } });
          }
          break;
        case 'delete':
          if (arg === true) await target.delete({ where: link });
          else if (arg) for (const where of list) await target.delete({ where: within(where) });
          break;
        case 'deleteMany':
          for (const where of list) await target.deleteMany({ where: within(where) });
          break;
        default:
          throw new Error(`${this.model.label}.${name}: unknown nested write "${op}"`);
      }
    }
  }

  /** Runs an operation by name, with its errors named after it. */
  run(op: string, args: Args | undefined): Promise<unknown> {
    const ops = this as unknown as Record<string, (args: Args | undefined) => Promise<unknown>>;
    return rethrow(`${this.model.label}.${op}`, () => ops[op]!(args ?? undefined));
  }
}

const raise = (error: Error): never => {
  throw error;
};
const pick = (row: Node, names: string[]): Node => Object.fromEntries(names.map((n) => [n, row[n]]));
const targets = (model: ModelMeta, fields: string[]): SQL => sql.join(fields.map((f) => identifier(model.columns.get(f)!)), sql`, `);
const sameValue = (a: unknown, b: unknown): boolean =>
  a === b || (a instanceof Date && b instanceof Date && a.getTime() === b.getTime());

function flipOrder(model: ModelMeta, orderBy: Args['orderBy']): Node[] {
  const flip = (value: unknown): unknown => {
    if (value === 'asc') return 'desc';
    if (value === 'desc') return 'asc';
    return Object.fromEntries(
      Object.entries(value as Node).map(([k, v]) => [k, k === 'nulls' ? (v === 'first' ? 'last' : 'first') : flip(v)]),
    );
  };
  if (!orderBy) return model.primaryKey.map((name) => ({ [name]: 'desc' }));
  return many(orderBy).map(flip) as Node[];
}

/* ── Aggregates ──────────────────────────────────────────────────────────── */

interface Pick {
  path: string[];
  sql: SQL;
  decode: (value: string) => unknown;
}

const FUNCTIONS: Record<string, SQL> = { _count: sql`count`, _sum: sql`sum`, _avg: sql`avg`, _min: sql`min`, _max: sql`max` };

function decoderOf(column: ColumnMeta): (value: string) => unknown {
  const isAsIs = isNoop(column.column.mapFromDriverValue);
  const codec = dialect.codecs.get(column.column as never, 'normalize') as ((v: unknown, d?: number) => unknown) | undefined;
  const { dimensions } = column.column;
  return (value) => {
    const normal = codec ? codec(value, dimensions) : value;
    return isAsIs ? normal : column.column.mapFromDriverValue(normal);
  };
}

function aggregateOf(model: ModelMeta, table: Table, fn: string, name: string): Omit<Pick, 'path'> {
  const column = model.columns.get(name)!;
  const target = sql`${FUNCTIONS[fn]}(${table[name]})`;
  if (fn === '_count') return { sql: target, decode: Number };
  if (fn === '_min' || fn === '_max') return { sql: target, decode: decoderOf(column) };
  if (column.kind === 'decimal') return { sql: target, decode: (v) => v };
  if (fn === '_sum' && column.kind === 'bigint') return { sql: target, decode: BigInt };
  return { sql: target, decode: Number };
}

function aggregates(model: ModelMeta, args: Template, table: Table): Pick[] {
  const out: Pick[] = [];
  for (const fn of Object.keys(FUNCTIONS)) {
    const wanted = args[fn];
    if (!wanted) continue;
    if (wanted === true) {
      out.push({ path: [fn], sql: sql`count(*)`, decode: Number });
      continue;
    }
    for (const [name, isWanted] of Object.entries(wanted as Node)) {
      if (!isWanted) continue;
      if (name === '_all') out.push({ path: [fn, name], sql: sql`count(*)`, decode: Number });
      else out.push({ path: [fn, name], ...aggregateOf(model, table, fn, name) });
    }
  }
  return out;
}

function assemble(picks: Pick[], row: unknown[], out: Node): Node {
  picks.forEach(({ path, decode }, i) => {
    const value = row[i] === null ? null : decode(row[i] as string);
    if (path.length === 1) out[path[0]!] = value;
    else ((out[path[0]!] ??= {}) as Node)[path[1]!] = value;
  });
  return out;
}

function havingSql(model: ModelMeta, table: Table, node: Node): SQL | undefined {
  const parts: SQL[] = [];
  for (const [key, value] of Object.entries(node)) {
    if (key === 'AND' || key === 'OR' || key === 'NOT') {
      const inner = many(value as Node | Node[]).map((one) => havingSql(model, table, one)).filter(Boolean) as SQL[];
      if (!inner.length) continue;
      if (key === 'NOT') parts.push(...inner.map((one) => sql`not (${one})`));
      else parts.push(sql`(${sql.join(inner, key === 'OR' ? sql` or ` : sql` and `)})`);
      continue;
    }
    const column = model.columns.get(key)!;
    if (value instanceof Slot || !isPlain(value)) {
      parts.push(compare(table[key]!, (v) => v, value)!);
      continue;
    }
    const { rest, own } = splitHaving(value);
    if (Object.keys(own).length) parts.push(compare(table[key]!, (v) => v, own)!);
    for (const [fn, filter] of Object.entries(rest)) parts.push(compare(aggregateOf(model, table, fn, column.name).sql, (v) => v, filter)!);
  }
  return parts.length ? sql.join(parts, sql` and `) : undefined;
}

function splitHaving(value: Node): { rest: Node; own: Node } {
  const rest: Node = {};
  const own: Node = {};
  for (const [key, one] of Object.entries(value)) (key in FUNCTIONS ? rest : own)[key] = one;
  return { rest, own };
}

function groupOrder(model: ModelMeta, table: Table, orderBy: Template['orderBy']): SQL[] {
  const out: SQL[] = [];
  for (const one of many(orderBy ?? [])) {
    for (const [key, value] of Object.entries(one)) {
      if (!(key in FUNCTIONS)) {
        out.push(...orderSql(table, orderKeys(model, { [key]: value })));
        continue;
      }
      for (const [name, direction] of Object.entries(value as Node)) {
        const target = name === '_all' ? sql`count(*)` : aggregateOf(model, table, key, name).sql;
        out.push(sql`${target} ${direction === 'desc' ? sql`desc` : sql`asc`}`);
      }
    }
  }
  return out;
}

