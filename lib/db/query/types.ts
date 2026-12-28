/** The types of the client's calls and results, inferred from the Drizzle schema. */
import type { SQL } from 'drizzle-orm';
import type { InputJsonValue, JsonSentinel, JsonValue } from '../json';
import type { relations } from '../schema/relations';
import type { ChildKeys, Uniques } from '../schema/uniques';
import type { DbPromise, NativeDatabase } from './client';
import type { TxOptions } from './session';


type Schema = typeof relations;
export type Model = keyof Schema & keyof Uniques;
type Table<M extends Model> = Schema[M]['table'];
type Relations<M extends Model> = Schema[M]['relations'];
type RelationName<M extends Model> = keyof Relations<M> & string;
type Target<R> = R extends { targetTableName: infer N extends Model } ? N : never;
type IsMany<R> = R extends { relationType: 'many' } ? true : false;
type IsOptional<R> = R extends { optional: infer O } ? (false extends O ? (true extends O ? true : false) : true) : true;

/* ── Rows ────────────────────────────────────────────────────────────────── */

/** Columns only raw SQL reads (see `isHidden` in meta.ts). */
type Hidden<M extends Model> = M extends 'song'
  ? 'searchVector'
  : M extends 'rMHark'
    ? 'contentTsv'
    : M extends 'embedding'
      ? 'vector'
      : M extends 'bingoSet'
        ? 'public'
        : never;

type IsJson<V> = [JsonValue] extends [V] ? true : false;
/** A list that was never written reads as an empty one. */
type Read<V> = IsJson<V> extends true ? V : [Extract<V, readonly unknown[]>] extends [never] ? V : Exclude<V, null>;

export type Row<M extends Model> = {
  [K in Exclude<keyof Table<M>['$inferSelect'], Hidden<M>>]: Read<Table<M>['$inferSelect'][K]>;
};
export type Field<M extends Model> = keyof Row<M> & string;

/* ── Filters ─────────────────────────────────────────────────────────────── */

export type SortOrder = 'asc' | 'desc';
type Mode = 'default' | 'insensitive';
/** A date may be given as text; an integer id of 8 bytes as a number. */
type Given<V> = V extends Date ? Date | string : V extends bigint ? bigint | number : V extends Uint8Array ? Uint8Array : V;

interface Equality<V, N> {
  equals?: Given<V> | N;
  in?: readonly Given<V>[];
  notIn?: readonly Given<V>[];
}
interface Ordering<V> {
  lt?: Given<V>;
  lte?: Given<V>;
  gt?: Given<V>;
  gte?: Given<V>;
}
interface Text {
  contains?: string;
  startsWith?: string;
  endsWith?: string;
}
interface ScalarFilterOf<V, N> extends Equality<V, N>, Ordering<V> {
  not?: Given<V> | N | ScalarFilterOf<V, N>;
}
interface TextFilterOf<V, N> extends Equality<V, N>, Ordering<V>, Text {
  mode?: Mode;
  not?: V | N | TextFilterOf<V, N>;
}
interface BooleanFilterOf<N> {
  equals?: boolean | N;
  not?: boolean | N | BooleanFilterOf<N>;
}
interface ListFilterOf<E> {
  equals?: readonly Given<E>[] | null;
  has?: Given<E> | null;
  hasEvery?: readonly Given<E>[];
  hasSome?: readonly Given<E>[];
  isEmpty?: boolean;
}
export interface JsonFilter {
  path?: readonly string[];
  mode?: Mode;
  equals?: InputJsonValue | JsonSentinel;
  not?: InputJsonValue | JsonSentinel;
  string_contains?: string;
  string_starts_with?: string;
  string_ends_with?: string;
  array_contains?: InputJsonValue | null;
  array_starts_with?: InputJsonValue | null;
  array_ends_with?: InputJsonValue | null;
  lt?: InputJsonValue;
  lte?: InputJsonValue;
  gt?: InputJsonValue;
  gte?: InputJsonValue;
}
export type IntFilter = ScalarFilterOf<number, never>;

type Filter<V> =
  IsJson<V> extends true
    ? JsonFilter
    : [Extract<V, readonly unknown[]>] extends [never]
      ? [boolean] extends [V]
        ? boolean | Extract<V, null> | BooleanFilterOf<Extract<V, null>>
        : [Extract<V, string>] extends [never]
          ? Given<NonNullable<V>> | Extract<V, null> | ScalarFilterOf<NonNullable<V>, Extract<V, null>>
          : NonNullable<V> | Extract<V, null> | TextFilterOf<NonNullable<V>, Extract<V, null>>
      : ListFilterOf<NonNullable<V> extends readonly (infer E)[] ? E : never> | null;

