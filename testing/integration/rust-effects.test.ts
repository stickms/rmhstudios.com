/**
 * What an endpoint in Rust does beside its answer (web-rs/crates/api: coins.rs, notify.rs) leaves the same rows as the
 * TypeScript: each case is run by the functions of `lib/` and by `examples/effects.rs`, on one database, for members of
 * its own. The calls of one step run at the same moment.
 *
 * Needs DATABASE_URL, a Redis and BETTER_AUTH_*, and the built runner:
 *   cargo build -p site-api --example effects   (in web-rs)
 *   RUST_EFFECTS=1 pnpm exec vitest run --config vitest.integration.config.ts testing/integration/rust-effects.test.ts
 */
import { execFile, execFileSync } from "node:child_process";
import { createECDH, createPublicKey, randomBytes, verify } from "node:crypto";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { join } from "node:path";
import pg from "pg";
import { afterAll, describe, expect, it, vi } from "vitest";
import { insert } from "./rust-api/insert";

type Call = Record<string, any>;
interface Case {
  name: string;
  /** Rows before it, by table. `@a`, `@b`, `@c` in any string are its members. */
  seed?: Record<string, Record<string, unknown>[]>;
  steps: Call[][];
}

// The guard would refuse the receiver on this machine; what it guards is `safe_fetch`'s own test's.
vi.mock("@/lib/ssrf-guard.server", () => ({
  SsrfError: class extends Error {},
  safeFetch: (url: string, init: RequestInit) =>
    fetch(url, { method: init.method, headers: init.headers, body: init.body }),
}));

const RUNNER = join(
  import.meta.dirname,
  "../../web-rs/target/debug/examples/effects",
);
const run = `${Date.now().toString(36)}`;
const MEMBERS = ["a", "b", "c"];

const notice = (notice: Call): Call => ({
  do: "notify",
  notice: { userId: "@a", actorId: "@b", type: "LIKE", ...notice },
});
const like = (more: Call = {}) =>
  notice({
    entityType: "rmhark",
    entityId: "p1",
    preview: "Hello “you” 👋",
    link: "/p/1",
    dedupeUnread: true,
    ...more,
  });
const coins = (user: string, amount: number) => ({
  user_profile: [
    {
      id: `prof-${user}`,
      userId: user,
      coins: amount,
      updatedAt: new Date(0).toISOString(),
    },
  ],
});
const now = () => new Date().toISOString();

