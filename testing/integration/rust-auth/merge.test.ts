/**
 * Joining an empty account to another in Rust (web-rs/crates/api/src/auth/merge.rs) beside
 * lib/auth/consolidation.server.ts: the same answers and rows, and a merge started by one server finished by the other.
 */
import { expect, it } from "vitest";
import {
  NODE,
  RUST,
  describeRust,
  member,
  plain,
  send,
  shape,
  sql,
  type Got,
  type Sent,
} from "./lib";

const BOTH = [NODE, RUST] as const;
const other = (base: string) => (base === NODE ? RUST : NODE);
const post = (base: string, path: string, sent: Sent = {}) =>
  send(base, path, { method: "POST", body: {}, ...sent });

function alike(got: Got) {
  const made = shape(got);
  return {
    ...made,
    body: plain(made.body)
      .replace(/"expiresAt":\d+/g, '"expiresAt":<at>')
      .replace(/"name":"[^"]*"/g, '"name":"<name>"'),
    setCookies: made.setCookies.map((c) =>
      c.replace(/(account_merge)=[^;]+/, "$1=<value>"),
    ),
  };
}

const merge = (got: Got) =>
  got.setCookies
    .map((line) => line.split(";")[0]!)
    .find(
      (pair) =>
        pair.startsWith("better-auth.account_merge=") && !pair.endsWith("="),
    )!;

/** A new member whose only way in is Discord. */
async function empty() {
  const who = await member("empty");
  await sql(
    `update account set "providerId" = 'discord', "accountId" = $2, password = null where "userId" = $1`,
    [who.id, `d-${who.id}`],
  );
  return who;
}

/** Signs `who` in after an intent, into the browser that holds it. */
async function target(cookie: string) {
  const who = await member("target");
  const got = await post(NODE, "/sign-in/email", {
    body: { email: who.email, password: who.password },
    cookie,
  });
  expect(got.status, got.text).toBe(200);
  return { ...who, cookie: got.cookie };
}

async function rows(from: string, to: string) {
  await new Promise((done) => setTimeout(done, 500));
  const count = async (text: string, id: string) =>
    (
      await sql<{ n: number }>(`select count(*)::int as n from ${text}`, [id])
    )[0]!.n;
  return {
    from: await count('"user" where id = $1', from),
    fromSessions: await count('session where "userId" = $1', from),
    moved: await sql(
      'select "providerId", password is null as bare from account where "userId" = $1 order by 1',
      [to],
    ),
    passkeys: await count('passkey where "userId" = $1', to),
    audit: (
      await sql<{
        action: string;
        targetType: string;
        targetId: string;
        detail: string;
      }>(
        'select action, "targetType", "targetId", detail from admin_audit_log where "adminId" = $1',
        [to],
      )
    ).map((a) => [
      a.action,
      a.targetType,
      a.targetId === from,
      a.detail.replace(from, "<from>"),
    ]),
    events: await sql(
      `select kind, detail, "sessionId", device from security_event where "userId" = $1 and kind = 'account_merged'`,
      [to],
    ),
    notices: await sql(
      `select type::text, "entityType", "entityId", preview, link from notification where "userId" = $1 and "entityId" like 'sign-in-methods:%'`,
      [to],
    ),
    mail: (
      await sql<{ dedupeKey: string }>(
        `select "dedupeKey" from email_delivery where "userId" = $1 and "dedupeKey" like 'security:sign-in-change%'`,
        [to],
      )
    ).map((m) => m.dedupeKey.replace(/\d+$/, "<bucket>")),
  };
}

