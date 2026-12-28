/** Runs compiled statements on a pool or inside a transaction. */
import { createHash } from 'node:crypto';
import { type DriverValueEncoder, Param, Placeholder, type SQL, sql } from 'drizzle-orm';
import { nodePgCodecs } from 'drizzle-orm/node-postgres/codecs';
import { nodePgRawTextTypes } from 'drizzle-orm/node-postgres/session';
import { PgDialect } from 'drizzle-orm/pg-core';
import pg, { type Pool, type PoolClient, type QueryResult } from 'pg';
import { DbError, toDbError } from './errors';

export const dialect = new PgDialect({ useJitMappers: true, codecs: nodePgCodecs });

/** A statement's text with where each parameter comes from. */
export interface Statement {
  text: string;
  /** A slot to read from the call's values, encoded, or a value fixed in the statement. */
  params: ({ slot: number; encode: (value: unknown) => unknown } | { value: unknown })[];
  name: string;
  uses: number;
  prepared: boolean;
}

/**
 * Preparing a statement saves Postgres parsing and planning it, most of the time of a small read. Each one also costs
 * memory on every connection, so only statements that keep coming back are prepared, and only this many.
 */
const PREPARE_AFTER = 20;
const PREPARE_LIMIT = 250;
/** "cached plan must not change result type" */
const PLAN_CHANGED = '0A000';
/** The connection does not have the statement, or has one of that name already. */
const LOST_STATEMENT: ReadonlySet<string> = new Set(['26000', '42P05']);
let preparedCount = 0;

/** A parameter that is a `Slot`'s place (`bind`, sql.ts). Drizzle hides a placeholder's name from its types. */
const isPlace = (param: unknown): param is { value: { name: string }; encoder: DriverValueEncoder<unknown, unknown> } =>
  param instanceof Param && param.value instanceof Placeholder;

export function statement(query: SQL): Statement {
  const { sql: text, params } = dialect.sqlToQuery(query);
  return {
    text,
    name: createHash('sha1').update(text).digest('base64url'),
    uses: 0,
    prepared: false,
    params: params.map((param) =>
      isPlace(param) ? { slot: Number(param.value.name), encode: param.encoder.mapToDriverValue } : { value: param },
    ),
  };
}

const bindValues = (st: Statement, values: readonly unknown[]): unknown[] =>
  st.params.map((p) => {
    if ('value' in p) return p.value;
    const value = values[p.slot];
    return value === null || value === undefined ? null : p.encode(value);
  });

/* ── Result types ────────────────────────────────────────────────────────── */

const text = (value: string): string => value;

const utc = (value: string): Date => new Date(`${value.replace(' ', 'T')}Z`);
const zoned = (value: string): Date => new Date(value.replace(' ', 'T').replace(/([+-]\d\d)$/, '$1:00'));
const { builtins } = pg.types;
const parseTexts = pg.types.getTypeParser(1009 as never) as unknown as (value: string) => (string | null)[];
const listOf = (parse: (value: string) => unknown) => (value: string) =>
  parseTexts(value).map((one) => (one === null ? null : parse(one)));
/** Raw SQL has no columns to decode by, so by type: integers of 8 bytes as `bigint`, times as `Date` in UTC. */
const RAW_PARSERS = new Map<number, (value: string) => unknown>([
  [builtins.INT8, BigInt],
  [1016, listOf(BigInt)],
  [builtins.DATE, (value) => new Date(`${value}T00:00:00.000Z`)],
  [builtins.TIMESTAMP, utc],
  [1115, listOf(utc)],
  [builtins.TIMESTAMPTZ, zoned],
  [1185, listOf(zoned)],
  [builtins.NUMERIC, text],
]);
const byType = {
  getTypeParser: (oid: number, format?: 'text' | 'binary') =>
    (format !== 'binary' && RAW_PARSERS.get(oid)) || pg.types.getTypeParser(oid, format as 'text'),
};

