/**
 * The Node hub's side of the Rust live hub (web-rs/crates/live-hub), on when `LIVE_HUB_RS=1`.
 *
 * With that one variable this process starts `rmh-live` beside itself (the binary is in the same image), starts it
 * again if it ends, and ends it when it is told to end itself. With `LIVE_HUB_URL` set it starts nothing and hands the
 * sockets to whoever listens there.
 *
 * The pages' sockets for calls, group calls and live rooms ask for `?hub=live`. With the switch on, this hub hands
 * every such request and WebSocket to `rmh-live`, byte for byte; every other socket, the games' among them, is served
 * here as before. With the switch off nothing here runs and the query is ignored, so turning it off is the way back.
 *
 * Parties and queues are the Rust hub's too (`?hub=party`), which asks here for a room in a game still served by this
 * process. While they are here instead (`LIVE_HUB_OFF=party`), a party's voice room, which lives in the Rust one, asks
 * here who is in a party and is told when somebody leaves. All over the compose network with `INTERNAL_API_SECRET`; without the secret the Rust hub
 * admits nobody to a party room.
 *
 * Relative imports into lib/ only (server/CLAUDE.md gotcha 7).
 */

import { spawn, type ChildProcess } from "node:child_process";
import { createHash, timingSafeEqual } from "node:crypto";
import { existsSync } from "node:fs";
import {
  request,
  type IncomingMessage,
  type Server,
  type ServerResponse,
} from "node:http";
import { connect, type Socket } from "node:net";
import type { Duplex } from "node:stream";
import { partyGames, PARTY_ROOM_GRACE_MS, type PartyMember } from "./party-contract";

interface HubLogger {
  warn(entry: Record<string, unknown>): void;
}

const binary = (): string => process.env.LIVE_HUB_BIN || "web-rs/rmh-live";
const hubPort = (): string => process.env.LIVE_HUB_PORT || "7006";

/** The switch, and something to switch to: with neither an address nor the binary, this hub keeps every socket. */
export const liveHubEnabled = (): boolean =>
  process.env.LIVE_HUB_RS === "1" &&
  (Boolean(process.env.LIVE_HUB_URL) || existsSync(binary()));

const hubUrl = (): URL =>
  new URL(process.env.LIVE_HUB_URL || `http://127.0.0.1:${hubPort()}`);

/** How long `rmh-live` has to write its last rows down, inside the container's ten seconds. */
const STOP_DEADLINE_MS = 8_000;

/**
 * Run `rmh-live` until the returned function is called, which resolves once it has ended. `nodePort` is where it asks
 * about parties. Nothing is started when `LIVE_HUB_URL` names a hub that runs by itself.
 */
export function runLiveHub(
  nodePort: number,
  logger: HubLogger,
): () => Promise<void> {
  if (process.env.LIVE_HUB_URL) return () => Promise.resolve();
  let child: ChildProcess | null = null;
  let again: ReturnType<typeof setTimeout> | null = null;
  let stopping = false;

  const start = () => {
    child = spawn(binary(), [], {
      stdio: "inherit",
      env: {
        ...process.env,
        LIVE_HUB_PORT: hubPort(),
        SOCKET_INTERNAL_URL: `http://127.0.0.1:${nodePort}`,
      },
    });
    const ended = (why: Record<string, unknown>) => {
      child = null;
      if (stopping || again) return;
      logger.warn({ event: "live_hub_ended", ...why });
      again = setTimeout(() => {
        again = null;
        start();
      }, 1_000);
    };
    child.once("exit", (code, signal) => ended({ code, signal }));
    child.once("error", (err) => ended({ error: err.message }));
  };
  start();

  return () => {
    stopping = true;
    if (again) clearTimeout(again);
    const running = child;
    if (!running) return Promise.resolve();
    return new Promise<void>((resolve) => {
      const force = setTimeout(() => running.kill("SIGKILL"), STOP_DEADLINE_MS);
      running.once("exit", () => {
        clearTimeout(force);
        resolve();
      });
      running.kill("SIGTERM");
    });
  };
}

/**
 * The handlers of games and rooms that the Rust hub serves (web-rs/crates/live-hub/src/games/). A handler is named here
 * once its recorded script hears the same from both hubs (web-rs/crates/live-hub/e2e/).
 */