const cases: Case[] = [
  {
    name: "an award, its repeat, and two at once with one key",
    steps: [
      [
        {
          do: "award",
          user: "@a",
          amount: 25,
          key: "@a:k1",
          note: "A quest",
          entityType: "quest",
          entityId: "q1",
        },
      ],
      [{ do: "award", user: "@a", amount: 25, key: "@a:k1" }],
      [
        { do: "award", user: "@b", amount: 7, key: "@b:k2" },
        { do: "award", user: "@b", amount: 7, key: "@b:k2" },
      ],
      [{ do: "award", user: "@a", amount: 0 }],
      [{ do: "award", user: "@a", amount: -5 }],
      [
        {
          do: "credit",
          user: "@a",
          amount: 3,
          type: "ADMIN",
          note: "x".repeat(300),
        },
      ],
    ],
  },
  {
    name: "a debit never goes below zero, two at once",
    seed: coins("@a", 100),
    steps: [
      [
        { do: "debit", user: "@a", amount: 70 },
        { do: "debit", user: "@a", amount: 70 },
      ],
      [{ do: "debit", user: "@a", amount: 31 }],
      [{ do: "debit", user: "@a", amount: 30, key: "@a:d1", note: "A hat" }],
      [{ do: "debit", user: "@a", amount: 30, key: "@a:d1" }],
      [{ do: "debit", user: "@b", amount: 11 }],
    ],
  },
  {
    name: "two debits at once with one key pay once",
    seed: coins("@a", 100),
    steps: [
      [
        { do: "debit", user: "@a", amount: 10, key: "@a:same" },
        { do: "debit", user: "@a", amount: 10, key: "@a:same" },
      ],
    ],
  },
  {
    name: "a transfer with a fee, and too little",
    seed: coins("@a", 50),
    steps: [
      [
        {
          do: "transfer",
          user: "@a",
          to: "@b",
          amount: 40,
          fee: 4,
          type: "MARKET",
          key: "@a:t1",
        },
      ],
      [{ do: "transfer", user: "@a", to: "@b", amount: 40 }],
      [{ do: "transfer", user: "@a", to: "@a", amount: 1 }],
      [{ do: "transfer", user: "@a", to: "@b", amount: 5, fee: 5 }],
    ],
  },
  {
    name: "a top-up only below its line",
    seed: coins("@a", 3),
    steps: [
      [
        { do: "topUp", user: "@a", amount: 20, below: 10 },
        { do: "topUp", user: "@a", amount: 20, below: 10 },
      ],
      [{ do: "topUp", user: "@b", amount: 20, below: 5 }],
    ],
  },
  {
    name: "after a password reset nothing goes to another member",
    seed: {
      ...coins("@a", 100),
      admin_audit_log: [
        {
          id: "audit-@a",
          adminId: "@a",
          action: "account.recovery.completed",
          targetType: "user",
          targetId: "@a",
          createdAt: now(),
        },
      ],
    },
    steps: [
      [{ do: "transfer", user: "@a", to: "@b", amount: 10 }],
      [{ do: "debit", user: "@a", amount: 10, type: "GIFT" }],
      [{ do: "debit", user: "@a", amount: 10, toMember: true }],
      [{ do: "debit", user: "@a", amount: 10 }],
    ],
  },
  {
    name: "the daily cap on stakes, two at once",
    seed: {
      ...coins("@a", 1000),
      user_play_limits: [{ userId: "@a", dailyCoinCap: 100, updatedAt: now() }],
    },
    steps: [
      [{ do: "debit", user: "@a", amount: 60, type: "WAGER" }],
      [{ do: "debit", user: "@a", amount: 41, type: "WAGER" }],
      [{ do: "debit", user: "@a", amount: 40, type: "WAGER" }],
    ],
  },
  {
    name: "a member who excluded themself",
    seed: {
      ...coins("@a", 1000),
      user_play_limits: [
        {
          userId: "@a",
          selfExcludedUntil: "2099-01-01T00:00:00.000Z",
          updatedAt: now(),
        },
      ],
    },
    steps: [
      [{ do: "debit", user: "@a", amount: 1, type: "WAGER" }],
      [{ do: "debit", user: "@a", amount: 1 }],
    ],
  },
  {
    name: "the monthly budget holds two spends at once, and says when eight tenths are gone",
    seed: {
      ...coins("@a", 1000),
      user_play_limits: [
        { userId: "@a", monthlySpendCap: 100, updatedAt: now() },
      ],
    },
    steps: [
      [{ do: "debit", user: "@a", amount: 50 }],
      [
        { do: "debit", user: "@a", amount: 35 },
        { do: "debit", user: "@a", amount: 35 },
      ],
      [{ do: "debit", user: "@a", amount: 16 }],
      [{ do: "debit", user: "@a", amount: 15 }],
      [{ do: "debit", user: "@a", amount: 500, type: "ADMIN" }],
    ],
  },
  {
    name: "a like, the same like again, and undone",
    steps: [
      [like()],
      [like({ preview: "Changed" })],
      [
        {
          do: "remove",
          user: "@a",
          actor: "@b",
          type: "LIKE",
          entityType: "rmhark",
          entityId: "p1",
        },
      ],
      [like()],
      [like({ actorId: "@c" })],
      [notice({ actorId: "@a" })],
    ],
  },
  {
    name: "one row for a thread whoever writes, and a preview that is too long",
    steps: [
      [like({ type: "MENTION", dedupeAnyActor: true })],
      [
        like({
          type: "MENTION",
          dedupeAnyActor: true,
          actorId: "@c",
          link: "/p/2",
          preview: "Later",
        }),
      ],
      [notice({ type: "COMMENT", preview: "é".repeat(400) })],
      [
        like({
          type: "MENTION",
          dedupeAnyActor: true,
          preview: "é".repeat(400),
        }),
      ],
    ],
  },
  {
    name: "what was turned off, and what cannot be",
    seed: {
      notification_preference: [
        {
          userId: "@a",
          likes: false,
          system: false,
          matrix: { economy: { inapp: false } },
        },
      ],
    },
    steps: [
      [like()],
      [notice({ type: "FOLLOW" })],
      [
        notice({
          type: "SYSTEM",
          entityType: "tip",
          entityId: "1",
          category: "economy",
        }),
      ],
      [
        notice({
          type: "SYSTEM",
          entityType: "moderation",
          entityId: "1",
          actorId: null,
          key: "coins-added",
          params: { amount: 1500, reason: "a {{reason}}" },
        }),
      ],
      [
        notice({
          type: "SYSTEM",
          entityType: "other",
          entityId: "1",
          preview: "Muted",
        }),
      ],
    ],
  },
  {
    name: "a block in either direction",
    seed: {
      user_block: [{ id: "block-@a", blockerId: "@b", blockedId: "@a" }],
    },
    steps: [
      [like()],
      [notice({ type: "SYSTEM", entityType: "security", entityId: "1" })],
      [
        {
          do: "dispatch",
          notice: {
            userId: "@a",
            actorId: "@b",
            type: "SYSTEM",
            category: "economy",
            preview: "no",
          },
        },
      ],
    ],
  },
  {
    name: "a conversation that is muted or for mentions only",
    seed: {
      conversation_pref: [
        {
          userId: "@a",
          scopeKey: "post:muted",
          muteUntil: "2099-01-01T00:00:00.000Z",
          updatedAt: now(),
        },
        {
          userId: "@a",
          scopeKey: "post:mentions",
          mentionsOnly: true,
          updatedAt: now(),
        },
        {
          userId: "@a",
          scopeKey: "post:over",
          muteUntil: "2001-01-01T00:00:00.000Z",
          updatedAt: now(),
        },
      ],
    },
    steps: [
      [notice({ type: "COMMENT", conversationKey: "post:muted" })],
      [
        notice({
          type: "COMMENT",
          conversationKey: "post:mentions",
          entityType: "rmhark",
          entityId: "1",
        }),
      ],
      [
        notice({
          type: "COMMENT",
          conversationKey: "post:mentions",
          addressed: true,
          entityType: "rmhark",
          entityId: "2",
        }),
      ],
      [notice({ type: "MENTION", conversationKey: "post:mentions" })],
      [
        notice({
          type: "COMMENT",
          conversationKey: "post:over",
          entityType: "rmhark",
          entityId: "3",
        }),
      ],
      [
        {
          do: "dispatch",
          notice: {
            userId: "@a",
            type: "COMMENT",
            category: "replies",
            conversationKey: "post:muted",
          },
        },
      ],
    ],
  },
  {
    name: "quiet hours hold the push, and the gateway heeds the grid",
    seed: {
      notification_preference: [
        {
          userId: "@a",
          quietStart: 0,
          quietEnd: 1439,
          tz: "europe/BERLIN",
          matrix: { follows: { push: false }, events: { inapp: false } },
        },
      ],
    },
    steps: [
      [like({ preview: "Held" })],
      [notice({ type: "FOLLOW", entityType: "user", entityId: "u" })],
      [notice({ type: "REPOST", preview: null })],
      [
        {
          do: "dispatch",
          notice: {
            userId: "@a",
            type: "SYSTEM",
            category: "events",
            entityType: "event",
            entityId: "e1",
            key: "event-starts-soon",
            params: { title: "Game night" },
            link: "/events/1",
            groupKey: "event:e1",
          },
        },
      ],
      [
        {
          do: "dispatch",
          notice: {
            userId: "@a",
            type: "SYSTEM",
            category: "system",
            preview: "Now",
            skipPush: false,
          },
          critical: true,
        },
      ],
      [
        {
          do: "dispatch",
          notice: { userId: "@a", type: "SYSTEM", category: "follows" },
        },
      ],
    ],
  },
];

