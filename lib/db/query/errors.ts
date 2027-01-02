/** The database errors callers handle, by the code each has had on this site. */
export type DbErrorCode =
  | 'P1001'
  | 'P2000'
  | 'P2002'
  | 'P2003'
  | 'P2010'
  | 'P2011'
  | 'P2021'
  | 'P2022'
  | 'P2024'
  | 'P2025'
  | 'P2028'
  | 'P2034';

const BRAND = Symbol.for('rmh.db.DbError');
/** `instanceof` goes by a mark, since the build holds two copies of this module (lib/db/json.ts). */
export class DbError extends Error {
  readonly [BRAND] = true;
  static [Symbol.hasInstance](value: unknown): boolean {
    return typeof value === 'object' && value !== null && BRAND in value;
  }
  readonly code: string;
  readonly meta: Record<string, unknown> | undefined;
  constructor(message: string, info: { code: string; meta?: Record<string, unknown>; cause?: unknown }) {
    super(message, info.cause === undefined ? undefined : { cause: info.cause });
    this.name = 'DbError';
    this.code = info.code;
    this.meta = info.meta;
  }
}

/**
 * Whether a write lost to a unique index: a duplicate, or the second of two simultaneous requests. A raw query keeps
 * the SQLSTATE in `meta` (see `toDbError`), so both forms count. It goes by the code alone, not by `DbError`.
 */
export function isUniqueViolation(error: unknown): boolean {
  if (typeof error !== 'object' || error === null) return false;
  const { code, meta } = error as { code?: unknown; meta?: { code?: unknown } };
  return code === 'P2002' || (code === 'P2010' && meta?.code === '23505');
}

/** Postgres SQLSTATE to our code. */
const BY_SQLSTATE: Record<string, DbErrorCode> = {
  '22001': 'P2000',
  '23505': 'P2002',
  '23503': 'P2003',
  '23502': 'P2011',
  '42P01': 'P2021',
  '42703': 'P2022',
  '40001': 'P2034',
  '40P01': 'P2034',
};

const UNREACHABLE = new Set(['ECONNREFUSED', 'ENOTFOUND', 'ETIMEDOUT', 'ECONNRESET', 'EHOSTUNREACH', '57P01', '57P03']);

interface PgError extends Error {
  code?: string;
  detail?: string;
  table?: string;
  column?: string;
  constraint?: string;
}

/** The column names in Postgres's `Key (a, "b")=(…) already exists.` */
function keyColumns(detail: string | undefined): string[] | undefined {
  const list = detail && /^Key \((.+?)\)=/.exec(detail)?.[1];
  return list ? list.split(', ').map((name) => name.replace(/^"|"$/g, '')) : undefined;
}

export function toDbError(error: unknown, op: string): unknown {
  if (!(error instanceof Error) || error instanceof DbError) return error;
  const pg = error as PgError;
  const state = pg.code ?? '';
  if (UNREACHABLE.has(state)) return new DbError(`${op}: cannot reach the database`, { code: 'P1001', cause: error });
  if (/timeout exceeded when trying to connect/.test(pg.message))
    return new DbError(`${op}: no database connection was free in time`, { code: 'P2024', cause: error });
  // A raw query reports the SQLSTATE itself, whatever it is.
  if (op.startsWith('raw.') && /^[0-9A-Z]{5}$/.test(state))
    return new DbError(`${op}: ${pg.message}`, {
      code: BY_SQLSTATE[state] === 'P2034' ? 'P2034' : 'P2010',
      meta: { code: state, message: pg.message },
      cause: error,
    });
  const code = BY_SQLSTATE[state];
  if (!code) return error;
  const target = keyColumns(pg.detail) ?? (pg.column ? [pg.column] : undefined);
  return new DbError(`${op}: ${pg.message}`, {
    code,
    meta: { modelName: op.split('.')[0], target, constraint: pg.constraint, table: pg.table },
    cause: error,
  });
}

export const notFound = (op: string, what = 'no record matched'): DbError =>
  new DbError(`${op}: ${what}`, { code: 'P2025', meta: { cause: what } });