export const AGREED_HANDLERS: readonly string[] = ["rmhstudy", "rmhtype", "controller", "studio-jam", "lights-out", "velum", "neon-driftway", "kowloon-knockout", "party", "matchmaking", "globeset", "vibe-room"];

const names = (value: string | undefined): string[] =>
  (value ?? "")
    .split(",")
    .map((name) => name.trim())
    .filter(Boolean);

const NEEDS_SECRET: readonly string[] = ["party", "matchmaking", "kowloon-knockout", "globeset"];

/**
 * Whether `?hub=<name>` goes to the Rust hub: `live` (calls, group calls, live rooms) always, a handler when it has
 * agreed or is named in `LIVE_HUB_ON`, and never one named in `LIVE_HUB_OFF`.
 */
export function servedByLiveHub(name: string | null): boolean {
  if (name === "live") return true;
  if (!name || names(process.env.LIVE_HUB_OFF).includes(name)) return false;
  // Parties, queues and their games' rooms cross between the hubs with the secret; without it they would be lost.
  if (NEEDS_SECRET.includes(name) && !process.env.INTERNAL_API_SECRET)
    return false;
  // A queue reads the parties: both are on one hub.
  if (
    (name === "party" || name === "matchmaking") &&
    names(process.env.LIVE_HUB_OFF).some((off) => off === "party" || off === "matchmaking")
  )
    return false;
  return (
    AGREED_HANDLERS.includes(name) ||
    names(process.env.LIVE_HUB_ON).includes(name)
  );
}

/** Whether a request is one of the Socket.IO requests that asked for the live hub. */
export function wantsLiveHub(url: string | undefined, path: string): boolean {
  if (!url?.startsWith(path)) return false;
  return servedByLiveHub(new URL(url, "http://hub").searchParams.get("hub"));
}

/**
 * Put the forwarding in front of everything that listens on `server`. Call it after Socket.IO has attached.
 * Returns what ends the forwarded WebSockets, which would otherwise hold `server.close()` open.
 */
export function forwardToLiveHub(
  server: Server,
  path: string,
  logger: HubLogger,
): () => void {
  const target = hubUrl();
  const open = new Set<Duplex>();

  const forwardRequest = (req: IncomingMessage, res: ServerResponse): void => {
    const upstream = request(
      {
        host: target.hostname,
        port: target.port,
        method: req.method,
        path: req.url,
        headers: req.headers,
      },
      (answer) => {
        res.writeHead(answer.statusCode ?? 502, answer.headers);
        answer.pipe(res);
      },
    );
    upstream.on("error", (err) => {
      logger.warn({ event: "live_hub_unreachable", error: err.message });
      if (!res.headersSent) res.writeHead(502);
      res.end();
    });
    res.on("close", () => upstream.destroy());
    req.pipe(upstream);
  };

  const forwardUpgrade = (
    req: IncomingMessage,
    socket: Duplex,
    head: Buffer,
  ): void => {
    const upstream: Socket = connect(
      Number(target.port),
      target.hostname,
      () => {
        const lines = [`${req.method} ${req.url} HTTP/1.1`];
        for (let i = 0; i < req.rawHeaders.length; i += 2)
          lines.push(`${req.rawHeaders[i]}: ${req.rawHeaders[i + 1]}`);
        upstream.write(`${lines.join("\r\n")}\r\n\r\n`);
        if (head.length) upstream.write(head);
        socket.pipe(upstream).pipe(socket);
      },
    );
    open.add(socket);
    const end = () => {
      open.delete(socket);
      upstream.destroy();
      socket.destroy();
    };
    upstream.on("error", (err) => {
      logger.warn({ event: "live_hub_unreachable", error: err.message });
      end();
    });
    upstream.on("close", end);
    socket.on("error", end);
    socket.on("close", end);
  };

  for (const [event, forward] of [
    ["request", forwardRequest],
    ["upgrade", forwardUpgrade],
  ] as const) {
    const own = server.listeners(event) as ((...args: unknown[]) => void)[];
    server.removeAllListeners(event);
    server.on(event, (req: IncomingMessage, ...rest: unknown[]) => {
      if (wantsLiveHub(req.url, path)) {
        (forward as (...args: unknown[]) => void)(req, ...rest);
        return;
      }
      for (const listener of own) listener.call(server, req, ...rest);
    });
  }

  return () => {
    for (const socket of open) socket.destroy();
  };
}

