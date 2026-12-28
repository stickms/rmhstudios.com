/**
 * The schema as plain facts, for the tests that hold a column, an index or a delete rule in place. TEST-TIME ONLY, as
 * query-shape.ts is.
 *
 *     expect(columnOf('flashcard', 'kind')).toMatchObject({ type: 'text', nullable: false, default: 'basic' });
 *     expect(indexesOf('flashcard')).toContainEqual(expect.objectContaining({ columns: ['deckId', 'position'] }));
 *
 * A model is named by its accessor (`rMHark`) and a column by its field. What only a migration can say (a backfill, a
 * column a later one drops) is still read from `drizzle/`.
 */
import { getTableName, SQL } from 'drizzle-orm';
import { getTableConfig, type IndexedColumn, type PgTable } from 'drizzle-orm/pg-core';
import * as tables from './schema/tables';
import { type ColumnMeta, type ModelMeta, modelNames, modelOf } from './query/meta';
import { dialect } from './query/session';

export type DeleteRule = 'cascade' | 'restrict' | 'no action' | 'set null' | 'set default';

export interface ColumnFacts {
  /** The name in the database. */
  column: string;
  /** The Postgres type, `character varying(80)` as `varchar(80)`; a list ends in `[]`. */
  type: string;
  nullable: boolean;
  /** A literal, or the text of an SQL default; undefined with none. */
  default: unknown;
  /** True when every update that does not set it writes the clock (`updatedAt`). */
  touched: boolean;
}
export interface IndexFacts {
  name: string | undefined;
  /** Field names in order; an expression is its SQL text. */
  columns: string[];
  /** The fields sorted descending. */
  desc: string[];
  unique: boolean;
  /** A partial index's condition. */
  where: string | undefined;
}
export interface RelationFacts {
  name: string;
  target: string;
  many: boolean;
  /** This side's fields and, in the same order, the target's. */
  fields: string[];
  to: string[];
  /** What the database does with this row when the other one goes; undefined on the far side. */
  onDelete: DeleteRule | undefined;
}

const textOf = (query: SQL): string => dialect.sqlToQuery(query, 'indexes').sql;
const fieldOf = (model: ModelMeta, column: { name: string }): string =>
  [...model.columns.values()].find((c: ColumnMeta) => c.column.name === column.name)!.name;

/** Every model's accessor. */
export const modelsOf = modelNames;

/** The table a model is stored in. */
export const tableOf = (model: string): string => getTableName(modelOf(model).table);

export const columnNamesOf = (model: string): string[] => [...modelOf(model).columns.keys()];

/** One column's facts, or undefined when the model has no such field. */
export function columnOf(model: string, field: string): ColumnFacts | undefined {
  const meta = modelOf(model).columns.get(field);
  if (!meta) return undefined;
  const { column } = meta;
  const list = '[]'.repeat((column as { dimensions?: number }).dimensions ?? 0);
  return {
    column: column.name,
    type: column.getSQLType().replace(/(\[\])*$/, '') + list,
    nullable: meta.nullable,
    default: column.default instanceof SQL ? textOf(column.default) : column.default,
    touched: column.onUpdateFn !== undefined,
  };
}

/** Indexes and unique keys, the primary key among them. */
export function indexesOf(model: string): IndexFacts[] {
  const meta = modelOf(model);
  const config = getTableConfig(meta.table as PgTable);
  const keys = [
    { name: config.primaryKeys[0]?.getName(), columns: meta.primaryKey, desc: [], unique: true, where: undefined },
    ...config.columns
      .filter((c) => c.isUnique)
      .map((c) => ({ name: c.uniqueName, columns: [fieldOf(meta, c)], desc: [], unique: true, where: undefined })),
    ...config.uniqueConstraints.map((u) => ({
      name: u.getName(),
      columns: u.columns.map((c) => fieldOf(meta, c)),
      desc: [],
      unique: true,
      where: undefined,
    })),
  ];
  const indexes = config.indexes.map(({ config: index }) => ({
    name: index.name,
    columns: index.columns.map((c) => (c instanceof SQL ? textOf(c) : fieldOf(meta, c as { name: string }))),
    desc: index.columns
      .filter((c) => !(c instanceof SQL) && (c as IndexedColumn).indexConfig.order === 'desc')
      .map((c) => fieldOf(meta, c as { name: string })),
    unique: index.unique,
    where: index.where && textOf(index.where),
  }));
  return [...keys, ...indexes];
}

export function relationsOf(model: string): RelationFacts[] {
  const meta = modelOf(model);
  const foreign = getTableConfig(meta.table as PgTable).foreignKeys;
  return [...meta.relations.values()].map((relation) => {
    const key = relation.owns
      ? foreign.find(
          (fk) =>
            fk
              .reference()
              .columns.map((c) => fieldOf(meta, c))
              .join() === relation.from.join(),
        )
      : undefined;
    return {
      name: relation.name,
      target: relation.target,
      many: relation.many,
      fields: relation.from,
      to: relation.to,
      onDelete: key?.onDelete as DeleteRule | undefined,
    };
  });
}

/** An enum's labels, in order, by its type's name (`NotificationType`). */
export function enumOf(name: string): readonly string[] {
  const found = (tables as Record<string, unknown>)[`${name[0]!.toLowerCase()}${name.slice(1)}Enum`];
  if (!found) throw new Error(`no enum ${name} in the schema`);
  return (found as { enumValues: readonly string[] }).enumValues;
}
