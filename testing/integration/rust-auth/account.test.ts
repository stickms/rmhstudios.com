// Passwords, addresses and the account itself (auth/account*, and what sign-up and sign-in send): each case on Node and
// on Rust, answer, cookies and rows. Run as lib.ts says, with RUST_AUTH_URL for the port. Neither server has
// RESEND_API_KEY, so no mail leaves. A link or a code of a mail is not to be had here: rows and signed links are made
// as Better Auth makes them, and given to both.
import { createHash, createHmac, randomBytes } from "node:crypto";
import { expect, it } from "vitest";
import {
  NODE,
  ORIGIN,
  RUST,
  describeRust,
  freshEmail,
  freshIp,
  member,
  plain,
  send,
  sql,
  type Got,
  type Sent,
} from "./lib";

type Member = Awaited<ReturnType<typeof member>>;
const SERVERS = [NODE, RUST] as const;
const sleep = (ms: number) => new Promise((done) => setTimeout(done, ms));
const b64 = (value: string | Buffer) =>
  Buffer.from(value).toString("base64url");
const sha = (value: string) => createHash("sha256").update(value).digest();

/** The answer with what is the member's own taken out. */
const shape = (got: Got) => ({
  status: got.status,
  body: plain(got.text)
    .replace(/[a-z-]+-[a-z0-9]+-\d+@example\.test/g, "<email>")
    .replace(/"handle":"[^"]*"/g, '"handle":"<handle>"'),
  headers: got.headers,
  setCookies: got.setCookies.map(plain),
});

async function ready(of = "acct"): Promise<Member> {
  const who = await member(of);
  await sleep(250);
  return who;
}

/** One case on both servers, each with a member of its own. The two answers have to be one. */
async function both(
  path: string,
  sent: (who: Member) => Sent | Promise<Sent>,
  who?: () => Promise<Member>,
) {
  const out: { got: Got; who: Member; rows: unknown }[] = [];
  for (const base of SERVERS) {
    const one = await (who ?? ready)();
    const got = await send(base, path, await sent(one));
    await sleep(300);
    out.push({ got, who: one, rows: await rows(one) });
  }
  const [node, rust] = out as [(typeof out)[number], (typeof out)[number]];
  expect(shape(rust.got)).toEqual(shape(node.got));
  expect(rust.rows).toEqual(node.rows);
  return { node, rust };
}

/** What a member has in the tables, without what differs from one member to the next. */
async function rows(who: Member) {
  const one = (text: string) => sql(text, [who.id]);
  return {
    user: await one(`select name = 'acct' as "sameName", case when name = 'acct' then null else name end as name, image,
      "emailVerified", email like 'moved-%' as moved, "deletionScheduledAt" from "user" where id = $1`),
    sessions: await one(
      `select count(*)::int as n from session where "userId" = $1`,
    ),
    accounts: await one(
      `select "providerId", password is not null as password from account where "userId" = $1`,
    ),
    events:
      await one(`select kind, device, "sessionId" is not null as session from security_event where "userId" = $1
      order by kind`),
    links:
      await one(`select regexp_replace(identifier, ':.*', '') as kind, length(identifier) as length
      from verification where value = $1`),
    audit: await one(
      `select action, "targetType", detail from admin_audit_log where "targetId" = $1`,
    ),
    notices:
      await one(`select "entityType", preview, link from notification where "userId" = $1 and preview not like
      'New sign-in%' order by preview`),
  };
}

const withCookie =
  (body?: unknown) =>
  (who: Member): Sent => ({ body, cookie: who.cookie });

/** A reset link's row as Better Auth keeps it: under the hash of its name. */
async function resetToken(userId: string, ms = 3_600_000) {
  const token = randomBytes(18).toString("base64url").replace(/[-_]/g, "a");
  await sql(
    `insert into verification (id, identifier, value, "expiresAt", "createdAt", "updatedAt")
       values ($1, $2, $3, $4, now() at time zone 'utc', now() at time zone 'utc')`,
    [
      randomBytes(16).toString("hex"),
      `reset-password:${b64(sha(`reset-password:${token}`))}`,
      userId,
      new Date(Date.now() + ms).toISOString().replace("Z", ""),
    ],
  );
  return token;
}

