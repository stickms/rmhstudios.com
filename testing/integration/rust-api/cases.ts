/** What a case of testing/integration/rust-api.test.ts says about an endpoint that Rust answers (docs/rust-api.md). */
import type pg from 'pg';

export type ReaderName = 'nobody' | 'member' | 'other' | 'admin' | 'banned';

/** Who is asking, for a case that needs their id. Every reader but `nobody` has a row in `user`. */
export type Ids = Record<Exclude<ReaderName, 'nobody'>, string>;

export interface World {
  db: pg.Pool;
  ids: Ids;
  /** What `seed` returned, by the name of the file it is in. */
  seeded: Record<string, string>;
}

export interface Case {
  /** `GET /api/things/$id`, as `endpoint(Method::GET, "/api/things/$id", …)` has it. */
  endpoint: string;
  /**
   * The addresses to ask, or what makes them: the plain one, every filter and page, one that finds nothing, and every
   * way to be wrong. Each is asked by every reader.
   */
  paths: string[] | ((world: World) => string[]);
  /** For a write: the bodies to send to each path, wrong ones too. A text is sent as it is. */
  bodies?: unknown[] | ((world: World) => unknown[]);
  /** What else a request may carry: each path is also asked with each of these. */
  headers?: (world: World) => Record<string, string>[];
  /**
   * For a write: send each request twice at the same moment. The two answers are compared in either order, so both
   * must end the same way whichever came first.
   */
  together?: true;
  /** Run before each request, on each side: puts the rows back that the request will change. */
  before?: (world: World) => Promise<void>;
  /** For a write: queries for all rows it may have touched, in a fixed order. Both sides must leave the same. */
  rows?: (world: World) => { text: string; values?: unknown[] }[];
  /** Forget what both servers keep before each request: a kept answer is brought up to date and differs from a new one. */
  fresh?: boolean;
  /** Addresses that Rust leaves to Node (`Fail::Node`). */
  nodes?: (world: World) => string[];
  /** Who asks `nodes`: `other` unless said, whom an admin's endpoint refuses before it gets that far. */
  nodesAs?: ReaderName;
  /** Changes what a kept answer was made of, without telling either server. Both must then say the same of it. */
  meanwhile?: (world: World) => Promise<void>;
  /**
   * For a write where one of two at the same moment must lose (a vote, a place): each path and body is also sent twice at
   * once by a member, and the two answers, in either order, and the rows after both must be as Node's.
   */
  atOnce?: true;
  /** Only these readers, for an endpoint that is slow to ask or where others say nothing new. */
  readers?: ReaderName[];
  /** Fields of the answer that differ between two calls to one server, such as a clock. Say why beside it. */
  unstable?: string[];
  /** Lists in the answer that Node reads in whatever order the table has them, which a write in between changes. `""` is
   *  the answer itself. */
  anyOrder?: string[];
  /** Past its limit it finds nothing, with a 200, where every other endpoint refuses with a 429. */
  softLimit?: true;
}

/** One file per domain. */
export interface Domain {
  name: string;
  /** Rows the cases read. They stay in the throwaway database. Ids should hold `world.ids` or a random part. */
  seed?: (world: World) => Promise<Record<string, string>>;
  cases: Case[];
}