const db = new pg.Pool({
  connectionString: process.env.DATABASE_URL,
  options: "-c timezone=UTC",
});
afterAll(() => db.end());

/** The case with its own members, for one side. */
function named<T>(value: T, side: string, index: number): T {
  return JSON.parse(
    JSON.stringify(value).replace(
      /@([abc])/g,
      (_m, who) => `eff-${run}-${index}-${side}-${who}`,
    ),
  );
}

async function seed(one: Case, side: string, index: number) {
  for (const who of MEMBERS) {
    const id = named(`@${who}`, side, index);
    await insert(db, "user", [
      {
        id,
        email: `${id}@example.test`,
        name: who,
        updatedAt: now(),
        createdAt: now(),
        emailVerified: false,
      },
    ]);
  }
  for (const [table, rows] of Object.entries(one.seed ?? {}))
    await insert(db, table, named(rows, side, index));
}

const SNAPSHOT: Record<string, string> = {
  profiles: `select "userId", coins::text, xp, "updatedAt" > "createdAt" - interval '1 minute' as touched from user_profile where "userId" like $1`,
  ledger: `select "senderId", "recipientId", amount::text, type::text, note, "entityType", "entityId", "idempotencyKey", length(id) as id from coin_transaction where coalesce("senderId", "recipientId") like $1`,
  notifications: `select "userId", "actorId", type::text, "entityType", "entityId", preview, "previewKey", "previewParams", link, read, "groupKey", length(id) as id from notification where "userId" like $1`,
  held: `select "userId", category, channel, payload - 'nid' as payload, "dedupeKey", "flushedAt" from held_notification where "userId" like $1`,
  limits: `select "userId", "spendNoticeMonth" from user_play_limits where "userId" like $1`,
};