type RelationFilter<R> =
  IsMany<R> extends true
    ? { some?: Where<Target<R>>; every?: Where<Target<R>>; none?: Where<Target<R>> }
    : Where<Target<R>> | null | { is?: Where<Target<R>> | null; isNot?: Where<Target<R>> | null };

export type Where<M extends Model> = {
  [K in keyof Table<M>['$inferSelect']]?: Filter<Table<M>['$inferSelect'][K]>;
} & { [K in keyof Relations<M>]?: RelationFilter<Relations<M>[K]> } & {
  AND?: Where<M> | Where<M>[];
  OR?: Where<M>[];
  NOT?: Where<M> | Where<M>[];
};

type KeyFields<M extends Model, K extends keyof Uniques[M]> = Uniques[M][K] extends readonly (infer F)[] ? F & Field<M> : never;
type KeyValues<M extends Model, F extends Field<M>> = { [P in F]: Given<NonNullable<Row<M>[P]>> };
/** `{ id: 'a' }`, or `{ userId_postId: { userId, postId } }` for a key of more than one column. */
type UniqueKey<M extends Model> = {
  [K in keyof Uniques[M]]: K extends Field<M> ? KeyValues<M, K> : { [P in K]: KeyValues<M, KeyFields<M, K>> };
}[keyof Uniques[M]];
type CompoundKeys<M extends Model> = {
  [K in Exclude<keyof Uniques[M], Field<M>>]?: KeyValues<M, KeyFields<M, K>>;
};
export type WhereUnique<M extends Model> = UniqueKey<M> & Where<M> & CompoundKeys<M>;

/* ── Selections ──────────────────────────────────────────────────────────── */

type CountSelect<M extends Model> = {
  [K in RelationName<M> as IsMany<Relations<M>[K]> extends true ? K : never]?:
    | boolean
    | { where?: Where<Target<Relations<M>[K]>> };
};
type RelationSelect<M extends Model> = {
  [K in keyof Relations<M>]?:
    | boolean
    | (IsMany<Relations<M>[K]> extends true ? FindArgs<Target<Relations<M>[K]>> : OneArgs<Target<Relations<M>[K]>>);
} & { _count?: boolean | { select?: CountSelect<M> } };

export type Select<M extends Model> = { [K in Field<M>]?: boolean } & RelationSelect<M>;
export type Include<M extends Model> = RelationSelect<M>;
export type Omits<M extends Model> = { [K in Field<M>]?: boolean };

interface Selection<M extends Model> {
  select?: Select<M> | null;
  include?: Include<M> | null;
  omit?: Omits<M> | null;
}
interface OneArgs<M extends Model> extends Selection<M> {
  where?: Where<M>;
}

type Sort<V> = SortOrder | (null extends V ? { sort: SortOrder; nulls?: 'first' | 'last' } : { sort: SortOrder });
export type OrderBy<M extends Model> = { [K in Field<M>]?: Sort<Row<M>[K]> } & {
  [K in keyof Relations<M>]?: IsMany<Relations<M>[K]> extends true
    ? { _count?: SortOrder }
    : OrderBy<Target<Relations<M>[K]>>;
};

export interface FindArgs<M extends Model> extends Selection<M> {
  where?: Where<M>;
  orderBy?: OrderBy<M> | OrderBy<M>[];
  cursor?: WhereUnique<M>;
  take?: number;
  skip?: number;
  distinct?: Field<M> | Field<M>[];
}

/* ── Results ─────────────────────────────────────────────────────────────── */

type Chosen<S> = { [K in keyof S as S[K] extends false | undefined | null ? never : K]: S[K] };
type Related<R, A> =
  IsMany<R> extends true
    ? Payload<Target<R>, A>[]
    : IsOptional<R> extends true
      ? Payload<Target<R>, A> | null
      : Payload<Target<R>, A>;
type Counts<M extends Model, A> = A extends { select: infer S }
  ? { [K in keyof Chosen<S>]: number }
  : { [K in RelationName<M> as IsMany<Relations<M>[K]> extends true ? K : never]: number };
// `S extends unknown` takes a conditional select, `cond ? {…} : {…}`, one side at a time.
type Picked<M extends Model, S> = S extends unknown
  ? {
      [K in keyof Chosen<S>]: K extends keyof Row<M>
        ? Row<M>[K]
        : K extends keyof Relations<M>
          ? Related<Relations<M>[K], S[K]>
          : K extends '_count'
            ? Counts<M, S[K]>
            : never;
    }
  : never;