const codeName = (email: string) => `email-verification-otp-${email}`;
const codeId = (email: string) =>
  b64(sha(`verification:${codeName(email)}`).subarray(0, 24));
async function setCode(
  email: string,
  code: string,
  attempts = 0,
  ms = 600_000,
) {
  await sql(`delete from verification where identifier = $1`, [
    codeName(email),
  ]);
  await sql(
    `insert into verification (id, identifier, value, "expiresAt", "createdAt", "updatedAt")
       values ($1, $2, $3, $4, now() at time zone 'utc', now() at time zone 'utc')`,
    [
      codeId(email),
      codeName(email),
      `${b64(sha(code))}:${attempts}`,
      new Date(Date.now() + ms).toISOString().replace("Z", ""),
    ],
  );
}
const codeRow = (email: string) =>
  sql<{ id: string; value: string }>(
    `select id, value from verification where identifier = $1`,
    [codeName(email)],
  );

/** A link's token as `createEmailVerificationToken` signs it. */
function linkToken(
  claims: Record<string, unknown>,
  age = 3600,
  secret = process.env.BETTER_AUTH_SECRET!,
  alg = "HS256",
) {
  const now = Math.floor(Date.now() / 1000);
  const signed = `${b64(JSON.stringify({ alg }))}.${b64(JSON.stringify({ ...claims, iat: now, exp: now + age }))}`;
  return `${signed}.${alg === "none" ? "" : b64(createHmac("sha256", secret).update(signed).digest())}`;
}

const confirm = (who: Member) =>
  sql(`update "user" set "emailVerified" = true where id = $1`, [who.id]);