async function snapshot(side: string, index: number) {
  const out: Record<string, string[]> = {};
  const mine = `eff-${run}-${index}-${side}-%`;
  for (const [name, sql] of Object.entries(SNAPSHOT)) {
    const { rows } = await db.query(sql, [mine]);
    out[name] = rows
      .map((row) => JSON.stringify(row).replaceAll(`-${index}-${side}-`, "-"))
      .sort();
  }
  return out;
}

async function node(one: Case, index: number): Promise<unknown[]> {
  const ledger = await import("@/lib/economy/ledger.server");
  const { awardCoins } = await import("@/lib/coins.server");
  const notifications = await import("@/lib/notifications.server");
  const { dispatch } = await import("@/lib/notify/dispatch.server");
  const { notice: noticed } = await import("@/lib/notifications/notice-keys");

  const moved = async (
    work: Promise<{ applied: boolean; replayed: boolean }>,
  ) => {
    try {
      const { applied, replayed } = await work;
      return { applied, replayed };
    } catch (error) {
      return { error: (error as { code?: string }).code ?? String(error) };
    }
  };
  const call = async (c: Call) => {
    const opts = {
      type: c.type,
      note: c.note,
      entityType: c.entityType,
      entityId: c.entityId,
      idempotencyKey: c.key,
      toMember: c.toMember,
    };
    switch (c.do) {
      case "award":
        return awardCoins(c.user, c.amount, opts);
      case "credit":
        return moved(ledger.creditCoins(c.user, c.amount, opts));
      case "debit":
        return moved(ledger.debitCoins(c.user, c.amount, opts));
      case "transfer":
        return moved(
          ledger.transferCoins(c.user, c.to, c.amount, { ...opts, fee: c.fee }),
        );
      case "topUp":
        return moved(
          ledger.creditCoins(c.user, c.amount, {
            ...opts,
            onlyIfBalanceBelow: c.below,
          }),
        );
      case "remove":
        await notifications.removeNotification({
          userId: c.user,
          actorId: c.actor,
          type: c.type,
          entityType: c.entityType,
          entityId: c.entityId,
        });
        return null;
      default: {
        const { key, params, ...given } = c.notice;
        const input = {
          ...given,
          preview: key ? noticed(key, params) : given.preview,
        };
        if (c.do === "notify") return notifications.deliverNotification(input);
        await dispatch({
          ...input,
          scopeKey: given.conversationKey,
          isMention: given.addressed,
          urgency: c.critical ? "critical" : "normal",
        });
        return null;
      }
    }
  };
  const results = [];
  for (const step of named(one.steps, "n", index))
    results.push(await Promise.all(step.map(call)));
  // What Node does without waiting for it.
  await new Promise((done) => setTimeout(done, 200));
  return results;
}