/** What a call with these arguments returns for one row. */
export type Payload<M extends Model, A = unknown> = A extends { select: infer S extends object }
  ? Picked<M, S>
  : A extends { include: infer I extends object }
    ? Row<M> & Picked<M, I>
    : A extends { omit: infer O extends object }
      ? Omit<Row<M>, keyof { [K in keyof O as O[K] extends true ? K : never]: 1 }>
      : Row<M>;

/* ── Writes ──────────────────────────────────────────────────────────────── */

type Insert<M extends Model> = Table<M>['$inferInsert'];
type Input<V> =
  IsJson<V> extends true
    ? InputJsonValue | JsonSentinel | Extract<V, undefined>
    : [Extract<V, readonly unknown[]>] extends [never]
      ? V extends unknown
        ? Given<V>
        : never
      : NonNullable<V> extends readonly (infer E)[]
        ? readonly Given<E>[] | { set: readonly Given<E>[] } | undefined
        : never;
/** A row's own columns, for `createMany` and for a create that names its foreign keys. */
export type CreateRow<M extends Model> = {
  [K in keyof Insert<M> as Exclude<K, Hidden<M>>]: Input<Insert<M>[K]>;
};

type Number_<V> = V | { set?: V; increment?: Given<NonNullable<V>>; decrement?: Given<NonNullable<V>>; multiply?: Given<NonNullable<V>>; divide?: Given<NonNullable<V>> };
type Change<V> =
  IsJson<V> extends true
    ? InputJsonValue | JsonSentinel
    : [Extract<V, readonly unknown[]>] extends [never]
      ? [Extract<V, number | bigint>] extends [never]
        ? Given<V> | { set?: Given<V> }
        : Number_<Given<V>>
      : NonNullable<V> extends readonly (infer E)[]
        ? readonly Given<E>[] | { set?: readonly Given<E>[]; push?: Given<E> | readonly Given<E>[] }
        : never;
/** Changes to a row's own columns, for `updateMany` and `update`. */
export type UpdateRow<M extends Model> = {
  [K in Field<M>]?: Change<Table<M>['$inferSelect'][K]>;
};

type OneOrMany<T> = T | T[];
type ToOne<M extends Model, Held extends string> = {
  create?: ChildData<M, Held> | Data<M>;
  connect?: WhereUnique<M>;
  connectOrCreate?: { where: WhereUnique<M>; create: ChildData<M, Held> | Data<M> };
};
/** A child made with its parent, which gives it the key fields `Held`. */
type ChildData<M extends Model, Held extends string> =
  | (Omit<CreateRow<M>, Held> & { [K in Held]?: never } & Children<M> & Parents<M>)
  | CreateLinked<M>;
type HeldKeys<M extends Model, K> = M extends keyof ChildKeys
  ? K extends keyof ChildKeys[M]
    ? ChildKeys[M][K] & string
    : never
  : never;
type ToMany<M extends Model, Held extends string> = {
  create?: OneOrMany<ChildData<M, Held>>;
  createMany?: { data: OneOrMany<Omit<CreateRow<M>, Held>> | readonly Omit<CreateRow<M>, Held>[]; skipDuplicates?: boolean };
  connect?: OneOrMany<WhereUnique<M>>;
  connectOrCreate?: OneOrMany<{ where: WhereUnique<M>; create: ChildData<M, Held> }>;
};
type NestedCreate<R, Held extends string> = IsMany<R> extends true ? ToMany<Target<R>, Held> : ToOne<Target<R>, Held>;
type NestedUpdate<R, Held extends string> =
  IsMany<R> extends true
    ? ToMany<Target<R>, Held> & {
        set?: OneOrMany<WhereUnique<Target<R>>>;
        disconnect?: OneOrMany<WhereUnique<Target<R>>>;
        delete?: OneOrMany<WhereUnique<Target<R>>>;
        deleteMany?: OneOrMany<Where<Target<R>>>;
        update?: OneOrMany<{ where: WhereUnique<Target<R>>; data: Update<Target<R>> }>;
        updateMany?: OneOrMany<{ where: Where<Target<R>>; data: UpdateRow<Target<R>> }>;
        upsert?: OneOrMany<{ where: WhereUnique<Target<R>>; create: ChildData<Target<R>, Held>; update: Update<Target<R>> }>;
      }
    : ToOne<Target<R>, Held> & {
        disconnect?: boolean;
        delete?: boolean;
        update?: Update<Target<R>>;
        upsert?: { create: ChildData<Target<R>, Held> | Data<Target<R>>; update: Update<Target<R>> };
      };