describeRust("the account, in Rust as in Node", { timeout: 120_000 }, () => {
  it("ok and error", async () => {
    for (const path of [
      "/ok",
      "/ok?x=1",
      "/error",
      "/error?error=a%3Cb&error_description=x%20y",
      "/error?error=it's_1-&error=b",
      "/error?error=&error_description=",
    ]) {
      const [node, rust] = await Promise.all(
        SERVERS.map((base) => send(base, path)),
      );
      expect(shape(rust!)).toEqual(shape(node!));
    }
  });

  it("update-user", async () => {
    const bodies: unknown[] = [
      {},
      { name: null },
      { name: " " },
      { name: "x".repeat(51) },
      { name: 5 },
      { image: "https://x.test/a.png" },
      { name: "ok", handle: "x" },
      { email: "a@b.co" },
      [],
      '"text"',
      { name: "New Name" },
      { image: null },
      { name: "Both", image: "/images/default/avatar.png" },
    ];
    for (const body of bodies) await both("/update-user", withCookie(body));
    await both("/update-user", () => ({ body: { name: "x" } }));
    await both("/update-user", (who) => ({
      body: { name: "x" },
      cookie: who.cookie,
      origin: "https://evil.test",
    }));
    await both("/update-user", (who) => ({
      body: { name: "x" },
      cookie: who.cookie,
      origin: false,
    }));
    await both("/update-user", (who) => ({
      body: { name: "x", callbackURL: "//evil.test" },
      cookie: who.cookie,
    }));
  });

  it("update-session, delete-user and its callback", async () => {
    for (const body of [{}, { userId: "z" }, []])
      await both("/update-session", withCookie(body));
    await both("/update-session", () => ({ body: {} }));
    for (const body of [
      {},
      [],
      { password: 5 },
      { password: "correct horse 9" },
    ])
      await both("/delete-user", withCookie(body));
    await both("/delete-user", () => ({ body: {} }));
    for (const path of [
      "/delete-user/callback",
      "/delete-user/callback?token=a",
      "/delete-user/callback?token=a&token=b",
      "/delete-user/callback?token=a&callbackURL=https://evil.test",
    ])
      await both(path, withCookie());
  });

  it("asking for a reset link", async () => {
    for (const body of [
      {},
      { email: "no" },
      { email: freshEmail("nobody") },
      { email: "a@b.co", redirectTo: "https://evil.test" },
      { email: "a@b.co", redirectTo: 5 },
    ])
      await both("/request-password-reset", () => ({ body }));
    const { node, rust } = await both("/request-password-reset", (who) => ({
      body: { email: who.email.toUpperCase(), redirectTo: "/reset-password" },
    }));
    for (const one of [node, rust])
      expect((await rows(one.who)).links).toHaveLength(1);
    // A second link retires the first, and one account gets five an hour.
    for (const base of SERVERS) {
      const who = await ready();
      for (let n = 0; n < 7; n++) {
        await send(base, "/request-password-reset", {
          body: { email: who.email },
        });
        await sleep(200);
      }
      expect((await rows(who)).links).toHaveLength(1);
      expect(
        (await rows(who)).events.filter(
          (e: any) => e.kind === "password_reset_requested",
        ),
      ).toHaveLength(5);
    }
    // No password and an address nobody confirmed: no link. A confirmed one gets it.
    for (const base of SERVERS) {
      const who = await ready();
      await sql(`delete from account where "userId" = $1`, [who.id]);
      await send(base, "/request-password-reset", {
        body: { email: who.email },
      });
      await sleep(300);
      expect((await rows(who)).links).toHaveLength(0);
      await confirm(who);
      await send(base, "/request-password-reset", {
        body: { email: who.email },
      });
      await sleep(300);
      expect((await rows(who)).links).toHaveLength(1);
    }
    for (const base of SERVERS) {
      const ip = freshIp();
      const got: Got[] = [];
      for (let n = 0; n < 4; n++)
        got.push(
          await send(base, "/request-password-reset", {
            body: { email: "a@b.co" },
            ip,
          }),
        );
      expect(got.map((g) => g.status)).toEqual([200, 200, 200, 429]);
      expect(got[3]!.text).toBe(
        '{"message":"Too many requests. Please try again later."}',
      );
    }
  });

  it("the link of a reset", async () => {
    const who = await ready();
    const token = await resetToken(who.id);
    const old = await resetToken(who.id, -1000);
    for (const path of [
      `/reset-password/${token}?callbackURL=/reset-password`,
      `/reset-password/${token}?callbackURL=${encodeURIComponent("/r?a=%20b&token=z&token=y&x=1#h")}`,
      `/reset-password/${token}?callbackURL=${encodeURIComponent(`${ORIGIN}/r`)}`,
      "/reset-password/nothing?callbackURL=/r?error=1",
      `/reset-password/${token}?callbackURL=`,
      `/reset-password/${token}`,
      `/reset-password/${token}?callbackURL=https://evil.test`,
      `/reset-password/${token}?callbackURL=//evil.test`,
      `/reset-password/${token}?callbackURL=r`,
      `/reset-password/${token.replace(/^./, (c) => `%${c.charCodeAt(0).toString(16)}`)}?callbackURL=/r`,
    ]) {
      const [node, rust] = await Promise.all(
        SERVERS.map((base) => send(base, path)),
      );
      expect(shape(rust!), path).toEqual(shape(node!));
      expect(rust!.headers.location, path).toBe(node!.headers.location);
    }
    for (const base of SERVERS) {
      const got = await send(base, `/reset-password/${old}?callbackURL=/r`);
      expect(got.headers.location).toBe(`${ORIGIN}/r?error=INVALID_TOKEN`);
    }
  });

  it("a reset", async () => {
    for (const body of [
      {},
      { newPassword: "abc" },
      { newPassword: "abcdefgh" },
      { newPassword: "abcdefgh", token: "nothing" },
      { newPassword: "abc", token: "x" },
    ])
      await both("/reset-password", () => ({ body }));
    await both("/reset-password?token=a&token=b", () => ({
      body: { newPassword: "abcdefgh" },
    }));
    await both("/reset-password", async (who) => ({
      body: { newPassword: "abcdefgh", token: await resetToken(who.id, -1000) },
    }));
    await both("/reset-password", async (who) => ({
      body: { newPassword: "x".repeat(129), token: await resetToken(who.id) },
    }));
    const prepared = async (who: Member) => {
      // An older link of the same account, which the reset retires.
      await resetToken(who.id);
      return { newPassword: "another pass 1", token: await resetToken(who.id) };
    };
    const used: string[] = [];
    const { node, rust } = await both("/reset-password", async (who) => {
      const body = await prepared(who);
      used.push(body.token);
      return { body };
    });
    for (const [n, one] of [node, rust].entries()) {
      const after = await rows(one.who);
      expect(after.sessions).toEqual([{ n: 0 }]);
      expect(after.links).toHaveLength(0);
      expect(after.audit).toEqual([
        {
          action: "account.recovery.completed",
          targetType: "user",
          detail: "password reset by email",
        },
      ]);
      // Used once, on either server.
      for (const base of SERVERS) {
        const again = await send(base, "/reset-password", {
          body: { newPassword: "another pass 2", token: used[n] },
        });
        expect(again.json.code).toBe("INVALID_TOKEN");
      }
      // The new password signs in on the other server.
      const other = SERVERS[1 - n]!;
      const signed = await send(other, "/sign-in/email", {
        body: { email: one.who.email, password: "another pass 1" },
      });
      expect(signed.status).toBe(200);
    }
    // Two at once: one wins.
    for (const base of [NODE, RUST]) {
      const who = await ready();
      const token = await resetToken(who.id);
      const got = await Promise.all(
        [base, base === NODE ? RUST : NODE, base].map((server, n) =>
          send(server, "/reset-password", {
            body: { newPassword: `at once pass ${n}`, token },
          }),
        ),
      );
      expect(got.map((g) => g.status).sort()).toEqual([200, 400, 400]);
    }
    // An account without a password gets one.
    await both("/reset-password", async (who) => {
      await sql(`delete from account where "userId" = $1`, [who.id]);
      return {
        body: {
          newPassword: "another pass 1",
          token: await resetToken(who.id),
        },
      };
    });
  });

  it("changing and checking a password", async () => {
    const good = "correct horse 9";
    for (const body of [
      {},
      { newPassword: "abc", currentPassword: good },
      { newPassword: "abcdefgh", currentPassword: "x".repeat(129) },
      { newPassword: "abcdefgh", currentPassword: "wrong one" },
      { newPassword: "abcdefgh", currentPassword: good },
      {
        newPassword: "abcdefgh",
        currentPassword: good,
        revokeOtherSessions: true,
      },
      {
        newPassword: "abcdefgh",
        currentPassword: good,
        revokeOtherSessions: "yes",
      },
    ])
      await both("/change-password", withCookie(body));
    await both("/change-password", () => ({
      body: { newPassword: "abcdefgh", currentPassword: good },
    }));
    await both("/change-password", async (who) => {
      await sql(`delete from account where "userId" = $1`, [who.id]);
      return {
        body: { newPassword: "abcdefgh", currentPassword: good },
        cookie: who.cookie,
      };
    });
    for (const body of [
      {},
      { password: good },
      { password: "no" },
      { password: "x".repeat(129) },
      { password: "" },
    ])
      await both("/verify-password", withCookie(body));
    await both("/verify-password", () => ({ body: { password: good } }));
    // A session that was ended passes no sensitive path, whatever its cookie's copy says.
    await both("/verify-password", async (who) => {
      await sql(`delete from session where "userId" = $1`, [who.id]);
      return { body: { password: good }, cookie: who.cookie };
    });
    // Both ways: a password changed by one signs in on the other.
    for (const [by, other] of [
      [NODE, RUST],
      [RUST, NODE],
    ] as const) {
      const who = await ready();
      await send(by, "/change-password", {
        body: { newPassword: "changed pass 1", currentPassword: good },
        cookie: who.cookie,
      });
      const signed = await send(other, "/sign-in/email", {
        body: { email: who.email, password: "changed pass 1" },
      });
      expect(signed.status).toBe(200);
    }
  });

  it("a code is made as Node makes it", async () => {
    for (const body of [
      {},
      { email: "a", type: "x" },
      { email: "a", type: "sign-in" },
      { email: "a@b.co", type: "change-email" },
      { email: freshEmail("nobody"), type: "email-verification" },
    ])
      await both("/email-otp/send-verification-otp", () => ({ body }));
    await both("/email-otp/send-verification-otp", () => ({
      body: { email: "a@b.co", type: "sign-in" },
      headers: { "sec-fetch-site": "cross-site", "sec-fetch-mode": "navigate" },
      origin: false,
    }));
    const ids: string[][] = [];
    for (const base of SERVERS) {
      const who = await ready();
      const made: string[] = [];
      for (const server of [base, base === NODE ? RUST : NODE, base]) {
        const got = await send(server, "/email-otp/send-verification-otp", {
          body: { email: who.email.toUpperCase(), type: "email-verification" },
        });
        expect(got.text).toBe('{"success":true}');
        const found = await codeRow(who.email);
        expect(found).toHaveLength(1);
        expect(found[0]!.id).toBe(codeId(who.email));
        expect(found[0]!.value).toMatch(/^[A-Za-z0-9_-]{43}:0$/);
        made.push(found[0]!.value);
      }
      expect(new Set(made).size).toBe(3);
      ids.push(made);
    }
    for (const base of SERVERS) {
      const email = freshEmail("nobody");
      await send(base, "/email-otp/send-verification-otp", {
        body: { email, type: "email-verification" },
      });
      expect(await codeRow(email)).toHaveLength(0);
    }
  });

  it("confirming with a code", async () => {
    const code = (who: Member, otp = "123456", email = who.email): Sent => ({
      body: { email, otp },
    });
    await both("/email-otp/verify-email", () => ({ body: {} }));
    await both("/email-otp/verify-email", () => ({
      body: { email: "no", otp: "1" },
    }));
    await both("/email-otp/verify-email", (who) => code(who));
    await both(
      "/email-otp/verify-email",
      async (who) => (await setCode(who.email, "123456"), code(who, "000000")),
    );
    await both(
      "/email-otp/verify-email",
      async (who) => (await setCode(who.email, "123456", 0, -1000), code(who)),
    );
    await both(
      "/email-otp/verify-email",
      async (who) => (await setCode(who.email, "123456", 5), code(who)),
    );
    // Refused before the code is looked at, so no attempt is spent.
    for (const spoil of [
      `update "user" set "emailVerified" = true where id = $1`,
      `update "user" set "twoFactorEnabled" = true where id = $1`,
      `delete from account where "userId" = $1`,
    ]) {
      const { node, rust } = await both(
        "/email-otp/verify-email",
        async (who) => {
          await setCode(who.email, "123456");
          await sql(spoil, [who.id]);
          return code(who);
        },
      );
      for (const one of [node, rust])
        expect((await codeRow(one.who.email))[0]!.value).toMatch(/:0$/);
    }
    const { node, rust } = await both(
      "/email-otp/verify-email",
      async (who) => (
        await setCode(who.email, "123456"),
        code(who, "123456", who.email.toUpperCase())
      ),
    );
    expect(node.got.status).toBe(200);
    for (const one of [node, rust])
      expect(await codeRow(one.who.email)).toHaveLength(0);
    // Five wrong guesses, shared between the servers, and the right one is too late.
    const who = await ready();
    await setCode(who.email, "123456");
    for (let n = 0; n < 5; n++)
      expect(
        (
          await send(
            SERVERS[n % 2]!,
            "/email-otp/verify-email",
            code(who, "000000"),
          )
        ).json.code,
      ).toBe("INVALID_OTP");
    expect((await codeRow(who.email))[0]!.value).toMatch(/:5$/);
    expect(
      (await send(RUST, "/email-otp/verify-email", code(who))).json.code,
    ).toBe("TOO_MANY_ATTEMPTS");
    // At once, one signs in.
    for (const base of SERVERS) {
      const one = await ready();
      await setCode(one.email, "123456");
      const got = await Promise.all(
        [base, base, NODE, RUST].map((server) =>
          send(server, "/email-otp/verify-email", code(one)),
        ),
      );
      expect(got.filter((g) => g.status === 200)).toHaveLength(1);
    }
  });

  it("send-verification-email", async () => {
    for (const body of [
      {},
      { email: "no" },
      { email: freshEmail("nobody") },
      { email: "a@b.co", callbackURL: "https://evil.test" },
    ])
      await both("/send-verification-email", () => ({ body }));
    await both(
      "/send-verification-email",
      withCookie({ email: "other@example.com" }),
    );
    await both(
      "/send-verification-email",
      async (who) => (
        await confirm(who),
        { body: { email: who.email }, cookie: who.cookie }
      ),
      async () => {
        const who = await ready();
        await confirm(who);
        await sql(`delete from session where "userId" = $1`, [who.id]);
        const signed = await send(NODE, "/sign-in/email", {
          body: { email: who.email, password: who.password },
        });
        await sleep(250);
        return { ...who, cookie: signed.cookie };
      },
    );
    for (const cookie of [true, false]) {
      const { node, rust } = await both("/send-verification-email", (who) => ({
        body: { email: who.email },
        cookie: cookie ? who.cookie : undefined,
      }));
      for (const one of [node, rust])
        expect(await codeRow(one.who.email)).toHaveLength(1);
    }
    const start = Date.now();
    await send(RUST, "/send-verification-email", {
      body: { email: freshEmail("nobody") },
    });
    expect(Date.now() - start).toBeGreaterThanOrEqual(500);
  });

  it("asking to change the address", async () => {
    const to = () => freshEmail("moved");
    await both("/change-email", withCookie({}));
    await both("/change-email", withCookie({ newEmail: "no" }));
    await both(
      "/change-email",
      withCookie({ newEmail: "x@steam.placeholder.invalid" }),
    );
    await both("/change-email", (who) => ({
      body: { newEmail: who.email.toUpperCase() },
      cookie: who.cookie,
    }));
    await both("/change-email", () => ({ body: { newEmail: to() } }));
    await both("/change-email", (who) => ({
      body: { newEmail: to(), callbackURL: "https://evil.test" },
      cookie: who.cookie,
    }));
    const taken = await ready();
    await both("/change-email", withCookie({ newEmail: taken.email }));
    await both("/change-email", withCookie({ newEmail: to() }));
    await both(
      "/change-email",
      async (who) => (
        await confirm(who),
        {
          body: { newEmail: to(), callbackURL: "/settings" },
          cookie: who.cookie,
        }
      ),
    );
    await both("/change-email", async (who) => {
      await sql(
        `update session set "createdAt" = "createdAt" - interval '11 minutes' where "userId" = $1`,
        [who.id],
      );
      return { body: { newEmail: to() }, cookie: who.cookie };
    });
  });

  it("a signed link", async () => {
    const at = (token: string, callback?: string) =>
      `/verify-email?token=${token}${callback === undefined ? "" : `&callbackURL=${encodeURIComponent(callback)}`}`;
    const fixed = async (path: string) => {
      const [node, rust] = await Promise.all(
        SERVERS.map((base) => send(base, path)),
      );
      expect(shape(rust!), path).toEqual(shape(node!));
      expect(rust!.headers.location, path).toBe(node!.headers.location);
    };
    const email = freshEmail("nobody");
    for (const path of [
      "/verify-email",
      at("a"),
      at("a", "/x?y=%201#h"),
      at("a", "https://evil.test"),
      at(linkToken({ email }, -10)),
      at(linkToken({ email }, -10), "/x"),
      at(linkToken({ email }, 3600, "not the secret")),
      at(linkToken({ email }, 3600, undefined, "none")),
      at(linkToken({ email })),
      at(linkToken({ email }), "/x?a=1"),
      at(linkToken({})),
      at(linkToken({ email: 5 })),
      at(linkToken({ email, updateTo: "b@c.de" })),
      at(linkToken({ email, updateTo: "b@c.de", userId: "nobody" })),
    ])
      await fixed(path);

    const both2 = async (
      claims: (who: Member) => Record<string, unknown>,
      signed = true,
      before?: (who: Member) => Promise<unknown>,
      callback?: string,
    ) => {
      const out: { got: Got; rows: unknown; who: Member }[] = [];
      for (const base of SERVERS) {
        const who = await ready();
        await before?.(who);
        const got = await send(base, at(linkToken(claims(who)), callback), {
          cookie: signed ? who.cookie : undefined,
        });
        await sleep(300);
        out.push({ got, rows: await rows(who), who });
      }
      expect(shape(out[1]!.got)).toEqual(shape(out[0]!.got));
      expect(out[1]!.rows).toEqual(out[0]!.rows);
      return out;
    };
    const moved = () => freshEmail("moved");
    // Confirming an address: signs in, once.
    await both2((who) => ({ email: who.email, userId: who.id }), false);
    await both2((who) => ({ email: who.email, userId: who.id }));
    await both2((who) => ({ email: who.email, userId: "another" }), false);
    await both2((who) => ({ email: who.email }), false, confirm);
    await both2(
      (who) => ({ email: who.email }),
      false,
      (who) =>
        sql(`update "user" set "twoFactorEnabled" = true where id = $1`, [
          who.id,
        ]),
    );
    // The old address approves.
    await both2(
      (who) => ({
        email: who.email,
        updateTo: moved(),
        requestType: "change-email-confirmation",
        userId: who.id,
      }),
      true,
      confirm,
    );
    await both2(
      (who) => ({
        email: who.email,
        updateTo: moved(),
        requestType: "change-email-confirmation",
        userId: who.id,
      }),
      false,
      confirm,
      "/settings",
    );
    // The new one confirms.
    for (const signed of [true, false]) {
      await both2(
        (who) => ({
          email: who.email,
          updateTo: moved(),
          requestType: "change-email-verification",
          userId: who.id,
        }),
        signed,
        confirm,
      );
      await both2(
        (who) => ({
          email: who.email,
          updateTo: moved(),
          requestType: "change-email-verification",
          userId: who.id,
        }),
        signed,
        undefined,
        "/settings",
      );
    }
    await both2((who) => ({
      email: who.email,
      updateTo: moved(),
      userId: who.id,
    }));
    await both2((who) => ({
      email: "stale@example.com",
      updateTo: moved(),
      requestType: "change-email-verification",
      userId: who.id,
    }));
    const other = await ready();
    await both2((who) => ({
      email: other.email,
      updateTo: moved(),
      requestType: "change-email-verification",
      userId: other.id,
    }));
  });

  it("sign-in", async () => {
    const good = "correct horse 9";
    const as =
      (body: (who: Member) => unknown, more: Partial<Sent> = {}) =>
      (who: Member): Sent => ({ body: body(who), ...more });
    for (const body of [
      () => ({}),
      () => [],
      (w: Member) => ({ email: w.email }),
      () => ({ email: "no", password: "x" }),
      (w: Member) => ({ email: w.email, password: "x".repeat(129) }),
      (w: Member) => ({ email: w.email, password: "wrong" }),
      () => ({ email: freshEmail("nobody"), password: good }),
      (w: Member) => ({ email: w.email, password: good, rememberMe: "no" }),
      (w: Member) => ({ email: w.email.toUpperCase(), password: good }),
      (w: Member) => ({ email: w.email, password: good, rememberMe: false }),
      (w: Member) => ({ email: w.email, password: good, callbackURL: "/x" }),
      (w: Member) => ({
        email: w.email,
        password: good,
        callbackURL: "https://evil.test",
      }),
    ])
      await both("/sign-in/email", as(body));
    const form = (w: Member) =>
      new URLSearchParams({ email: w.email, password: good }).toString();
    await both("/sign-in/email", (w) => ({
      body: form(w),
      headers: { "content-type": "application/x-www-form-urlencoded" },
    }));
    await both(
      "/sign-in/email",
      as((w) => ({ email: w.email, password: good }), {
        origin: "https://evil.test",
      }),
    );
    await both(
      "/sign-in/email",
      as((w) => ({ email: w.email, password: good }), {
        origin: false,
        headers: {
          "sec-fetch-site": "cross-site",
          "sec-fetch-mode": "navigate",
        },
      }),
    );
    await both(
      "/sign-in/email",
      as((w) => ({ email: w.email, password: good }), { origin: false }),
    );
    await both("/sign-in/email", (w) => ({
      body: { email: w.email, password: good },
      cookie: "a=b",
      origin: false,
    }));
    // Ten wrong passwords of one address, counted by both servers together, lock it on both.
    const who = await ready();
    for (let n = 0; n < 10; n++)
      expect(
        (
          await send(SERVERS[n % 2]!, "/sign-in/email", {
            body: { email: who.email, password: "wrong" },
          })
        ).status,
      ).toBe(401);
    const [node, rust] = await Promise.all(
      SERVERS.map((base) =>
        send(base, "/sign-in/email", {
          body: { email: who.email, password: good },
        }),
      ),
    );
    expect(node!.json.code).toBe("SIGN_IN_LOCKED");
    expect(shape(rust!)).toEqual(shape(node!));
    for (const base of SERVERS) {
      const ip = freshIp();
      let last: Got | undefined;
      for (let n = 0; n < 11; n++)
        last = await send(base, "/sign-in/email", { body: {}, ip });
      expect(last!.status).toBe(429);
    }
  });

  it("sign-up", async () => {
    const body = (more: Record<string, unknown> = {}) => ({
      name: "acct",
      email: freshEmail("up"),
      password: "correct horse 9",
      ...more,
    });
    for (const more of [
      { name: undefined },
      { name: 5 },
      { name: "x".repeat(51) },
      { email: "no" },
      { email: undefined },
      { password: "short" },
      { password: "" },
      { password: "x".repeat(129) },
      { image: "https://x.test/a.png" },
      { image: 5 },
      { handle: "x" },
      { username: "x" },
      { bannedUntil: "x" },
      { isAdmin: true },
      { email: "x@steam.placeholder.invalid" },
      { callbackURL: "https://evil.test" },
      { callbackURL: 5 },
      { rememberMe: "x" },
    ])
      await both("/sign-up/email", () => ({ body: body(more) }));
    await both("/sign-up/email", () => ({ body: [] }));
    await both("/sign-up/email", () => ({
      body: body(),
      origin: "https://evil.test",
    }));
    await both("/sign-up/email", (who) => ({
      body: body({ email: who.email.toUpperCase() }),
    }));
    for (const more of [
      {},
      { rememberMe: false },
      { image: "/images/default/avatar.png" },
    ]) {
      const out: { got: Got; rows: unknown }[] = [];
      for (const base of SERVERS) {
        const sent = body(more);
        const got = await send(base, "/sign-up/email", { body: sent });
        await sleep(500);
        const email = sent.email;
        const found = await sql(
          `select name, image, "emailVerified", "twoFactorEnabled", "isAdmin", handle is not null as handle,
            "stripeCustomerId", (select count(*)::int from session s where s."userId" = u.id) as sessions,
            (select json_agg(a."providerId") from account a where a."userId" = u.id) as accounts,
            (select json_agg(e.kind order by e.kind) from security_event e where e."userId" = u.id) as events
          from "user" u where email = $1`,
          [email],
        );
        out.push({ got, rows: found });
      }
      expect(shape(out[1]!.got)).toEqual(shape(out[0]!.got));
      expect(out[1]!.rows).toEqual(out[0]!.rows);
    }
    // Two at once with one address: one account.
    for (const base of SERVERS) {
      const sent = body();
      const got = await Promise.all(
        [base, base].map((server) =>
          send(server, "/sign-up/email", { body: sent }),
        ),
      );
      expect(got.map((g) => g.status).sort()).toEqual([200, 422]);
    }
  });

  it("no page of another site posts here", async () => {
    const paths: [string, (who: Member) => unknown][] = [
      ["/update-user", () => ({ name: "x" })],
      ["/update-session", () => ({})],
      ["/delete-user", () => ({})],
      ["/request-password-reset", (who) => ({ email: who.email })],
      ["/reset-password", () => ({ newPassword: "abcdefgh", token: "x" })],
      [
        "/change-password",
        () => ({ currentPassword: "correct horse 9", newPassword: "abcdefgh" }),
      ],
      ["/verify-password", () => ({ password: "x" })],
      ["/change-email", () => ({ newEmail: "a@b.co" })],
      ["/send-verification-email", (who) => ({ email: who.email })],
      [
        "/email-otp/send-verification-otp",
        (who) => ({ email: who.email, type: "email-verification" }),
      ],
      ["/email-otp/verify-email", (who) => ({ email: who.email, otp: "1" })],
    ];
    const who = await ready();
    for (const [path, body] of paths) {
      for (const origin of ["https://evil.test", false, "null"] as const) {
        const [node, rust] = await Promise.all(
          SERVERS.map((base) =>
            send(base, path, { body: body(who), cookie: who.cookie, origin }),
          ),
        );
        expect(node!.status, path).toBe(403);
        expect(shape(rust!), path).toEqual(shape(node!));
      }
      const [node, rust] = await Promise.all(
        SERVERS.map((base) =>
          send(base, path, {
            body: "a=b",
            headers: { "content-type": "application/x-www-form-urlencoded" },
          }),
        ),
      );
      expect(shape(rust!), path).toEqual(shape(node!));
    }
  });
});