async function rust(one: Case, index: number): Promise<unknown[]> {
  const { NOTICE_TEMPLATES } = await import("@/lib/notifications/notice-keys");
  const input = JSON.stringify({
    notices: NOTICE_TEMPLATES,
    steps: named(one.steps, "r", index),
  });
  return JSON.parse(
    execFileSync(RUNNER, { input, encoding: "utf8" })
      .trim()
      .split("\n")
      .at(-1)!,
  );
}

/** What the steps of one call each at once may answer in either order. */
const unordered = (results: unknown[]) =>
  results.map((step) =>
    (step as unknown[]).map((r) => JSON.stringify(r)).sort(),
  );

describe.skipIf(!process.env.RUST_EFFECTS)(
  "coins and notifications in Rust",
  () => {
    it.each(cases.map((one, index) => [one.name, one, index] as const))(
      "%s",
      async (_name, one, index) => {
        await seed(one, "n", index);
        await seed(one, "r", index);
        const said = {
          node: await node(one, index),
          rust: await rust(one, index),
        };
        expect(unordered(said.rust)).toEqual(unordered(said.node));
        expect(await snapshot("r", index)).toEqual(await snapshot("n", index));
      },
    );
  },
);

/** `http_ece`, which web-push seals with: what it can open, a browser can. */
const ece = createRequire(
  createRequire(join(import.meta.dirname, "../../package.json")).resolve(
    "web-push",
  ),
)("http_ece");

/** The fake push service: it keeps what it was sent, and says that `/gone` is. */
function pushService() {
  const got: { url: string; headers: Record<string, any>; body: Buffer }[] = [];
  const server = createServer((request, response) => {
    const chunks: Buffer[] = [];
    request.on("data", (chunk) => chunks.push(chunk));
    request.on("end", () => {
      got.push({
        url: request.url!,
        headers: request.headers,
        body: Buffer.concat(chunks),
      });
      response.writeHead(request.url === "/gone" ? 410 : 201).end();
    });
  });
  return { got, server };
}

function pair() {
  const ecdh = createECDH("prime256v1");
  ecdh.generateKeys();
  return ecdh;
}

