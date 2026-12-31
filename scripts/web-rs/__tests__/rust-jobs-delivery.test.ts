/**
 * The delivery queues of `rmh-jobs` beside Node's (see `jobs-harness.ts`). Mail, push and Discord are local fakes:
 * Node's push sender, `fetch` to Discord and `safeFetch` to 127.0.0.1 are replaced here, and the debug build of
 * `rmh-jobs` is pointed at a server on this machine. Each side's outgoing requests are collected and compared.
 */
import { execFileSync } from "node:child_process";
import { createDecipheriv, createECDH, createHmac, hkdfSync } from "node:crypto";
import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { join } from "node:path";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import { ago, jobsDatabase, NOW } from "./jobs-harness";

const out = vi.hoisted(() => ({
  node: { push: [] as string[], hook: [] as string[], discord: [] as string[] },
  rust: { push: [] as string[], hook: [] as string[], discord: [] as string[] },
}));

vi.mock("@/lib/push/send.server", () => ({
  sendPushToUser: async (user: string, payload: unknown) => {
    out.node.push.push(`${user} ${JSON.stringify(payload)}`);
  },
}));

vi.mock("@/lib/ssrf-guard.server", async (original) => {
  const real = await original<typeof import("@/lib/ssrf-guard.server")>();
  return {
    ...real,
    safeFetch: (url: string, options: Record<string, never>) =>
      url.startsWith("http://127.0.0.1:")
        ? fetch(url, {
            ...(options as RequestInit),
            headers: { ...(options as { headers: object }).headers, "x-from": "node" },
          })
        : real.safeFetch(url, options),
  };
});

const { url, client, compare } = jobsDatabase("delivery");

// ── The fake push service, webhook receiver and Discord ─────────────────────
const device = createECDH("prime256v1");
device.generateKeys();
const auth = Buffer.alloc(16, 7);
const vapid = createECDH("prime256v1");
vapid.generateKeys();

function open(body: Buffer): string {
  const salt = body.subarray(0, 16);
  const sender = body.subarray(21, 21 + body[20]!);
  const sealed = body.subarray(21 + body[20]!);
  const derive = (ikm: Buffer, s: Buffer, info: Buffer, n: number) =>
    Buffer.from(hkdfSync("sha256", ikm, s, info, n));
  const ikm = derive(
    device.computeSecret(sender),
    auth,
    Buffer.concat([Buffer.from("WebPush: info\0"), device.getPublicKey(), sender]),
    32,
  );
  const cipher = createDecipheriv(
    "aes-128-gcm",
    derive(ikm, salt, Buffer.from("Content-Encoding: aes128gcm\0"), 16),
    derive(ikm, salt, Buffer.from("Content-Encoding: nonce\0"), 12),
  );
  cipher.setAuthTag(sealed.subarray(-16));
  const plain = Buffer.concat([cipher.update(sealed.subarray(0, -16)), cipher.final()]);
  return plain.subarray(0, plain.lastIndexOf(2)).toString();
}

/** The status a fake channel or endpoint answers, by the number in its name. */
const answered = (path: string) => Number(/-(\d{3})/.exec(path)?.[1] ?? 200);
const hooked = (event: string, delivery: string, body: string) => `${event} ${delivery} ${body}`;

let server: Server;
let base = "";
const rustEnv: Record<string, string> = {};
const realFetch = globalThis.fetch;