/** What a value is sent as in raw SQL, where no column says. */
export function rawParam(value: unknown): unknown {
  if (value instanceof Date) return value.toISOString().replace('T', ' ').replace('Z', '');
  if (Array.isArray(value)) return value.map(rawParam);
  if (typeof value === 'bigint') return value.toString();
  if (value === undefined) return null;
  return value;
}

/* ── Sessions ────────────────────────────────────────────────────────────── */

export interface Session {
  /** Rows as arrays of text, for a compiled statement's mapper. */
  rows(st: Statement, values: readonly unknown[]): Promise<unknown[][]>;
  affected(st: Statement, values: readonly unknown[]): Promise<number>;
  raw(text: string, values: readonly unknown[]): Promise<QueryResult>;
  transaction<T>(run: (tx: TxSession) => Promise<T>, options?: TxOptions): Promise<T>;
}

export interface TxOptions {
  /** How long to wait for a connection, in ms. */
  maxWait?: number;
  /** How long the transaction may take, in ms, before it is rolled back. */
  timeout?: number;
  isolationLevel?: 'ReadUncommitted' | 'ReadCommitted' | 'RepeatableRead' | 'Serializable';
}

const DEFAULT_MAX_WAIT_MS = 2_000;
const DEFAULT_TIMEOUT_MS = 5_000;
const LEVELS = {
  ReadUncommitted: 'read uncommitted',
  ReadCommitted: 'read committed',
  RepeatableRead: 'repeatable read',
  Serializable: 'serializable',
};

export interface SessionOptions {
  /**
   * Keep each statement prepared on its connection, so Postgres parses it once. Off behind a pooler that shares
   * connections between transactions and does not track prepared statements itself.
   */
  prepare: boolean;
}

/** Ports a transaction-mode pooler conventionally listens on. */
export const POOLER_PORTS: ReadonlySet<string> = new Set(['6432', '5433']);

/** Whether to prepare statements on this database: `DATABASE_PREPARE` says, or else unless it looks like a pooler. */
export function canPrepare(connectionString: string): boolean {
  const asked = process.env.DATABASE_PREPARE;
  if (asked) return asked !== '0' && asked !== 'false';
  try {
    return !POOLER_PORTS.has(new URL(connectionString).port);
  } catch {
    return false;
  }
}

abstract class Base implements Session {
  constructor(protected readonly options: SessionOptions) {}
  protected abstract query(config: object): Promise<QueryResult>;

  private nameOf(st: Statement): string | undefined {
    if (!this.options.prepare) return undefined;
    if (!st.prepared && ++st.uses > PREPARE_AFTER && preparedCount < PREPARE_LIMIT) {
      st.prepared = true;
      preparedCount++;
    }
    return st.prepared ? st.name : undefined;
  }

  /** Whether a failed statement can be sent again: not inside a transaction, which the failure has aborted. */
  protected readonly canRetry: boolean = false;

  private async run(st: Statement, values: readonly unknown[], how: object): Promise<QueryResult> {
    const name = this.nameOf(st);
    const config = { ...how, text: st.text, values: bindValues(st, values) };
    try {
      return await this.query({ ...config, name });
    } catch (error) {
      const code = (error as { code?: string }).code ?? '';
      if (!name || !(code === PLAN_CHANGED || LOST_STATEMENT.has(code))) throw error;
      // A migration changed a column under the plan: prepare it again, under a name no connection has yet.
      if (code === PLAN_CHANGED && st.name === name) st.name = `${name}+`;
      // A pooler hands the connection to others between transactions: stop preparing.
      if (LOST_STATEMENT.has(code)) this.options.prepare = false;
      if (!this.canRetry) throw error;
      return this.query({ ...config, name: this.nameOf(st) });
    }
  }

  async rows(st: Statement, values: readonly unknown[]): Promise<unknown[][]> {
    return (await this.run(st, values, { rowMode: 'array', types: nodePgRawTextTypes })).rows;
  }

  async affected(st: Statement, values: readonly unknown[]): Promise<number> {
    return (await this.run(st, values, {})).rowCount ?? 0;
  }