type Children<M extends Model> = {
  [K in keyof Relations<M> as IsMany<Relations<M>[K]> extends true ? K : never]?: NestedCreate<Relations<M>[K], HeldKeys<M, K>>;
};
type Parents<M extends Model> = {
  [K in keyof Relations<M> as IsMany<Relations<M>[K]> extends true ? never : K]?: NestedCreate<Relations<M>[K], HeldKeys<M, K>>;
};
/** A row and what hangs from it. A foreign key may be named by its column or by `connect`; the database holds it to one. */
export type Create<M extends Model> = CreateRow<M> & Children<M> & Parents<M>;
/** The same for a row that names a parent by relation, so its key columns are left out. */
export type CreateLinked<M extends Model> = Partial<CreateRow<M>> &
  Children<M> &
  { [K in keyof Parents<M>]: Required<Pick<Parents<M>, K>> }[keyof Parents<M>] &
  Parents<M>;
export type Update<M extends Model> = UpdateRow<M> & { [K in keyof Relations<M>]?: NestedUpdate<Relations<M>[K], HeldKeys<M, K>> };

/* ── Aggregates ──────────────────────────────────────────────────────────── */

type NumericField<M extends Model> = {
  [K in Field<M>]: IsJson<Row<M>[K]> extends true ? never : [Extract<Row<M>[K], number | bigint>] extends [never] ? never : K;
}[Field<M>];
interface AggregateChoice<M extends Model> {
  _count?: true | ({ [K in Field<M>]?: boolean } & { _all?: boolean });
  _sum?: { [K in NumericField<M>]?: boolean };
  _avg?: { [K in NumericField<M>]?: boolean };
  _min?: { [K in Field<M>]?: boolean };
  _max?: { [K in Field<M>]?: boolean };
}
type Aggregated<M extends Model, A> = {
  [F in keyof A & keyof AggregateChoice<M>]: F extends '_count'
    ? A[F] extends true
      ? number
      : { [K in keyof Chosen<A[F]>]: number }
    : {
        [K in keyof Chosen<A[F]> & Field<M>]: F extends '_avg' ? number | null : Row<M>[K] | null;
      };
};
export interface AggregateArgs<M extends Model> extends AggregateChoice<M> {
  where?: Where<M>;
  orderBy?: OrderBy<M> | OrderBy<M>[];
  cursor?: WhereUnique<M>;
  take?: number;
  skip?: number;
}
export interface CountArgs<M extends Model> {
  where?: Where<M>;
  orderBy?: OrderBy<M> | OrderBy<M>[];
  cursor?: WhereUnique<M>;
  take?: number;
  skip?: number;
  select?: { [K in Field<M>]?: boolean } & { _all?: boolean };
}
export type Having<M extends Model> = {
  [K in Field<M>]?: Filter<Row<M>[K]> | { _count?: IntFilter; _sum?: ScalarFilterOf<number, null>; _avg?: ScalarFilterOf<number, null>; _min?: Filter<Row<M>[K]>; _max?: Filter<Row<M>[K]> };
} & { AND?: OneOrMany<Having<M>>; OR?: Having<M>[]; NOT?: OneOrMany<Having<M>> };
export type GroupOrder<M extends Model> = { [K in Field<M>]?: Sort<Row<M>[K]> } & {
  _count?: { [K in Field<M>]?: SortOrder } & { _all?: SortOrder };
  _sum?: { [K in Field<M>]?: SortOrder };
  _avg?: { [K in Field<M>]?: SortOrder };
  _min?: { [K in Field<M>]?: SortOrder };
  _max?: { [K in Field<M>]?: SortOrder };
};
export interface GroupByArgs<M extends Model> extends AggregateChoice<M> {
  by: Field<M> | readonly Field<M>[];
  where?: Where<M>;
  having?: Having<M>;
  orderBy?: OneOrMany<GroupOrder<M>>;
  take?: number;
  skip?: number;
}
type GroupRow<M extends Model, A> = (A extends { by: infer B }
  ? { [K in (B extends readonly (infer F)[] ? F : B) & Field<M>]: Row<M>[K] }
  : never) &
  Aggregated<M, A>;

/* ── The client ──────────────────────────────────────────────────────────── */

/** Unknown keys are errors, although the arguments' own type is inferred. */
type Exact<A, Shape> = { [K in keyof A]: K extends keyof Shape ? A[K] : never };
type Data<M extends Model> = Create<M> | CreateLinked<M>;