beforeAll(async () => {
  server = createServer((req, res) => {
    const chunks: Buffer[] = [];
    req.on("data", (c: Buffer) => chunks.push(c));
    req.on("end", () => {
      const body = Buffer.concat(chunks);
      const path = req.url!;
      if (path.startsWith("/push/")) {
        out.rust.push.push(`${path.slice(6)} ${open(body)}`);
      } else if (path.startsWith("/discord/")) {
        out.rust.discord.push(`${path.slice("/discord/".length)} ${req.headers.authorization} ${body}`);
      } else {
        // The signature is over the sender's own clock, so it is checked and not compared.
        const [t, v1] = String(req.headers["x-rmh-signature"]).split(",");
        const mac = createHmac("sha256", "whsec_test")
          .update(`${t!.slice(2)}.${body}`)
          .digest("hex");
        expect(v1).toBe(`v1=${mac}`);
        // Node's clock stands at NOW; the header its `safeFetch` stand-in adds tells it apart.
        (req.headers["x-from"] === "node" ? out.node : out.rust).hook.push(
          hooked(String(req.headers["x-rmh-event"]), String(req.headers["x-rmh-delivery"]), String(body)),
        );
      }
      res.statusCode = answered(path);
      res.end();
    });
  });
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  Object.assign(rustEnv, {
    VAPID_PUBLIC_KEY: vapid.getPublicKey().toString("base64url"),
    VAPID_PRIVATE_KEY: vapid.getPrivateKey().toString("base64url"),
    WEB_RS_PUSH_FAKE: "1",
    WEB_RS_WEBHOOK_FAKE: "1",
    WEB_RS_DISCORD_FAKE: `${base}/discord`,
    DISCORD_ACTIVITY_BOT_TOKEN: "token",
    DISCORD_ACTIVITY_CLIENT_ID: "app1",
    SITE_URL: "https://example.test//",
  });
  vi.stubGlobal("fetch", (input: string, init?: RequestInit) => {
    const discord = "https://discord.com/api/v10/";
    if (!String(input).startsWith(discord)) return realFetch(input, init);
    const path = String(input).slice(discord.length);
    out.node.discord.push(
      `${path} ${(init!.headers as Record<string, string>).Authorization} ${String(init!.body)}`,
    );
    return Promise.resolve(new Response(null, { status: answered(path) }));
  });
});
afterAll(() => {
  vi.unstubAllGlobals();
  server?.close();
});

// ── Rows ────────────────────────────────────────────────────────────────────
const later = (ms: number) => ago(0, -ms);
const MIN = 60_000;
const HOUR = 60 * MIN;
const q = (value: unknown) => `'${JSON.stringify(value).replaceAll("'", "''")}'`;
const users = ["u1", "u2", "u3", "u4", "u5", "u6"];
const people = () => [
  ...users.map(
    (u) =>
      `insert into "user"(id,name,email,"updatedAt") values ('${u}','${u}','${u}@x.test',now())`,
  ),
  ...users.map(
    (u) =>
      `insert into push_subscription(id,"userId",endpoint,p256dh,auth) values
       ('s-${u}','${u}','${base}/push/${u}','${device.getPublicKey().toString("base64url")}','${auth.toString("base64url")}')`,
  ),
];
const TABLES = ["user", "push_subscription"];

/** Each side's requests, in no order, and something in them. */
function same(kind: "push" | "hook" | "discord") {
  expect([...out.rust[kind]].sort()).toEqual([...out.node[kind]].sort());
  expect(out.node[kind].length).toBeGreaterThan(0);
}

compare({
  tables: ["outbox_event"],
  seed: () =>
    [0, 1, 5, 6].flatMap((attempts) => [
      `insert into outbox_event(topic,payload,attempts,"nextAttempt","createdAt")
       values ('t${attempts}','{}',${attempts},'${ago(0, 1000)}','${ago(1)}')`,
      `insert into outbox_event(topic,payload,attempts,"nextAttempt","createdAt")
       values ('later','{}',0,'${later(MIN)}','${ago(1)}')`,
    ]),
  register: async () => [(await import("@/lib/jobs/maintenance.server")).registerMaintenanceCrons],
  jobs: [{ name: "outbox.drain" }],
});

compare({
  tables: [...TABLES, "held_notification", "notification_preference"],
  seed: () => {
    const hold = (user: string, at: string, title: string, key: string | null, channel = "push") =>
      `insert into held_notification("userId",category,channel,payload,"dedupeKey","heldAt") values
       ('${user}','social','${channel}',${q({ title, body: `b-${title}`, url: "/x", tag: "g" })},${key ? `'${key}'` : "null"},'${at}')`;
    const minute = NOW.getUTCHours() * 60 + NOW.getUTCMinutes();
    const quiet = (user: string, from: number, to: number, tz: string) =>
      `insert into notification_preference("userId","quietStart","quietEnd",tz) values
       ('${user}',${(from + 1440) % 1440},${(to + 1440) % 1440},'${tz}')`;
    return [
      ...people(),
      // one, verbatim
      hold("u1", ago(0, HOUR), "one", null),
      // one group of three, the newest of which speaks
      hold("u2", ago(0, 3 * HOUR), "old", "k"),
      hold("u2", ago(0, HOUR), "new", "k"),
      hold("u2", ago(0, 2 * HOUR), "mid", "k"),
      // several groups, one row stale and one on another channel
      hold("u3", ago(0, HOUR), "a", "a"),
      hold("u3", ago(0, HOUR), "b", null),
      hold("u3", ago(2), "stale", "c"),
      hold("u3", ago(0, HOUR), "mail", "d", "email"),
      // still quiet, and held for later
      hold("u4", ago(0, HOUR), "quiet", null),
      quiet("u4", minute - 60, minute + 60, "UTC"),
      // only stale: marked, not sent. A window that is over, in a zone of its own.
      hold("u5", ago(2), "gone", null),
      quiet("u5", minute + 180, minute + 240, "Asia/Kolkata"),
      // still quiet by an offset zone, and a zone nobody knows
      hold("u6", ago(0, HOUR), "offset", null),
      quiet("u6", minute + 300, minute + 360, "+05:30"),
      hold("u1", later(HOUR), "future", null),
    ];
  },
  register: async () => [(await import("@/lib/jobs/maintenance.server")).registerMaintenanceCrons],
  jobs: [{ name: "notify.quiet-hours-flush", env: rustEnv }],
});