describe.skipIf(!process.env.RUST_EFFECTS)("web push in Rust", () => {
  it("seals what the device opens, signs what the service checks, and forgets a subscription that is gone", async () => {
    const vapid = pair();
    const device = pair();
    const auth = randomBytes(16).toString("base64url");
    const user = `eff-${run}-push`;
    await insert(db, "user", [
      {
        id: user,
        email: `${user}@example.test`,
        name: "p",
        updatedAt: now(),
        createdAt: now(),
        emailVerified: false,
      },
    ]);
    const service = pushService();
    await new Promise<void>((done) =>
      service.server.listen(0, "127.0.0.1", done),
    );
    const origin = `http://127.0.0.1:${(service.server.address() as { port: number }).port}`;
    for (const path of ["/here", "/gone"]) {
      await insert(db, "push_subscription", [
        {
          id: `${user}${path}`,
          userId: user,
          endpoint: origin + path,
          p256dh: device.getPublicKey("base64url"),
          auth,
        },
      ]);
    }
    const keys = {
      public: vapid.getPublicKey("base64url"),
      private: vapid.getPrivateKey("base64url"),
    };
    const input = JSON.stringify({
      notices: {},
      steps: [
        [
          {
            do: "notify",
            notice: {
              userId: user,
              type: "MENTION",
              entityType: "rmhark",
              entityId: "p9",
              preview: "Grüße 👋",
              link: "/p/9",
            },
          },
        ],
      ],
    });
    const child = await new Promise<string>((done, fail) => {
      const running = execFile(
        RUNNER,
        {
          env: {
            ...process.env,
            WEB_RS_PUSH_FAKE: "1",
            VAPID_PUBLIC_KEY: keys.public,
            VAPID_PRIVATE_KEY: keys.private,
          },
        },
        (error, stdout) => (error ? fail(error) : done(stdout)),
      );
      running.stdin!.end(input);
    });
    expect(child).toContain("true");
    service.server.close();

    expect(service.got.map((one) => one.url).sort()).toEqual([
      "/gone",
      "/here",
    ]);
    const sent = service.got.find((one) => one.url === "/here")!;
    expect(sent.headers).toMatchObject({
      ttl: "86400",
      urgency: "normal",
      "content-encoding": "aes128gcm",
      "content-type": "application/octet-stream",
    });
    const opened = JSON.parse(
      ece
        .decrypt(sent.body, {
          version: "aes128gcm",
          privateKey: device,
          authSecret: auth,
        })
        .toString(),
    );
    expect(opened).toEqual({
      title: "You were mentioned",
      body: "Grüße 👋",
      url: "/p/9",
      tag: "rmhark:p9",
      nid: expect.any(String),
      actions: [
        { action: "like", title: "Like" },
        { action: "mark-read", title: "Mark as read" },
      ],
    });

    const [, token, key] = /^vapid t=([^,]+), k=(.+)$/.exec(
      sent.headers.authorization,
    )!;
    expect(key).toBe(keys.public);
    const [head, claims, signature] = token!.split(".");
    const point = vapid.getPublicKey();
    const publicKey = createPublicKey({
      format: "jwk",
      key: {
        kty: "EC",
        crv: "P-256",
        x: point.subarray(1, 33).toString("base64url"),
        y: point.subarray(33).toString("base64url"),
      },
    });
    expect(
      verify(
        "sha256",
        Buffer.from(`${head}.${claims}`),
        { key: publicKey, dsaEncoding: "ieee-p1363" },
        Buffer.from(signature!, "base64url"),
      ),
    ).toBe(true);
    const said = JSON.parse(Buffer.from(claims!, "base64url").toString());
    expect(said).toMatchObject({
      aud: origin,
      sub: "mailto:admin@rmhstudios.com",
    });
    expect(said.exp - Date.now() / 1000).toBeGreaterThan(11 * 3600);

    const left = await db.query(
      `select endpoint from push_subscription where "userId" = $1`,
      [user],
    );
    expect(left.rows.map((row) => row.endpoint)).toEqual([`${origin}/here`]);
  });
});

