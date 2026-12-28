/**
 * The database client: `db.user.findMany(…)`, `db.$transaction(…)` and raw SQL, on Drizzle.
 *
 * An operation is lazy: it runs when awaited, so an array of them can be handed to `$transaction` and run in one.
 */
import type { Pool } from 'pg';
import { SQL } from 'drizzle-orm';
import { drizzle } from 'drizzle-orm/node-postgres';
import { relations } from '../schema/relations';
import { modelOf, modelNames } from './meta';
import { ModelOps } from './model';
import { sql as rawSql } from './raw';
import { dialect, PoolSession, rethrow, type Session, type TxOptions } from './session';
import type { Args } from './shape';
import type { Database } from './types';

export type Around = (op: { model: string | undefined; operation: string; args: unknown }, run: () => Promise<unknown>) => Promise<unknown>;

export interface ClientOptions {
  pool: Pool;
  /** Wraps every operation: metrics, budgets. */
  around?: Around;
  prepare?: boolean;
}

/** An operation that has not run yet. What it rejects with is a `DbError` or the driver's own `Error`. */
export class DbPromise<T> implements Promise<T> {
  readonly [Symbol.toStringTag] = 'DbPromise';
  private started: Promise<T> | undefined;
  constructor(private readonly start: (session?: Session) => Promise<T>) {}

  /** Runs it in the given session, for a batch transaction. */
  runIn(session: Session): Promise<T> {
    return (this.started ??= this.start(session));
  }
  private run(): Promise<T> {
    return (this.started ??= this.start());
  }
  then<A = T, B = never>(ok?: ((value: T) => A | PromiseLike<A>) | null, fail?: ((reason: Error) => B | PromiseLike<B>) | null): Promise<A | B> {
    return this.run().then(ok, fail);
  }
  catch<B = never>(fail?: ((reason: Error) => B | PromiseLike<B>) | null): Promise<T | B> {
    return this.run().catch(fail);
  }
  finally(done?: (() => void) | null): Promise<T> {
    return this.run().finally(done);
  }
}

const OPERATIONS = [
  'findMany',
  'findFirst',
  'findFirstOrThrow',
  'findUnique',
  'findUniqueOrThrow',
  'count',
  'aggregate',
  'groupBy',
  'create',
  'createMany',
  'createManyAndReturn',
  'update',
  'updateMany',
  'updateManyAndReturn',
  'upsert',
  'delete',
  'deleteMany',
] as const;

type Pending = { value: unknown; resolve: (row: unknown) => void; reject: (error: unknown) => void };

/** Joins `findUnique` calls made in the same tick into one query, so `Promise.all(ids.map(find))` is not N of them. */
class UniqueLoader {
  private readonly batches = new Map<string, Pending[]>();
  constructor(private readonly session: Session) {}

  load(model: string, args: Args): Promise<unknown> | undefined {
    const { where, ...select } = args;
    const fields = Object.keys(where ?? {}).filter((name) => where![name] !== undefined);
    const value = where?.[fields[0]!];
    if (fields.length !== 1 || (typeof value !== 'string' && typeof value !== 'number')) return undefined;
    if (!modelOf(model).columns.has(fields[0]!)) return undefined;
    // Two calls join only when they ask for exactly the same thing, values of nested filters included.
    const key = `${model}|${fields[0]}|${JSON.stringify(select, (_, v) => (typeof v === 'bigint' ? `${v}n` : v))}`;
    return new Promise((resolve, reject) => {
      const open = this.batches.get(key);
      if (open) {
        open.push({ value, resolve, reject });
        return;
      }
      const batch: Pending[] = [{ value, resolve, reject }];
      this.batches.set(key, batch);
      process.nextTick(() => {
        this.batches.delete(key);
        const ops = new ModelOps(model, this.session);
        if (batch.length === 1) void ops.findUnique(args).then(resolve, reject);
        else
          void ops.findUniqueBatch(fields[0]!, batch.map((b) => b.value), select).then(
            (rows) => batch.forEach((b, i) => b.resolve(rows[i])),
            (error) => batch.forEach((b) => b.reject(error)),
          );
      });
    });
  }
}

export type NativeDatabase = ReturnType<typeof drizzle<typeof relations, Pool>>;

class Client {
  constructor(
    private readonly session: Session,
    private readonly options: ClientOptions,
    private readonly inTransaction: boolean,
  ) {
    this.loader = new UniqueLoader(session);
  }
  private readonly loader: UniqueLoader;