/** Whether a request came with the site's internal secret. Never, when there is none. */
function trusted(req: IncomingMessage): boolean {
  const secret = process.env.INTERNAL_API_SECRET;
  const given = req.headers["x-internal-secret"];
  if (!secret || typeof given !== "string") return false;
  const digest = (text: string) => createHash("sha256").update(text).digest();
  return timingSafeEqual(digest(given), digest(secret));
}

/** `GET /internal/party-member?partyId&userId`. True when the request was for it. */
export function handlePartyMemberRequest(
  req: IncomingMessage,
  res: ServerResponse,
  isMember: (partyId: string, userId: string) => boolean,
): boolean {
  const url = new URL(req.url ?? "/", "http://hub");
  if (url.pathname !== "/internal/party-member" || req.method !== "GET")
    return false;
  if (!trusted(req)) {
    res.writeHead(403);
    res.end();
    return true;
  }
  const member = isMember(
    url.searchParams.get("partyId") ?? "",
    url.searchParams.get("userId") ?? "",
  );
  res.writeHead(200, {
    "Content-Type": "application/json",
    "Cache-Control": "no-store",
  });
  res.end(JSON.stringify({ member }));
  return true;
}

/** Tell the Rust hub that somebody is no longer in a party. It asks again by itself if this never arrives. */
export function tellPartyRemoved(
  partyId: string,
  userId: string,
  logger: HubLogger,
): void {
  const secret = process.env.INTERNAL_API_SECRET;
  if (!secret) return;
  void fetch(new URL("/internal/party-removed", hubUrl()), {
    method: "POST",
    headers: {
      "content-type": "application/json",
      "x-internal-secret": secret,
    },
    body: JSON.stringify({ partyId, userId }),
    signal: AbortSignal.timeout(3_000),
  }).catch((err: unknown) =>
    logger.warn({ event: "live_hub_party_notice_failed", error: String(err) }),
  );
}

/**
 * A room for a party or a match in a game the Rust hub serves, while parties and queues are here. Undefined when the
 * game is served by this process.
 */
export function liveHubPartyRoom(
  game: string,
  size: number,
  leader?: string,
): Promise<string> | undefined {
  const secret = process.env.INTERNAL_API_SECRET;
  if (!secret || !liveHubEnabled() || !servedByLiveHub(game)) return undefined;
  return fetch(new URL("/internal/party-room", hubUrl()), {
    method: "POST",
    headers: {
      "content-type": "application/json",
      "x-internal-secret": secret,
    },
    body: JSON.stringify({ game, size, leader }),
    signal: AbortSignal.timeout(3_000),
  }).then(async (answer) => {
    if (!answer.ok) throw new Error(`live_hub_party_room_${answer.status}`);
    return ((await answer.json()) as { roomId: string }).roomId;
  });
}

/**
 * `POST /internal/party-room`: the Rust hub, which holds the parties and queues, wants a room. It is told to make its
 * own when it serves the game. True when the request was for this.
 */
export function handlePartyRoomRequest(
  req: IncomingMessage,
  res: ServerResponse,
  logger: HubLogger,
): boolean {
  if (req.url !== "/internal/party-room" || req.method !== "POST") return false;
  if (!trusted(req)) {
    res.writeHead(403);
    res.end();
    return true;
  }
  const answer = (status: number, body: object) => {
    res.writeHead(status, { "Content-Type": "application/json" });
    res.end(JSON.stringify(body));
  };
  let text = "";
  req.setEncoding("utf8");
  req.on("data", (chunk: string) => {
    text += chunk;
    if (text.length > 16_384) req.destroy();
  });
  req.on("end", () => {
    void (async () => {
      const { game, members } = JSON.parse(text) as { game: string; members: PartyMember[] };
      if (servedByLiveHub(game)) return answer(200, { here: true });
      const impl = partyGames.get(game);
      if (!impl) return answer(404, {});
      const { roomId } = await impl.createRoomForParty(members);
      // As the party system does: a room nobody reaches is taken back.
      setTimeout(() => {
        try {
          impl.reapIfEmpty?.(roomId);
        } catch (err) {
          logger.warn({ event: "party_room_reap_failed", game, roomId, error: String(err) });
        }
      }, PARTY_ROOM_GRACE_MS).unref?.();
      answer(200, { roomId });
    })().catch((err: unknown) => {
      logger.warn({ event: "party_queue_room_failed", error: String(err) });
      answer(500, {});
    });
  });
  return true;
}
