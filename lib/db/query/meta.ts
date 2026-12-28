/** What the query compiler needs to know about a table, read once from the Drizzle schema. */
import { getColumns, getTableName, type Relation, SQL, type Column } from 'drizzle-orm';
import { getTableConfig, type PgColumn, type PgTable } from 'drizzle-orm/pg-core';
import { relations as schema } from '../schema/relations';

export interface RelationMeta {
  name: string;
  target: string;
  many: boolean;
  /** Field names on this side and, in the same order, on the target. */
  from: string[];
  to: string[];
  /** True when this side holds the foreign key. */
  owns: boolean;
}

export type Kind = 'date' | 'timestamp' | 'json' | 'bigint' | 'decimal' | 'bytes' | 'number' | 'other';

export interface ColumnMeta {
  name: string;
  column: PgColumn;
  kind: Kind;
  list: boolean;
  nullable: boolean;
  /** The database default is the clock; it is sent from here so one operation has one time. */
  now: boolean;
}

export interface ModelMeta {
  /** The accessor, `rMHark`. */
  name: string;
  /** The name in metrics and errors, `RMHark`. */
  label: string;
  table: PgTable & Record<string, PgColumn>;
  columns: Map<string, ColumnMeta>;
  /** Column names a read returns when it does not choose. */
  visible: string[];
  relations: Map<string, RelationMeta>;
  primaryKey: string[];
  /** Every unique key, the primary key first. */
  uniques: string[][];
  config: (typeof schema)[keyof typeof schema];
}

const models = new Map<string, ModelMeta>();

/** Columns only raw SQL reads. */
const isHidden = (table: string, column: Column): boolean =>
  /^(tsvector|vector)/.test(column.getSQLType()) ||
  // Kept for the previous release during a deploy (drizzle/20271223120000_bingo_set_sharing).
  (table === 'bingo_set' && column.name === 'public');

function kindOf(column: PgColumn): Kind {
  const type = column.getSQLType().replace(/\[\]$/, '');
  if (type === 'date') return 'date';
  if (type.startsWith('timestamp')) return 'timestamp';
  if (type === 'jsonb' || type === 'json') return 'json';
  if (type === 'bigint' || type === 'bigserial') return 'bigint';
  if (type.startsWith('numeric')) return 'decimal';
  if (type === 'bytea') return 'bytes';
  if (/^(integer|smallint|serial|double precision|real)$/.test(type)) return 'number';
  return 'other';
}

const isClock = (column: PgColumn): boolean =>
  column.default instanceof SQL && JSON.stringify(column.default.queryChunks).includes('CURRENT_TIMESTAMP');

export const modelNames = (): string[] => Object.keys(schema);

export function modelOf(name: string): ModelMeta {
  const known = models.get(name);
  if (known) return known;
  const config = (schema as Record<string, (typeof schema)[keyof typeof schema]>)[name];
  if (!config) throw new Error(`Unknown model "${name}"`);
  const table = config.table as unknown as ModelMeta['table'];
  const columns = new Map<string, ColumnMeta>();
  for (const [key, column] of Object.entries(getColumns(table))) {
    columns.set(key, {
      name: key,
      column,
      kind: kindOf(column),
      list: Boolean((column as { dimensions?: number }).dimensions),
      nullable: !column.notNull,
      now: isClock(column),
    });
  }
  const fieldOf = (cols: Map<string, ColumnMeta>, column: unknown): string => {
    for (const c of cols.values()) if (c.column.name === (column as Column).name) return c.name;
    throw new Error(`${name}: no field for a relation column`);
  };
  const keys = getTableConfig(table);
  const primaryKey = (keys.primaryKeys[0]?.columns ?? keys.columns.filter((c) => c.primary)).map((c) =>
    fieldOf(columns, c),
  );
  const meta: ModelMeta = {
    name,
    label: name[0]!.toUpperCase() + name.slice(1),
    table,
    columns,
    visible: [...columns.values()].filter((c) => !isHidden(getTableName(table), c.column)).map((c) => c.name),
    relations: new Map(),
    primaryKey,
    uniques: [
      primaryKey,
      ...keys.columns.filter((c) => c.isUnique).map((c) => [fieldOf(columns, c)]),
      ...keys.uniqueConstraints.map((u) => u.columns.map((c) => fieldOf(columns, c))),
      ...keys.indexes
        .filter((i) => i.config.unique && !i.config.where && i.config.columns.every((c) => 'name' in c))
        .map((i) => i.config.columns.map((c) => fieldOf(columns, c))),
    ],
    config,
  };
  models.set(name, meta);
  const foreign = new Set(keys.foreignKeys.map((fk) => fk.reference().columns.map((c) => c.name).join()));
  for (const [key, relation] of Object.entries<Relation>(config.relations)) {
    const targetColumns = new Map(
      Object.entries(getColumns(relation.targetTable as PgTable)).map(([k, column]) => [
        k,
        { name: k, column } as unknown as ColumnMeta,
      ]),
    );
    meta.relations.set(key, {
      name: key,
      target: relation.targetTableName,
      many: relation.relationType === 'many',
      from: relation.sourceColumns.map((c) => fieldOf(columns, c._.column)),
      to: relation.targetColumns.map((c) => fieldOf(targetColumns, c._.column)),
      owns:
        relation.relationType === 'one' &&
        foreign.has(relation.sourceColumns.map((c) => (c._.column as Column).name).join()),
    });
  }
  return meta;
}
