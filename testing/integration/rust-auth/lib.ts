/**
 * Comparing `/api/auth` in Rust (web-rs/crates/api/src/auth) with Better Auth in Node, on one database.
 *
 *   (cd web-rs && cargo build -p site-api --example serve)
 *   APP_PORT=17431 PORT=7441 WEB_RS_BUILD=.output/server/web-rs.json WEB_RS_AUTH_UNPROVEN=1 web-rs/target/debug/examples/serve
 *   RUST_AUTH=1 INTEGRATION_BASE_URL=http://127.0.0.1:7431 pnpm exec vitest run \
 *     --config vitest.integration.config.ts testing/integration/rust-auth
 *
 * Without RUST_AUTH every file of this folder is skipped: CI's integration run has no Rust server.
 */
import pg from "pg";
import { describe } from "vitest";

export const NODE = process.env.RUST_API_NODE ?? "http://127.0.0.1:17431";
export const RUST = process.env.RUST_AUTH_URL ?? "http://127.0.0.1:7441";
/** Whose pages may post: BETTER_AUTH_URL of both servers. */
export const ORIGIN = process.env.BETTER_AUTH_URL ?? "http://127.0.0.1:7431";

export const describeRust = process.env.RUST_AUTH ? describe : describe.skip;

let pool: pg.Pool | undefined;
export async function sql<T = Record<string, unknown>>(
  text: string,
  values: unknown[] = [],
): Promise<T[]> {
  pool ??= new pg.Pool({ connectionString: process.env.DATABASE_URL });
  return (await pool.query(text, values)).rows as T[];
}

/** An address nobody else in the run has, so that no rate limit is shared by two cases. */
export const freshIp = () =>
  `10.${[0, 0, 0].map(() => Math.floor(Math.random() * 250) + 1).join(".")}`;
export const freshEmail = (of: string) =>
  `${of}-${Date.now().toString(36)}-${Math.floor(Math.random() * 1e6)}@example.test`;

export interface Sent {
  method?: string;
  /** JSON for an object; a text goes as it is. */
  body?: unknown;
  headers?: Record<string, string>;
  cookie?: string;
  ip?: string;
  /** false: no Origin header. */
  origin?: string | false;
}

export interface Got {
  status: number;
  text: string;
  json: any;
  headers: Record<string, string>;
  setCookies: string[];
  /** The `Cookie` header a browser would send next, from `before` and what was set. */
  cookie: string;
}

const HEADERS = [
  "access-control-allow-credentials",
  "access-control-allow-origin",
  "cache-control",
  "content-type",
  "location",
  "pragma",
  "www-authenticate",
  "x-retry-after",
  "retry-after",
];

export function jar(before: string | undefined, setCookies: string[]): string {
  const all = new Map(
    (before ?? "")
      .split(";")
      .map((part) => part.trim())
      .filter(Boolean)
      .map((part) => [
        part.slice(0, part.indexOf("=")),
        part.slice(part.indexOf("=") + 1),
      ]),
  );
  for (const line of setCookies) {
    const [pair] = line.split(";");
    const name = pair!.slice(0, pair!.indexOf("="));
    const value = pair!.slice(name.length + 1);
    if (/;\s*Max-Age=0\b/i.test(line)) all.delete(name);
    else all.set(name, value);
  }
  return [...all].map(([name, value]) => `${name}=${value}`).join("; ");
}

export async function send(
  base: string,
  path: string,
  sent: Sent = {},
): Promise<Got> {
  const headers: Record<string, string> = {
    "x-forwarded-for": sent.ip ?? freshIp(),
    "user-agent": "rust-auth-compare",
  };
  if (sent.origin !== false) headers.origin = sent.origin ?? ORIGIN;
  if (sent.cookie) headers.cookie = sent.cookie;
  let body: string | undefined;
  if (sent.body !== undefined) {
    body =
      typeof sent.body === "string" ? sent.body : JSON.stringify(sent.body);
    headers["content-type"] = "application/json";
  }
  Object.assign(headers, sent.headers);
  const response = await fetch(
    `${base}${path.startsWith("/api/") ? path : `/api/auth${path}`}`,
    {
      method: sent.method ?? (body === undefined ? "GET" : "POST"),
      headers,
      body,
      redirect: "manual",
    },
  );
  const text = await response.text();
  let json: any;
  try {
    json = JSON.parse(text);
  } catch {
    json = undefined;
  }
  const setCookies = response.headers.getSetCookie();
  return {
    status: response.status,
    text,
    json,
    headers: Object.fromEntries(
      HEADERS.flatMap((name) =>
        response.headers.has(name) ? [[name, response.headers.get(name)!]] : [],
      ),
    ),
    setCookies,
    cookie: jar(sent.cookie, setCookies),
  };
}

/** What differs between any two requests, made the same: ids, tokens, signatures and times. Field order is kept. */
export function plain(value: string): string {
  return value
    .replace(/\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}Z/g, "<time>")
    .replace(/(better-auth\.[a-z_]+(?:\.\d+)?=)[^;"]+/g, "$1<value>")
    .replace(/(?<![A-Za-z0-9])[A-Za-z0-9]{32}(?![A-Za-z0-9])/g, "<id>");
}

/** The status, the body byte for byte and the headers and cookies, all through `plain`. */
export function shape(got: Got) {
  return {
    status: got.status,
    body: plain(got.text),
    headers: got.headers,
    setCookies: got.setCookies.map(plain),
  };
}

/** A new member by Node, with a password, signed in. */
export async function member(of = "member", password = "correct horse 9") {
  const email = freshEmail(of);
  const made = await send(NODE, "/sign-up/email", {
    body: { name: of, email, password },
  });
  if (made.status !== 200)
    throw new Error(`sign-up: ${made.status} ${made.text}`);
  return {
    email,
    password,
    cookie: made.cookie,
    id: made.json.user.id as string,
    token: made.json.token as string,
  };
}