  raw(queryText: string, values: readonly unknown[]): Promise<QueryResult> {
    return this.query({ text: queryText, values: values.map(rawParam), types: byType });
  }

  abstract transaction<T>(run: (tx: TxSession) => Promise<T>, options?: TxOptions): Promise<T>;
}

export class PoolSession extends Base {
  protected override readonly canRetry = true;

  constructor(
    readonly pool: Pool,
    options: SessionOptions,
  ) {
    super(options);
  }

  protected query(config: object): Promise<QueryResult> {
    return this.pool.query(config as never) as unknown as Promise<QueryResult>;
  }

  private async connect(maxWait: number): Promise<PoolClient> {
    let timer: NodeJS.Timeout | undefined;
    let late = false;
    const client = this.pool.connect();
    const expired = new Promise<never>((_, reject) => {
      timer = setTimeout(() => {
        late = true;
        reject(new DbError(`No database connection was free in ${maxWait} ms to start a transaction`, { code: 'P2028' }));
      }, maxWait);
    });
    client.then(
      (c) => late && c.release(),
      () => {}, // The race below reports it.
    );
    try {
      return await Promise.race([client, expired]);
    } finally {
      clearTimeout(timer);
    }
  }

  async transaction<T>(run: (tx: TxSession) => Promise<T>, options: TxOptions = {}): Promise<T> {
    const client = await this.connect(options.maxWait ?? DEFAULT_MAX_WAIT_MS);
    let broken: Error | undefined;
    const onError = (error: Error): void => {
      broken ??= error;
    };
    client.on('error', onError);
    const tx = new TxSession(client, this.options);
    const limit = options.timeout ?? DEFAULT_TIMEOUT_MS;
    let timer: NodeJS.Timeout | undefined;
    try {
      const level = options.isolationLevel;
      await tx.control(level ? `begin isolation level ${LEVELS[level]}` : 'begin');
      const expired = new Promise<never>((_, reject) => {
        timer = setTimeout(() => {
          const error = new DbError(`The transaction took longer than its ${limit} ms and was rolled back`, { code: 'P2028' });
          tx.close(error);
          reject(error);
        }, limit);
      });
      const result = await Promise.race([run(tx), expired]);
      tx.close(new DbError('The transaction is already committed', { code: 'P2028' }));
      await tx.control('commit');
      return result;
    } catch (error) {
      tx.close(new DbError('The transaction is already rolled back', { code: 'P2028' }));
      if (!broken) await tx.control('rollback').catch(onError);
      throw error;
    } finally {
      clearTimeout(timer);
      client.off('error', onError);
      client.release(broken);
    }
  }
}

const settled = (): void => {};

export class TxSession extends Base {
  private last: Promise<unknown> = Promise.resolve();
  private closed: Error | undefined;
  constructor(
    private readonly client: PoolClient,
    options: SessionOptions,
  ) {
    super(options);
  }

  close(reason: Error): void {
    this.closed ??= reason;
  }

  /** One statement at a time: a connection has one, and callers do `Promise.all` inside a transaction. */
  private enqueue<T>(run: () => Promise<T>): Promise<T> {
    const next = this.last.then(run, run);
    this.last = next.then(settled, settled);
    return next;
  }

  /** `begin`, `commit` and `rollback`, which run after whatever is under way. */
  control(command: string): Promise<unknown> {
    return this.enqueue(() => this.client.query(command));
  }

  protected query(config: object): Promise<QueryResult> {
    return this.enqueue(() => {
      if (this.closed) throw this.closed;
      return this.client.query(config as never) as unknown as Promise<QueryResult>;
    });
  }

  transaction<T>(run: (tx: TxSession) => Promise<T>): Promise<T> {
    return run(this);
  }
}

export async function rethrow<T>(op: string, run: () => Promise<T>): Promise<T> {
  try {
    return await run();
  } catch (error) {
    throw toDbError(error, op);
  }
}

export { sql };
