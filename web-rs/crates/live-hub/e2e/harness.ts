/**
 * One handler's script against the Node hub and against `rmh-live`. A script in this folder calls `compare`:
 *
 *   cargo build -p live-hub && node_modules/.bin/tsx web-rs/crates/live-hub/e2e/<name>.ts
 *
 * Needs `DATABASE_URL`, a migrated database that may be emptied of its rows. `play` is run once against each hub, with
 * the rows seeded anew; what it returns (every client's events and the rows left behind) must be the same.
 */
import { spawn, type ChildProcess } from "node:child_process";
import { isDeepStrictEqual } from "node:util";
import { Pool } from "pg";
import { io, type Socket } from "socket.io-client";
import { PROTOCOL_VERSION } from "../../../../lib/shared/realtime/protocol";

const ROOT = new URL("../../../..", import.meta.url).pathname;
const BIN = process.env.LIVE_HUB_BIN ?? `${ROOT}web-rs/target/debug/rmh-live`;
const ORIGIN = "http://e2e.test";
const BASE = Number(process.env.E2E_PORT ?? 7301);
const PORT = { node: BASE, rust: BASE + 5 };
export const db = new Pool({ connectionString: process.env.DATABASE_URL!, max: 2 });
export const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
export const PEOPLE = ["alice", "bob", "carol", "dave", "erin"];

/** Members with a session each (`t-<name>`). The script seeds its own rows after. */
export async function seedPeople(): Promise<void> {
  await db.query(`truncate "session", "user" cascade`);
  for (const name of PEOPLE) {
    await db.query(
      `insert into "user" (id, name, email, handle, "createdAt", "updatedAt") values ($1, $2, $3, $1, now() - interval '9 days', now())`,
      [name, name.toUpperCase(), `${name}@e2e.test`],
    );
    await db.query(
      `insert into "session" (id, "userId", token, "expiresAt", "updatedAt") values ($1, $2, $1, now() + interval '1 day', now())`,
      [`t-${name}`, name],
    );
  }
}

export interface Client {
  socket: Socket;
  /** Every event it heard, in order. */
  heard: [string, ...unknown[]][];
  emit: (event: string, ...data: unknown[]) => Promise<void>;
  /** Emits with an acknowledgement and returns it. */
  ask: <T = unknown>(event: string, ...data: unknown[]) => Promise<T>;
}

/** `auth` is added to the handshake and `headers` to the request. */
export type Connect = (name: string | null, auth?: Record<string, string>, headers?: Record<string, string>) => Promise<Client>;

async function ready(port: number): Promise<void> {
  for (let i = 0; i < 300; i++) {
    try {
      if ((await fetch(`http://127.0.0.1:${port}/health`)).ok) return;
    } catch {
      // not yet
    }
    await sleep(100);
  }
  throw new Error(`nothing on ${port}`);
}

/**
 * `normal` replaces what differs from run to run (ids, times, codes) before the two are compared.
 */
export async function compare(
  handler: string,
  seed: () => Promise<void>,
  play: (connect: Connect) => Promise<unknown>,
  normal: (value: unknown) => unknown = (value) => value,
): Promise<void> {
  const results: unknown[] = [];
  for (const rust of [false, true]) {
    await seed();
    const logs: string[] = [];
    const child: ChildProcess = spawn("node_modules/.bin/tsx", ["server/socket-server/index.ts"], {
      cwd: ROOT,
      env: {
        ...process.env,
        SOCKET_CORS_ORIGIN: ORIGIN,
        INTERNAL_API_SECRET: "e2e-internal-secret",
        REDIS_URL: "",
        SOCKET_PORT: String(PORT.node),
        LIVE_HUB_RS: rust ? "1" : "0",
        LIVE_HUB_ON: handler,
        LIVE_HUB_URL: "",
        LIVE_HUB_BIN: BIN,
        LIVE_HUB_PORT: String(PORT.rust),
      },
      stdio: ["ignore", "pipe", "pipe"],
    });
    for (const out of [child.stdout!, child.stderr!]) out.on("data", (d) => logs.push(String(d)));
    const sockets: Socket[] = [];
    try {
      if (rust) await ready(PORT.rust);
      await ready(PORT.node);
      const connect: Connect = async (name, extra, headers) => {
        const socket = io(`http://127.0.0.1:${PORT.node}`, {
          path: "/socket/",
          query: { hub: handler },
          transports: ["websocket"],
          extraHeaders: { origin: ORIGIN, ...headers },
          auth: { protocol: PROTOCOL_VERSION, ...(name ? { token: `t-${name}` } : {}), ...extra },
        });
        sockets.push(socket);
        const heard: Client["heard"] = [];
        socket.onAny((event, ...data) => heard.push([event, ...data]));
        await new Promise<void>((resolve, reject) => {
          socket.once("connect", resolve);
          socket.once("connect_error", reject);
        });
        return {
          socket,
          heard,
          emit: async (event, ...data) => {
            socket.emit(event, ...data);
            await sleep(120);
          },
          ask: async (event, ...data) => (await socket.timeout(3_000).emitWithAck(event, ...data)) as never,
        };
      };
      results.push(normal(await play(connect)));
    } catch (error) {
      console.error(logs.join("").slice(-6_000));
      throw error;
    } finally {
      for (const socket of sockets) socket.close();
      const gone = new Promise((r) => child.once("exit", r));
      child.kill("SIGTERM");
      await Promise.race([gone, sleep(12_000).then(() => child.kill("SIGKILL"))]);
    }
  }
  await db.end();
  if (isDeepStrictEqual(results[0], results[1])) {
    console.log(`${handler}: the same from both hubs`);
  } else {
    console.log("node:", JSON.stringify(results[0], null, 1));
    console.log("rust:", JSON.stringify(results[1], null, 1));
    console.error(`${handler}: DIFFERENT`);
    process.exitCode = 1;
  }
}