compare({
  tables: ["user", "webhook_endpoint", "webhook_delivery"],
  seed: () => {
    const endpoint = (id: string, to: string, more = "true,0,null") =>
      `insert into webhook_endpoint(id,"userId",url,secret,events,enabled,"failureCount","adminDisabledAt","createdAt","updatedAt")
       values ('${id}','u1','${to}','whsec_test','{*}',${more},'${ago(1)}','${ago(1)}')`;
    const delivery = (id: string, to: string, attempts = 0, at = ago(0, 1000)) =>
      `insert into webhook_delivery(id,"endpointId",event,payload,status,attempts,"nextAttemptAt","createdAt")
       values ('${id}','${to}','post.created',${q({ event: "post.created", created: "2026-01-01T00:00:00.000Z", data: { n: 1.5, s: "é" } })},'PENDING',${attempts},'${at}','${ago(1)}')`;
    return [
      ...people(),
      endpoint("ok", `${base}/hook`, "true,3,null"),
      endpoint("bad", `${base}/hook-500`),
      endpoint("worst", `${base}/hook-404`, "true,19,null"),
      endpoint("private", "https://10.0.0.1/hook"),
      endpoint("off", `${base}/hook`, "false,0,null"),
      endpoint("admin", `${base}/hook`, `true,0,'${ago(1)}'`),
      delivery("d1", "ok"),
      delivery("d2", "ok", 2),
      delivery("d3", "bad", 1),
      delivery("d4", "bad", 5),
      delivery("d5", "worst"),
      delivery("d6", "private"),
      delivery("d7", "off"),
      delivery("d8", "admin"),
      delivery("d9", "ok", 0, later(HOUR)),
    ];
  },
  register: async () => [(await import("@/lib/webhooks/jobs.server")).registerWebhookRetryCron],
  jobs: [{ name: "webhooks.retry", env: rustEnv }],
  // Written from each side's own clock; the backoff is checked below.
  clocked: {
    webhook_delivery: ["nextAttemptAt", "deliveredAt", "durationMs"],
    webhook_endpoint: ["lastDeliveryAt", "updatedAt"],
  },
});

describe.skipIf(!url)("a failed webhook in Rust", () => {
  it("is tried again after Node's waits", async () => {
    const { rows } = await client.query(
      `select id, extract(epoch from "nextAttemptAt") * 1000 as at from webhook_delivery where id in ('d3','d4','d5')`,
    );
    const waits = Object.fromEntries(
      rows.map((r) => [r.id, Math.round((Number(r.at) - NOW.getTime()) / MIN)]),
    );
    expect(waits).toEqual({ d3: 5, d4: 360, d5: 1 });
  });
});

compare({
  tables: [...TABLES, "discord_watch_voice_session", "discord_watch_alert"],
  seed: () => {
    const session = (id: string, joined: string, name: string, left = "null", alerted = "null") =>
      `insert into discord_watch_voice_session(id,"discordId","guildId","channelId","channelName","joinedAt","leftAt","alertedAt","flagsChangedAt","peersChangedAt","updatedAt")
       values ('${id}','169194892269060096','g','c','${name}','${joined}',${left},${alerted},'${joined}','${joined}','${joined}')`;
    const alert = (user: string, told: string) =>
      `insert into discord_watch_alert(id,"userId","discordId",kind,"lastNotifiedAt","createdAt")
       values ('a-${user}','${user}','169194892269060096','voice',${told},'${ago(1)}')`;
    return [
      ...people(),
      session("newest", ago(0, MIN), "raid"),
      session("older", ago(0, 5 * MIN), "afk"),
      session("stale", ago(0, 20 * MIN), "old"),
      session("left", ago(0, MIN), "gone", `'${ago(0, 1000)}'`),
      session("told", ago(0, MIN), "done", "null", `'${ago(0, 1000)}'`),
      alert("u1", "null"),
      alert("u2", `'${ago(0, 4 * HOUR)}'`),
      alert("u3", `'${ago(0, HOUR)}'`),
    ];
  },
  register: async () => [
    (await import("@/lib/sohumtracker/alerts.server")).registerSohumTrackerAlertCron as never,
  ],
  jobs: [{ name: "sohumtracker.voice-alert", env: rustEnv }],
});