interface UniqueArgs<M extends Model> extends Selection<M> {
  where: WhereUnique<M>;
}
export interface CreateArgs<M extends Model> extends Selection<M> {
  data: Data<M>;
}
export interface UpdateArgs<M extends Model> extends UniqueArgs<M> {
  data: Update<M>;
}
export interface UpsertArgs<M extends Model> extends UniqueArgs<M> {
  create: Data<M>;
  update: Update<M>;
}
export interface CreateManyArgs<M extends Model> {
  data: OneOrMany<CreateRow<M>> | readonly CreateRow<M>[];
  skipDuplicates?: boolean;
}
export interface UpdateManyArgs<M extends Model> {
  where?: Where<M>;
  data: UpdateRow<M>;
}

export interface Delegate<M extends Model> {
  findMany<A extends FindArgs<M>>(args?: Exact<A, FindArgs<M>>): DbPromise<Payload<M, A>[]>;
  findFirst<A extends FindArgs<M>>(args?: Exact<A, FindArgs<M>>): DbPromise<Payload<M, A> | null>;
  findFirstOrThrow<A extends FindArgs<M>>(args?: Exact<A, FindArgs<M>>): DbPromise<Payload<M, A>>;
  findUnique<A extends UniqueArgs<M>>(args: Exact<A, UniqueArgs<M>>): DbPromise<Payload<M, A> | null>;
  findUniqueOrThrow<A extends UniqueArgs<M>>(args: Exact<A, UniqueArgs<M>>): DbPromise<Payload<M, A>>;
  create<A extends CreateArgs<M>>(args: Exact<A, CreateArgs<M>>): DbPromise<Payload<M, A>>;
  createMany(args: CreateManyArgs<M>): DbPromise<{ count: number }>;
  createManyAndReturn<A extends CreateManyArgs<M> & Selection<M>>(
    args: Exact<A, CreateManyArgs<M> & Selection<M>>,
  ): DbPromise<Payload<M, A>[]>;
  update<A extends UpdateArgs<M>>(args: Exact<A, UpdateArgs<M>>): DbPromise<Payload<M, A>>;
  updateMany(args: UpdateManyArgs<M>): DbPromise<{ count: number }>;
  updateManyAndReturn<A extends UpdateManyArgs<M> & Selection<M>>(
    args: Exact<A, UpdateManyArgs<M> & Selection<M>>,
  ): DbPromise<Payload<M, A>[]>;
  upsert<A extends UpsertArgs<M>>(args: Exact<A, UpsertArgs<M>>): DbPromise<Payload<M, A>>;
  delete<A extends UniqueArgs<M>>(args: Exact<A, UniqueArgs<M>>): DbPromise<Payload<M, A>>;
  deleteMany(args?: { where?: Where<M> }): DbPromise<{ count: number }>;
  count<A extends CountArgs<M>>(
    args?: Exact<A, CountArgs<M>>,
  ): DbPromise<A extends { select: infer S extends object } ? { [K in keyof Chosen<S>]: number } : number>;
  aggregate<A extends AggregateArgs<M>>(args: Exact<A, AggregateArgs<M>>): DbPromise<Aggregated<M, A>>;
  groupBy<const A extends GroupByArgs<M>>(args: Exact<A, GroupByArgs<M>>): DbPromise<GroupRow<M, A>[]>;
}

export type Models = { [M in Model]: Delegate<M> };

/** The client inside a transaction. */
export interface Tx extends Models {
  $queryRaw<T = unknown>(query: TemplateStringsArray | SQL, ...values: unknown[]): DbPromise<T>;
  $executeRaw(query: TemplateStringsArray | SQL, ...values: unknown[]): DbPromise<number>;
  $queryRawUnsafe<T = unknown>(query: string, ...values: unknown[]): DbPromise<T>;
  $executeRawUnsafe(query: string, ...values: unknown[]): DbPromise<number>;
}
type Settled<P extends readonly unknown[]> = { -readonly [K in keyof P]: Awaited<P[K]> };
export interface Database extends Tx {
  $transaction<P extends DbPromise<unknown>[]>(work: [...P], options?: TxOptions): Promise<Settled<P>>;
  $transaction<T>(work: (tx: Tx) => Promise<T>, options?: TxOptions): Promise<T>;
  /** Drizzle's own query builder on the same connections. */
  readonly $drizzle: NativeDatabase;
  $connect(): Promise<void>;
  $disconnect(): Promise<void>;
}