describe.skipIf(!process.env.RUST_EFFECTS)("mail in Rust", () => {
  it("asks the provider for the same, once per key, five security mails an hour", async () => {
    const got: { path: string; key: string; body: unknown }[] = [];
    const server = createServer((request, response) => {
      let body = "";
      request.on("data", (chunk) => (body += chunk));
      request.on("end", () => {
        got.push({
          path: request.url!,
          key: request.headers.authorization!,
          body: JSON.parse(body),
        });
        const refused = body.includes("refuse me");
        response
          .writeHead(refused ? 422 : 200, {
            "content-type": "application/json",
          })
          .end(refused ? '{"name":"no"}' : "{}");
      });
    });
    await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
    const fake = `http://127.0.0.1:${(server.address() as { port: number }).port}`;

    const mail = (to: string, more: Call = {}) => ({
      to,
      subject: "Hi “x”",
      html: "<p>é</p>",
      ...more,
    });
    const steps = (user: string): Call[] => [
      {
        do: "mail",
        mails: [
          mail("a@example.test", {
            text: "é",
            headers: { "List-Unsubscribe": "<x>" },
          }),
        ],
      },
      { do: "mail", mails: [mail("1@steam.placeholder.invalid")] },
      { do: "mail", mails: [mail("a@example.test", { subject: "refuse me" })] },
      {
        do: "batch",
        mails: [
          mail("a@example.test"),
          mail("1@x.placeholder.invalid"),
          mail("b@example.test", { text: "" }),
        ],
      },
      {
        do: "mail",
        user,
        dedupeKey: "k1",
        kind: "service",
        mails: [mail("a@example.test")],
      },
      {
        do: "mail",
        user,
        dedupeKey: "k1",
        kind: "service",
        mails: [mail("a@example.test")],
      },
      {
        do: "mail",
        user,
        dedupeKey: "k2",
        kind: "service",
        mails: [mail("a@example.test", { subject: "refuse me" })],
      },
      {
        do: "mail",
        user,
        dedupeKey: "k2",
        kind: "service",
        mails: [mail("a@example.test")],
      },
      ...[1, 2, 3, 4, 5, 6].map((n) => ({
        do: "mail",
        user,
        dedupeKey: `s${n}`,
        kind: "security",
        mails: [mail("a@example.test")],
      })),
    ];
    const members = ["n", "r"].map((side) => `eff-${run}-mail-${side}`);
    for (const id of members) {
      await insert(db, "user", [
        {
          id,
          email: `${id}@example.test`,
          name: "m",
          updatedAt: now(),
          createdAt: now(),
          emailVerified: false,
        },
      ]);
    }

    const env = {
      RESEND_API_KEY: "re_test",
      EMAIL_FROM: "Test <t@example.test>",
    };
    Object.assign(process.env, env);
    const real = globalThis.fetch;
    globalThis.fetch = (input, init) =>
      real(String(input).replace("https://api.resend.com", fake), init);
    const node: unknown[] = [];
    try {
      const { sendEmail, sendEmailBatch } =
        await import("@/lib/email/send.server");
      const { sendOnce } = await import("@/lib/email/deliveries.server");
      for (const c of steps(members[0]!)) {
        if (c.do === "batch") node.push(await sendEmailBatch(c.mails));
        else if (c.dedupeKey)
          node.push(
            await sendOnce({
              ...c.mails[0],
              userId: c.user,
              kind: c.kind,
              dedupeKey: c.dedupeKey,
            }),
          );
        else node.push(await sendEmail(c.mails[0]));
      }
    } finally {
      globalThis.fetch = real;
    }
    const fromNode = got.splice(0);

    const input = JSON.stringify({
      notices: {},
      steps: steps(members[1]!).map((c) => [c]),
    });
    const said = await new Promise<string>((done, fail) => {
      const running = execFile(
        RUNNER,
        { env: { ...process.env, ...env, WEB_RS_MAIL_FAKE: fake } },
        (error, stdout) => (error ? fail(error) : done(stdout)),
      );
      running.stdin!.end(input);
    });
    server.close();
    expect(
      (JSON.parse(said.trim().split("\n").at(-1)!) as unknown[][]).map(
        (step) => step[0],
      ),
    ).toEqual(node);
    expect(got).toEqual(fromNode);
    const log = async (id: string) =>
      (
        await db.query(
          `select kind, "dedupeKey" from email_delivery where "userId" = $1 order by "dedupeKey"`,
          [id],
        )
      ).rows;
    expect(await log(members[1]!)).toEqual(await log(members[0]!));
  });
});