compare({
  tables: [...TABLES, "streak", "notification", "notification_preference"],
  seed: () => {
    const streak = (user: string, current: number, hours: number, kind = "daily") =>
      `insert into streak("userId",kind,current,"lastCheckIn","updatedAt")
       values ('${user}','${kind}',${current},'${ago(0, hours * HOUR)}','${ago(1)}')`;
    return [
      ...people(),
      streak("u1", 3, 21),
      streak("u2", 40, 43),
      streak("u3", 2, 30),
      streak("u4", 9, 30),
      streak("u5", 9, 45),
      streak("u6", 9, 30),
      streak("u1", 9, 30, "other"),
      `insert into notification_preference("userId",system) values ('u4',false)`,
      `insert into notification(id,"userId",type,"entityType",read,"createdAt")
       values ('n','u6','SYSTEM','streak_reminder',false,'${ago(0, HOUR)}')`,
    ];
  },
  register: async () => [
    (await import("@/lib/streak-reminders.server")).registerStreakReminderCron as never,
  ],
  jobs: [{ name: "streak.reminder-sweep", env: rustEnv }],
  clocked: { notification: ["id", "createdAt"] },
});

compare({
  tables: ["discord_activity_channel", "discord_daily_participant"],
  seed: () => {
    const channel = (id: string, date: string, due = ago(0, 1000)) =>
      `insert into discord_activity_channel(id,"guildId","channelId",activity,"recapDateKey","recapDueAt","updatedAt")
       values ('${id}','g-${id}','ch-${id}','lights-out','${date}','${due}','${ago(1)}')`;
    const player = (id: string, date: string, name: string, status: string, moves: number | null) =>
      `insert into discord_daily_participant(id,"discordId","guildId","dateKey",username,status,moves,"ratingEmoji","ratingLabel","createdAt","updatedAt")
       values ('${id}-${name}','${name}','g-${id}','${date}','${name}','${status}',${moves},${name === "a" ? "'⭐','Perfect'" : "null,null"},'${ago(1)}','${ago(1)}')`;
    // Sixteen days in a row take each of the sixteen shapes once.
    const days = Array.from({ length: 16 }, (_, i) => `2026-03-${String(i + 1).padStart(2, "0")}`);
    return [
      ...days.flatMap((date, i) => [
        channel(`day${i}`, date),
        player(`day${i}`, date, "a", "completed", 1),
      ]),
      ...[
        ["ok", "2026-02-30"],
        ["gone-404", "2025-12-31"],
        ["busy-429", "2026-05-20"],
        ["down-503", "2024-02-29"],
      ].flatMap(([id, date]) => [
        channel(id!, date!),
        ...["a", "b", "c", "d"].map((n, i) => player(id!, date!, n, "completed", 4 + i)),
        player(id!, date!, "e", "playing", null),
        player(id!, date!, "f", "playing", null),
      ]),
      channel("empty", "2026-03-01"),
      channel("notyet", "2026-03-01", later(HOUR)),
    ];
  },
  register: async () => [
    (await import("@/lib/lights-out/recap.server")).registerRecapCron as never,
  ],
  jobs: [{ name: "lights-out.recap", env: rustEnv }],
});

describe.skipIf(!url)("what the delivery jobs send", () => {
  it("is the same from both", () => {
    same("push");
    same("hook");
    same("discord");
  });

  it("has no outbox handler in Node, which Rust does not have either", () => {
    // A handler added for a topic has to be added to `delivery/outbox.rs`, or `outbox.drain` left to Node.
    const callers = execFileSync(
      "git",
      ["grep", "-l", "registerOutboxHandler(", "--", "lib", "server", "features", "app"],
      { cwd: join(__dirname, "../../.."), encoding: "utf8" },
    );
    expect(callers.trim()).toBe("lib/outbox/outbox.server.ts");
  });
});