describeRust("account merge", () => {
  it("refuses what Node refuses, in its words", async () => {
    const plainMember = await member("password-only");
    const busy = await empty();
    const posted = await send(NODE, "/api/rmharks", {
      body: { content: "history" },
      cookie: busy.cookie,
    });
    expect(posted.status, posted.text).toBe(201);
    const stale = await empty();
    await sql(
      `update session set "createdAt" = "createdAt" - interval '11 minutes' where "userId" = $1`,
      [stale.id],
    );
    const cases: [string, Sent][] = [
      ["/account-merge/eligibility", { method: "GET" }],
      [
        "/account-merge/eligibility",
        { method: "GET", cookie: plainMember.cookie },
      ],
      ["/account-merge/eligibility", { method: "GET", cookie: busy.cookie }],
      ["/account-merge/start", {}],
      ["/account-merge/start", { cookie: plainMember.cookie }],
      ["/account-merge/start", { cookie: busy.cookie }],
      ["/account-merge/start", { cookie: stale.cookie }],
      [
        "/account-merge/start",
        { cookie: busy.cookie, origin: "https://evil.example" },
      ],
      ["/account-merge/pending", { method: "GET" }],
      ["/account-merge/pending", { method: "GET", cookie: plainMember.cookie }],
      ["/account-merge/confirm", {}],
      ["/account-merge/confirm", { cookie: plainMember.cookie }],
      [
        "/account-merge/confirm",
        {
          cookie: `${plainMember.cookie}; better-auth.account_merge=forged.value`,
        },
      ],
      [
        "/account-merge/confirm",
        { cookie: plainMember.cookie, origin: "https://evil.example" },
      ],
      ["/account-merge/cancel", {}],
      ["/account-merge/cancel", { cookie: plainMember.cookie }],
      [
        "/account-merge/cancel",
        { cookie: plainMember.cookie, origin: "https://evil.example" },
      ],
    ];
    for (const [path, sent] of cases) {
      const call = (base: string) =>
        send(
          base,
          path,
          sent.method === "GET" ? sent : { method: "POST", body: {}, ...sent },
        );
      const [node, rust] = [await call(NODE), await call(RUST)];
      expect(
        alike(rust),
        `${path} ${sent.cookie ? "signed" : "anonymous"}`,
      ).toEqual(alike(node));
    }
  });

  it("starts the same, and either server finishes it", async () => {
    const seen: Record<string, unknown[]> = {};
    for (const [first, then] of [
      [NODE, NODE],
      [RUST, RUST],
      [NODE, RUST],
      [RUST, NODE],
    ] as const) {
      const b = await empty();
      await sql(
        `insert into passkey (id, "publicKey", "userId", "credentialID", counter, "deviceType", "backedUp") values ($1, 'k', $2, $1, 0, 'multiDevice', true)`,
        [`pk-${b.id}`, b.id],
      );
      const eligible = await send(first, "/account-merge/eligibility", {
        cookie: b.cookie,
      });
      await post(first, "/account-merge/start", { cookie: b.cookie });
      const fresh = await post(NODE, "/sign-up/email", {
        body: {
          name: "x",
          email: `x-${b.id}@example.test`,
          password: "correct horse 9",
        },
      });
      expect(fresh.status).toBe(200);
      // The first start ended its sessions, so it signs in again for the second, which replaces the intent.
      await sql(
        `insert into session (id, "userId", token, "expiresAt", "createdAt", "updatedAt")
         select 'again-' || $1, $1, 'again' || $1, now() + interval '1 day', now() at time zone 'utc', now()`,
        [b.id],
      );
      const signed = await signedCookie(`again${b.id}`);
      const start = await post(first, "/account-merge/start", {
        cookie: signed,
      });
      expect(start.status, start.text).toBe(200);
      const intents = await sql<{
        identifier: string;
        value: string;
        lives: number;
        updatedAt: Date;
      }>(
        `select identifier, value, round(extract(epoch from "expiresAt" - "createdAt"))::int as lives, "updatedAt" from verification where identifier like 'account-merge:%' and value like $1`,
        [`%"${b.id}"%`],
      );
      const a = await target(merge(start));
      const pending = await send(then, "/account-merge/pending", {
        cookie: a.cookie,
      });
      const confirm = await post(then, "/account-merge/confirm", {
        cookie: a.cookie,
      });
      const replay = await post(then, "/account-merge/confirm", {
        cookie: a.cookie,
      });
      seen[`${first}>${then}`] = [
        alike(eligible),
        alike(start),
        intents.map((i) => [
          i.identifier.replace(/[0-9a-f]{64}$/, "<hash>"),
          i.value.replace(b.id, "<b>").replace(/\d{13}/g, "<at>"),
          i.lives,
          i.updatedAt !== null,
        ]),
        alike(pending),
        alike(confirm),
        alike(replay),
        await rows(b.id, a.id),
      ];
    }
    const all = Object.values(seen).map((s) =>
      JSON.parse(JSON.stringify(s).replaceAll(/pk-<id>/g, "pk")),
    );
    for (const one of all.slice(1)) expect(one).toEqual(all[0]);
  });

  it("refuses to finish for the wrong account, late, or once the account is in use", async () => {
    const seen: Record<string, unknown[]> = {};
    for (const base of BOTH) {
      const out: unknown[] = [];
      const fresh = async () => {
        const b = await empty();
        const start = await post(other(base), "/account-merge/start", {
          cookie: b.cookie,
        });
        return { b, intent: merge(start) };
      };
      // A session that was there before the intent.
      const old = await member("old");
      let { b, intent } = await fresh();
      const stale = await post(base, "/account-merge/confirm", {
        cookie: `${old.cookie}; ${intent}`,
      });
      out.push(alike(stale));
      // B itself, signed in again.
      await sql(
        `insert into session (id, "userId", token, "expiresAt", "createdAt", "updatedAt")
         select 'same-' || $1, $1, 'same' || $1, now() + interval '1 day', (now() at time zone 'utc') + interval '1 second', now()`,
        [b.id],
      );
      out.push(
        alike(
          await post(base, "/account-merge/confirm", {
            cookie: `${await signedCookie(`same${b.id}`)}; ${intent}`,
          }),
        ),
      );
      out.push(
        alike(
          await send(base, "/account-merge/pending", {
            cookie: `${await signedCookie(`same${b.id}`)}; ${intent}`,
          }),
        ),
      );
      // B in use again while A confirms.
      let a = await target(intent);
      out.push(
        alike(await post(base, "/account-merge/confirm", { cookie: a.cookie })),
      );
      out.push((await rows(b.id, a.id)).from);
      // B has history since the start.
      ({ b, intent } = await fresh());
      await sql(
        `update account set "providerId" = 'credential', "accountId" = $1 where "userId" = $1`,
        [b.id],
      );
      a = await target(intent);
      out.push(
        alike(await post(base, "/account-merge/confirm", { cookie: a.cookie })),
      );
      out.push(
        alike(await post(base, "/account-merge/confirm", { cookie: a.cookie })),
      );
      // Over.
      ({ b, intent } = await fresh());
      await sql(
        `update verification set value = regexp_replace(value, '"expiresAt":\\d+', '"expiresAt":1') where value like $1`,
        [`%"${b.id}"%`],
      );
      a = await target(intent);
      out.push(
        alike(await send(base, "/account-merge/pending", { cookie: a.cookie })),
      );
      out.push(
        alike(await post(base, "/account-merge/confirm", { cookie: a.cookie })),
      );
      // Given up.
      ({ intent } = await fresh());
      a = await target(intent);
      out.push(
        alike(await post(base, "/account-merge/cancel", { cookie: a.cookie })),
      );
      out.push(
        alike(await post(base, "/account-merge/confirm", { cookie: a.cookie })),
      );
      seen[base] = out;
    }
    expect(seen[RUST]).toEqual(seen[NODE]);
  });

  it("moves once when two confirm at once", async () => {
    for (const [one, two] of [
      [NODE, NODE],
      [RUST, RUST],
      [NODE, RUST],
      [RUST, NODE],
      [NODE, RUST],
      [RUST, NODE],
    ] as const) {
      const b = await empty();
      const intent = merge(
        await post(one, "/account-merge/start", { cookie: b.cookie }),
      );
      const a = await target(intent);
      const c = await target(intent);
      const got = await Promise.all([
        post(one, "/account-merge/confirm", { cookie: a.cookie }),
        post(two, "/account-merge/confirm", { cookie: c.cookie }),
      ]);
      const won = got.filter((g) => g.status === 200);
      expect(won.length, got.map((g) => g.text).join(" ")).toBe(1);
      for (const lost of got.filter((g) => g.status !== 200)) {
        expect([
          "MERGE_SOURCE_CHANGED",
          "MERGE_NOT_ELIGIBLE",
          "MERGE_NO_INTENT",
        ]).toContain(lost.json.code);
      }
      const holders = await sql<{ userId: string }>(
        `select "userId" from account where "accountId" = $1`,
        [`d-${b.id}`],
      );
      expect(holders.map((h) => h.userId)).toEqual([
        got[0]!.status === 200 ? a.id : c.id,
      ]);
      expect(await sql('select 1 from "user" where id = $1', [b.id])).toEqual(
        [],
      );
    }
  });
});

/** The session cookie of a row made by hand. */
async function signedCookie(token: string) {
  const { createHmac } = await import("node:crypto");
  const signature = createHmac("sha256", process.env.BETTER_AUTH_SECRET!)
    .update(token)
    .digest("base64");
  return `better-auth.session_token=${encodeURIComponent(`${token}.${signature}`)}`;
}