  op<T>(model: string | undefined, operation: string, args: unknown, run: (session: Session) => Promise<T>): DbPromise<T> {
    const { around } = this.options;
    return new DbPromise<T>((session = this.session) =>
      around ? (around({ model, operation, args }, () => run(session)) as Promise<T>) : run(session),
    );
  }

  model(name: string): Record<string, (args?: Args) => DbPromise<unknown>> {
    const { label } = modelOf(name);
    const out: Record<string, (args?: Args) => DbPromise<unknown>> = {};
    for (const operation of OPERATIONS) {
      out[operation] = (args) =>
        this.op(label, operation, args, (session) => {
          if (operation === 'findUnique' && session === this.session) {
            const joined = this.loader.load(name, args!);
            if (joined) return rethrow(`${label}.${operation}`, () => joined);
          }
          return new ModelOps(name, session).run(operation, args);
        });
    }
    return out;
  }

  private raw<T>(operation: string, query: SQL, pickResult: (result: { rows: unknown[]; rowCount: number | null }) => T): DbPromise<T> {
    return this.op(undefined, operation, undefined, (session) =>
      rethrow(`raw.${operation}`, async () => {
        const { sql: text, params } = dialect.sqlToQuery(query);
        return pickResult(await session.raw(text, params));
      }),
    );
  }

  $queryRaw = (strings: TemplateStringsArray | SQL, ...values: unknown[]): DbPromise<unknown[]> =>
    this.raw('$queryRaw', strings instanceof SQL ? strings : rawSql(strings, ...values), (r) => r.rows);

  $executeRaw = (strings: TemplateStringsArray | SQL, ...values: unknown[]): DbPromise<number> =>
    this.raw('$executeRaw', strings instanceof SQL ? strings : rawSql(strings, ...values), (r) => r.rowCount ?? 0);

  $queryRawUnsafe = (text: string, ...values: unknown[]): DbPromise<unknown[]> =>
    this.op(undefined, '$queryRawUnsafe', undefined, (session) => rethrow('raw.$queryRawUnsafe', async () => (await session.raw(text, values)).rows));

  $executeRawUnsafe = (text: string, ...values: unknown[]): DbPromise<number> =>
    this.op(undefined, '$executeRawUnsafe', undefined, (session) =>
      rethrow('raw.$executeRawUnsafe', async () => (await session.raw(text, values)).rowCount ?? 0),
    );

  $transaction = (work: DbPromise<unknown>[] | ((tx: unknown) => Promise<unknown>), options?: TxOptions): Promise<unknown> =>
    rethrow('$transaction', () =>
      this.session.transaction(async (tx) => {
        if (typeof work === 'function') return work(this.inTransaction ? proxied(this) : proxied(new Client(tx, this.options, true)));
        const out: unknown[] = [];
        for (const one of work) out.push(await one.runIn(tx));
        return out;
      }, options),
    );

  private native: NativeDatabase | undefined;
  /** Drizzle's own query builder on the same pool, for what the operations above cannot say. */
  get $drizzle(): NativeDatabase {
    if (!(this.session instanceof PoolSession)) throw new Error('$drizzle is not available inside a transaction');
    const { around } = this.options;
    const pool = around
      ? Object.create(this.session.pool, {
          query: {
            value: (...args: unknown[]) =>
              around({ model: undefined, operation: '$drizzle', args: undefined }, () => (this.session as PoolSession).pool.query(...(args as [never]))),
          },
        })
      : this.session.pool;
    return (this.native ??= drizzle({ client: pool as Pool, relations, jit: true }));
  }

  $connect = async (): Promise<void> => {
    await this.session.raw('select 1', []);
  };

  $disconnect = async (): Promise<void> => {
    if (this.session instanceof PoolSession && !this.session.pool.ended) await this.session.pool.end();
  };
}

/** Models as properties, each made when first used. */
function proxied(client: Client): Database {
  const names = new Set(modelNames());
  const made: Record<string | symbol, unknown> = {};
  return new Proxy(made, {
    get(target, name) {
      if (name in target) return target[name];
      if (typeof name !== 'string') return undefined;
      if (name.startsWith('$')) return (client as unknown as Record<string, unknown>)[name];
      if (!names.has(name)) return undefined;
      return (target[name] = client.model(name));
    },
    has: (target, name) => name in target || (typeof name === 'string' && (names.has(name) || name.startsWith('$'))),
  }) as unknown as Database;
}

export function createClient(options: ClientOptions): Database {
  return proxied(new Client(new PoolSession(options.pool, { prepare: options.prepare ?? false }), options, false));
}