describe.skipIf(!process.env.RUST_EFFECTS)("outgoing webhooks in Rust", () => {
  it("sends the same, signed, and records it the same", async () => {
    let got: { path: string; headers: Record<string, any>; body: string }[] =
      [];
    const server = createServer((request, response) => {
      let body = "";
      request.on("data", (chunk) => (body += chunk));
      request.on("end", () => {
        got.push({ path: request.url!, headers: request.headers, body });
        response.writeHead(request.url!.startsWith("/fail") ? 500 : 204).end();
      });
    });
    await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
    const fake = `http://127.0.0.1:${(server.address() as { port: number }).port}`;

    const sides = ["n", "r"] as const;
    for (const side of sides) {
      const user = `eff-${run}-hook-${side}`;
      await insert(db, "user", [
        {
          id: user,
          email: `${user}@example.test`,
          name: "h",
          updatedAt: now(),
          createdAt: now(),
          emailVerified: false,
        },
      ]);
      const endpoint = (name: string, more: Call = {}) => ({
        id: `${user}-${name}`,
        userId: user,
        url: `${fake}/${name}`,
        secret: "whsec_current",
        events: ["post.created"],
        updatedAt: now(),
        ...more,
      });
      await insert(db, "webhook_endpoint", [
        endpoint("ok", {
          failureCount: 3,
          previousSecret: "whsec_before",
          previousSecretExpiresAt: "2099-01-01T00:00:00.000Z",
        }),
        endpoint("fail-19", { events: ["*"], failureCount: 19 }),
        endpoint("other", {
          events: ["follow.created"],
          previousSecret: "whsec_old",
          previousSecretExpiresAt: "2001-01-01T00:00:00.000Z",
        }),
        endpoint("off", { enabled: false }),
        endpoint("banned", { adminDisabledAt: now() }),
      ]);
    }
    const steps = (user: string): Call[] => [
      {
        do: "emit",
        user,
        event: "post.created",
        data: { id: "p1", text: "é “x”", n: 1.5, list: [null, true] },
      },
      {
        do: "deliverTo",
        endpoint: `${user}-other`,
        event: "ping",
        data: { event: "ping", created: "2026-01-01T00:00:00.000Z", data: {} },
      },
      { do: "deliverTo", endpoint: `${user}-banned`, event: "ping", data: {} },
    ];

    const { emitWebhookEvent, deliverToEndpoint } =
      await import("@/lib/webhooks/emit.server");
    const [emitted, pinged, refused] = steps(`eff-${run}-hook-n`);
    await emitWebhookEvent(emitted!.user, emitted!.event, emitted!.data);
    await new Promise((done) => setTimeout(done, 300));
    await deliverToEndpoint(pinged!.endpoint, pinged!.event, {
      event: "ping",
      created: "2026-01-01T00:00:00.000Z",
      data: {},
    });
    expect(await deliverToEndpoint(refused!.endpoint, "ping", {})).toBeNull();
    const fromNode = got;
    got = [];

    // The console's ping hands over a whole payload in Node; in Rust only its data, the rest being made here.
    const ours = steps(`eff-${run}-hook-r`);
    ours[1] = { ...ours[1], data: {} };
    const said = await new Promise<string>((done, fail) => {
      const running = execFile(
        RUNNER,
        { env: { ...process.env, WEB_RS_WEBHOOK_FAKE: "1" } },
        (error, stdout) => (error ? fail(error) : done(stdout)),
      );
      running.stdin!.end(
        JSON.stringify({ notices: {}, steps: ours.map((c) => [c]) }),
      );
    });
    server.close();
    expect(
      (JSON.parse(said.trim().split("\n").at(-1)!) as unknown[][])[2],
    ).toEqual([false]);

    const { verifyWebhookSignature } = await import("@/lib/webhooks/signature");
    const read = (requests: typeof got) =>
      requests
        .map(({ path, headers, body }) => {
          expect(
            verifyWebhookSignature(
              "whsec_current",
              headers["x-rmh-signature"],
              body,
            ),
          ).toBe(true);
          expect(
            verifyWebhookSignature(
              "whsec_before",
              headers["x-rmh-signature"],
              body,
            ),
          ).toBe(path === "/ok");
          expect(
            verifyWebhookSignature(
              "whsec_old",
              headers["x-rmh-signature"],
              body,
            ),
          ).toBe(false);
          const sent = JSON.parse(body);
          expect(headers["x-rmh-delivery"]).toBe(sent.id);
          return {
            path,
            keys: Object.keys(sent),
            event: sent.event,
            data: sent.data,
            headers: [
              headers["content-type"],
              headers["user-agent"],
              headers["x-rmh-event"],
            ],
          };
        })
        .sort((a, b) => a.path.localeCompare(b.path));
    expect(read(got)).toEqual(read(fromNode));
    expect(got).toHaveLength(3);

    const rows = async (side: string) => {
      const user = `eff-${run}-hook-${side}`;
      const { rows } = await db.query(
        `select replace("endpointId", $1, '') as endpoint, d.event, d.payload - 'created' as payload, status::text, attempts, "responseStatus", error,
           "deliveredAt" is not null as arrived, "nextAttemptAt" - now() between interval '-10 seconds' and interval '2 minutes' as soon
         from webhook_delivery d where "endpointId" like $1 || '%' order by 1, 2`,
        [user],
      );
      const endpoints = await db.query(
        `select replace(id, $1, '') as id, "failureCount", enabled, "lastDeliveryAt" is not null as sent from webhook_endpoint where "userId" = $1 order by 1`,
        [user],
      );
      return { deliveries: rows, endpoints: endpoints.rows };
    };
    expect(await rows("r")).toEqual(await rows("n"));
  });
});
