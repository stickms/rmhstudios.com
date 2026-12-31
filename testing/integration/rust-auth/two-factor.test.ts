/**
 * Two-step verification in Rust (web-rs/crates/api/src/auth/two_factor.rs) beside Better Auth's twoFactor plugin: the
 * same answers and rows, and a secret, a code, a challenge and a trusted device made by one server taken by the other.
 */
import { createHmac } from "node:crypto";
import { expect, it } from "vitest";
import {
  NODE,
  RUST,
  describeRust,
  freshIp,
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

function base32(text: string): Buffer {
  const of = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
  let bits = "";
  for (const c of text) bits += of.indexOf(c).toString(2).padStart(5, "0");
  return Buffer.from(
    (bits.match(/.{8}/g) ?? []).map((byte) => parseInt(byte, 2)),
  );
}

function totp(uri: string, step = 0): string {
  const key = base32(new URL(uri).searchParams.get("secret")!);
  const counter = Buffer.alloc(8);
  counter.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30_000) + step));
  const mac = createHmac("sha1", key).update(counter).digest();
  const at = mac[mac.length - 1]! & 15;
  return String((mac.readUInt32BE(at) & 0x7fffffff) % 1_000_000).padStart(
    6,
    "0",
  );
}

/** A code that is none of the three that pass now. */
function wrong(uri: string): string {
  const right = [-2, -1, 0, 1, 2].map((step) => totp(uri, step));
  return ["000000", "111111", "222222", "333333", "444444", "555555"].find(
    (code) => !right.includes(code),
  )!;
}

/** What differs between any two answers of these paths: also the secret, the codes and the address. */
function alike(got: Got) {
  const made = shape(got);
  const tidy = (text: string) =>
    plain(text)
      .replace(/secret=[A-Z2-7]+/g, "secret=<secret>")
      .replace(
        /(otpauth:\/\/totp\/(?:RMH%20Studios|Better%20Auth):)[^?]+/g,
        "$1<email>",
      )
      .replace(/[A-Za-z0-9]{5}-[A-Za-z0-9]{5}(?![A-Za-z0-9])/g, "<code>")
      .replace(/"(name|email|handle|id|token)":"[^"]*"/g, '"$1":"<$1>"');
  return {
    ...made,
    body: tidy(made.body),
    setCookies: made.setCookies.map((c) =>
      c.replace(/(two_factor|trust_device)=[^;]+/, "$1=<value>"),
    ),
  };
}

const value = (got: Got, name: string) =>
  got.setCookies
    .map((line) => line.split(";")[0]!)
    .find(
      (pair) => pair.startsWith(`better-auth.${name}=`) && !pair.endsWith("="),
    );

const post = (base: string, path: string, sent: Sent = {}) =>
  send(base, path, { method: "POST", body: {}, ...sent });

const row = async (id: string) =>
  (
    await sql<{
      id: string;
      secret: string;
      backupCodes: string;
      verified: boolean;
      failedVerificationCount: number;
      lockedUntil: Date | null;
    }>('select * from two_factor where "userId" = $1', [id])
  )[0];

const sessions = (id: string) =>
  sql<{
    token: string;
    createdAt: string;
    ipAddress: string;
    userAgent: string;
    lasts: number;
  }>(
    `select token, "createdAt"::text, "ipAddress", "userAgent", round(extract(epoch from "expiresAt" - "updatedAt") / 3600)::int as lasts
     from session where "userId" = $1 order by "createdAt", id`,
    [id],
  );

const events = async (id: string) => {
  await new Promise((done) => setTimeout(done, 400));
  return (
    await sql<{ kind: string }>(
      'select kind from security_event where "userId" = $1 order by id',
      [id],
    )
  ).map((e) => e.kind);
};

/** A member with two steps on: enabled and confirmed by `base`. */
async function enrolled(base: string) {
  const who = await member("two");
  const made = await post(base, "/two-factor/enable", {
    cookie: who.cookie,
    body: { password: who.password },
  });
  expect(made.status, made.text).toBe(200);
  const uri = made.json.totpURI as string;
  const codes = made.json.backupCodes as string[];
  const on = await post(base, "/two-factor/verify-totp", {
    cookie: who.cookie,
    body: { code: totp(uri) },
  });
  expect(on.status, on.text).toBe(200);
  return { ...who, uri, codes, cookie: on.cookie };
}

/** The password, which answers with a challenge. */
async function challenge(
  base: string,
  who: { email: string; password: string },
  more: Sent = {},
  body: object = {},
) {
  const got = await post(base, "/sign-in/email", {
    body: { email: who.email, password: who.password, ...body },
    ...more,
  });
  expect(got.status, got.text).toBe(200);
  expect(got.json.twoFactorRedirect, got.text).toBe(true);
  return got;
}

describeRust("two-step verification", () => {
  it("refuses what Node refuses, in its words", async () => {
    const who = await member("refuse");
    const cases: [string, Sent][] = [
      ["/two-factor/enable", { body: { password: who.password } }],
      ["/two-factor/enable", { cookie: who.cookie, body: {} }],
      ["/two-factor/enable", { cookie: who.cookie, body: [] }],
      [
        "/two-factor/enable",
        { cookie: who.cookie, body: { password: 1, method: "sms", issuer: 2 } },
      ],
      [
        "/two-factor/enable",
        { cookie: who.cookie, body: { password: "", method: null } },
      ],
      ["/two-factor/enable", { cookie: who.cookie, body: { password: "" } }],
      [
        "/two-factor/enable",
        { cookie: who.cookie, body: { password: "wrong password" } },
      ],
      [
        "/two-factor/enable",
        { cookie: who.cookie, body: { password: "x".repeat(200) } },
      ],
      [
        "/two-factor/enable",
        { cookie: who.cookie, body: { password: who.password, method: "otp" } },
      ],
      [
        "/two-factor/enable",
        {
          cookie: who.cookie,
          body: { password: who.password },
          origin: "https://evil.example",
        },
      ],
      ["/two-factor/disable", { body: { password: who.password } }],
      [
        "/two-factor/disable",
        { cookie: who.cookie, body: { password: "wrong password" } },
      ],
      ["/two-factor/disable", { cookie: who.cookie, body: {} }],
      [
        "/two-factor/get-totp-uri",
        { cookie: who.cookie, body: { password: who.password } },
      ],
      ["/two-factor/get-totp-uri", { body: { password: who.password } }],
      [
        "/two-factor/generate-backup-codes",
        { cookie: who.cookie, body: { password: who.password } },
      ],
      ["/two-factor/verify-totp", { body: { code: "000000" } }],
      ["/two-factor/verify-totp", { body: {} }],
      ["/two-factor/verify-totp", { body: { code: 1, trustDevice: "yes" } }],
      [
        "/two-factor/verify-totp",
        { cookie: who.cookie, body: { code: "000000" } },
      ],
      [
        "/two-factor/verify-totp",
        {
          cookie: "better-auth.two_factor=2fa-nothing.bad",
          body: { code: "000000" },
        },
      ],
      [
        "/two-factor/verify-totp",
        { cookie: "better-auth.session_token=a.b", body: { code: "000000" } },
      ],
      [
        "/two-factor/verify-backup-code",
        { body: { code: "a", disableSession: 1 } },
      ],
      [
        "/two-factor/verify-backup-code",
        { cookie: who.cookie, body: { code: "a" } },
      ],
    ];
    for (const [path, sent] of cases) {
      const [node, rust] = [
        await post(NODE, path, sent),
        await post(RUST, path, sent),
      ];
      expect(alike(rust), `${path} ${JSON.stringify(sent.body)}`).toEqual(
        alike(node),
      );
    }
  });

  it("sets up the same, and each server reads what the other made", async () => {
    const made: Record<string, Awaited<ReturnType<typeof run>>> = {};
    async function run(base: string) {
      const who = await member("setup");
      const enable = () =>
        post(base, "/two-factor/enable", {
          cookie: who.cookie,
          body: { password: who.password },
        });
      const first = await enable();
      const before = await row(who.id);
      const again = await enable();
      const after = await row(who.id);
      expect(after!.id).toBe(before!.id);
      expect(after!.secret).not.toBe(before!.secret);
      const uri = await post(other(base), "/two-factor/get-totp-uri", {
        cookie: who.cookie,
        body: { password: who.password },
      });
      expect(new URL(uri.json.totpURI).searchParams.get("secret")).toBe(
        new URL(again.json.totpURI).searchParams.get("secret"),
      );
      const wrongPassword = await post(base, "/two-factor/get-totp-uri", {
        cookie: who.cookie,
        body: { password: "no" },
      });
      const [old] = await sessions(who.id);
      const bad = await post(base, "/two-factor/verify-totp", {
        cookie: who.cookie,
        body: { code: wrong(again.json.totpURI) },
      });
      const counted = await row(who.id);
      const on = await post(other(base), "/two-factor/verify-totp", {
        cookie: who.cookie,
        body: { code: totp(again.json.totpURI) },
      });
      const now = await sessions(who.id);
      const state = await row(who.id);
      const session = await send(base, "/get-session", { cookie: on.cookie });
      const enabledAgain = await post(base, "/two-factor/enable", {
        cookie: on.cookie,
        body: { password: who.password },
      });
      const twice = await post(base, "/two-factor/verify-totp", {
        cookie: on.cookie,
        body: { code: totp(again.json.totpURI) },
      });
      return {
        answers: [
          first,
          again,
          uri,
          wrongPassword,
          bad,
          on,
          enabledAgain,
          twice,
        ].map(alike),
        counted: [
          counted!.verified,
          counted!.failedVerificationCount,
          counted!.lockedUntil,
        ],
        rows: [
          before!.verified,
          before!.failedVerificationCount,
          state!.verified,
          state!.failedVerificationCount,
        ],
        kept: [
          now.length,
          now[0]!.token !== old!.token,
          now[0]!.createdAt === old!.createdAt,
          now[0]!.ipAddress === old!.ipAddress,
          now[0]!.lasts,
        ],
        answered: on.json.token === old!.token && on.json.user.twoFactorEnabled,
        on: session.json.user.twoFactorEnabled,
        events: await events(who.id),
      };
    }
    for (const base of BOTH) made[base] = await run(base);
    expect(made[RUST]).toEqual(made[NODE]);
  });

  it("stops a password for a code, on either server", async () => {
    const who = await enrolled(NODE);
    for (const [first, then] of [
      [NODE, NODE],
      [RUST, RUST],
      [NODE, RUST],
      [RUST, NODE],
    ] as const) {
      const before = (await sessions(who.id)).length;
      const asked = await challenge(first, who);
      expect((await sessions(who.id)).length).toBe(before);
      expect(value(asked, "session_token")).toBeUndefined();
      const got = await post(then, "/two-factor/verify-totp", {
        cookie: asked.cookie,
        body: { code: totp(who.uri) },
      });
      expect(got.status, got.text).toBe(200);
      expect(
        (await send(first, "/get-session", { cookie: got.cookie })).json.user
          .id,
      ).toBe(who.id);
      // The challenge works once.
      const again = await post(then, "/two-factor/verify-totp", {
        cookie: asked.cookie,
        body: { code: totp(who.uri) },
      });
      expect([again.status, again.json.code]).toEqual([
        401,
        "INVALID_TWO_FACTOR_COOKIE",
      ]);
    }
    for (const body of [
      {},
      { rememberMe: false },
      { callbackURL: "/settings" },
    ]) {
      const [node, rust] = [
        await challenge(NODE, who, {}, body),
        await challenge(RUST, who, {}, body),
      ];
      expect(alike(rust), JSON.stringify(body)).toEqual(alike(node));
      const [n, r] = [
        await post(NODE, "/two-factor/verify-totp", {
          cookie: node.cookie,
          body: { code: totp(who.uri) },
        }),
        await post(RUST, "/two-factor/verify-totp", {
          cookie: rust.cookie,
          body: { code: totp(who.uri) },
        }),
      ];
      expect(alike(r), JSON.stringify(body)).toEqual(alike(n));
    }
    const lasts = (await sessions(who.id)).map((s) => s.lasts);
    expect(new Set(lasts)).toEqual(new Set([24, 168]));
    const kinds = await events(who.id);
    expect(
      kinds.filter((k) => k.startsWith("sign_in")).length,
    ).toBeGreaterThanOrEqual(10);
  });

  it("trusts a browser, whichever server said so", async () => {
    const who = await enrolled(RUST);
    for (const [first, then] of [
      [NODE, RUST],
      [RUST, NODE],
      [RUST, RUST],
      [NODE, NODE],
    ] as const) {
      const asked = await challenge(first, who, {}, { rememberMe: false });
      const got = await post(first, "/two-factor/verify-totp", {
        cookie: asked.cookie,
        body: { code: totp(who.uri), trustDevice: true },
      });
      expect(got.status, got.text).toBe(200);
      const trusted = value(got, "trust_device")!;
      expect(trusted).toBeDefined();
      expect(value(got, "dont_remember")).toBeUndefined();
      const through = await post(then, "/sign-in/email", {
        body: { email: who.email, password: who.password },
        cookie: trusted,
      });
      expect(through.json.token, through.text).toBeDefined();
      const next = value(through, "trust_device")!;
      expect(next).not.toBe(trusted);
      // The old name is gone: it asks for a code again, and the cookie goes.
      const stale = await challenge(first, who, { cookie: trusted });
      expect(
        stale.setCookies.some((c) =>
          c.startsWith("better-auth.trust_device=;"),
        ),
      ).toBe(true);
      expect(
        (
          await post(first, "/sign-in/email", {
            body: { email: who.email, password: who.password },
            cookie: next,
          })
        ).json.token,
      ).toBeDefined();
    }
    const tokens: Got[] = [];
    for (const base of BOTH) {
      const asked = await challenge(base, who);
      const got = await post(base, "/two-factor/verify-totp", {
        cookie: asked.cookie,
        body: { code: totp(who.uri), trustDevice: true },
      });
      tokens.push(got);
    }
    expect(alike(tokens[1]!)).toEqual(alike(tokens[0]!));
    const through: Got[] = [];
    for (const [at, base] of BOTH.entries()) {
      through.push(
        await post(base, "/sign-in/email", {
          body: { email: who.email, password: who.password },
          cookie: value(tokens[at]!, "trust_device")!,
        }),
      );
    }
    expect(alike(through[1]!)).toEqual(alike(through[0]!));
    // A cookie of another member, or one changed, is not believed.
    const stranger = await enrolled(NODE);
    const theirs = value(through[0]!, "trust_device")!;
    await challenge(RUST, stranger, { cookie: theirs });
    await challenge(RUST, who, {
      cookie: theirs.replace(/trust_device=./, "trust_device=_"),
    });
  });

  it("ends a challenge after five wrong codes, and locks after ten", async () => {
    const seen: Record<string, unknown[]> = {};
    for (const base of BOTH) {
      const who = await enrolled(base);
      const out: unknown[] = [];
      let asked = await challenge(base, who);
      const guess = async (
        at: string,
        code = wrong(who.uri),
        path = "/two-factor/verify-totp",
      ) => {
        const got = await post(at, path, {
          cookie: asked.cookie,
          body: { code },
        });
        out.push([
          got.status,
          got.text,
          alike(got).setCookies,
          (await row(who.id))!.failedVerificationCount,
        ]);
        return got;
      };
      for (let at = 0; at < 6; at++) await guess(at % 2 ? other(base) : base);
      await guess(base, totp(who.uri));
      asked = await challenge(base, who);
      for (let at = 0; at < 4; at++)
        await guess(base, "nope", "/two-factor/verify-backup-code");
      await guess(base, "nope", "/two-factor/verify-backup-code");
      expect((await row(who.id))!.lockedUntil).not.toBeNull();
      asked = await challenge(base, who);
      await guess(base, totp(who.uri));
      await guess(other(base), who.codes[0]!, "/two-factor/verify-backup-code");
      await sql(
        `update two_factor set "lockedUntil" = now() at time zone 'utc' - interval '1 second' where "userId" = $1`,
        [who.id],
      );
      await guess(base);
      const state = await row(who.id);
      out.push([state!.failedVerificationCount, state!.lockedUntil]);
      const right = await guess(base, totp(who.uri));
      expect(right.status, right.text).toBe(200);
      out.pop();
      out.push((await row(who.id))!.failedVerificationCount);
      // A challenge that is over.
      asked = await challenge(base, who);
      await sql(
        `update verification set "expiresAt" = now() at time zone 'utc' - interval '1 second' where value = $1`,
        [who.id],
      );
      await guess(base, totp(who.uri));
      seen[base] = out;
    }
    expect(seen[RUST]).toEqual(seen[NODE]);
  });

  it("takes a backup code once, from either server", async () => {
    const seen: Record<string, unknown[]> = {};
    for (const base of BOTH) {
      const who = await enrolled(base);
      const out: unknown[] = [];
      let asked = await challenge(other(base), who);
      const give = (
        at: string,
        code: string,
        more: object = {},
        cookie = asked.cookie,
      ) =>
        post(at, "/two-factor/verify-backup-code", {
          cookie,
          body: { code, ...more },
        });
      out.push(alike(await give(base, who.codes[0]!)));
      asked = await challenge(base, who);
      out.push(alike(await give(other(base), who.codes[0]!)));
      out.push(alike(await give(other(base), who.codes[1]!)));
      asked = await challenge(base, who);
      out.push(
        alike(await give(base, who.codes[2]!, { disableSession: true })),
      );
      // The try was spent and not put back.
      out.push(alike(await give(base, who.codes[3]!)));
      // Signed in.
      out.push(alike(await give(base, who.codes[4]!, {}, who.cookie)));
      out.push(
        alike(
          await give(base, who.codes[5]!, { disableSession: true }, who.cookie),
        ),
      );

      // Twice at once, on both.
      const [one, two] = [
        await challenge(base, who),
        await challenge(base, who),
      ];
      const both = await Promise.all([
        give(NODE, who.codes[6]!, {}, one.cookie),
        give(RUST, who.codes[6]!, {}, two.cookie),
      ]);
      out.push(both.map((g) => g.status === 200).filter(Boolean).length);
      const same = await challenge(base, who);
      const twice = await Promise.all([
        give(RUST, who.codes[7]!, {}, same.cookie),
        give(RUST, who.codes[8]!, {}, same.cookie),
      ]);
      out.push(twice.filter((g) => g.status === 200).length);

      const fresh = await post(base, "/two-factor/generate-backup-codes", {
        cookie: who.cookie,
        body: { password: who.password },
      });
      out.push(alike(fresh));
      asked = await challenge(base, who);
      out.push(alike(await give(other(base), who.codes[9]!)));
      out.push(alike(await give(other(base), fresh.json.backupCodes[0])));
      out.push(
        (await events(who.id)).filter((k) => k === "backup_codes_regenerated")
          .length,
      );
      seen[base] = out;
    }
    expect(seen[RUST]).toEqual(seen[NODE]);
  });

  it("turns off, with the password alone and never without it", async () => {
    const seen: Record<string, unknown[]> = {};
    for (const base of BOTH) {
      const who = await enrolled(other(base));
      const asked = await challenge(base, who);
      const got = await post(base, "/two-factor/verify-totp", {
        cookie: asked.cookie,
        body: { code: totp(who.uri), trustDevice: true },
      });
      const trusted = value(got, "trust_device")!;
      const no = await post(base, "/two-factor/disable", {
        cookie: got.cookie,
        body: { password: "wrong password" },
      });
      const before = await sessions(who.id);
      const off = await post(base, "/two-factor/disable", {
        cookie: got.cookie,
        body: { password: who.password },
      });
      const after = await sessions(who.id);
      const identifier = decodeURIComponent(trusted)
        .split("!")[1]!
        .split(".")[0];
      const left = await sql(
        "select 1 from verification where identifier = $1",
        [identifier],
      );
      const signIn = await post(other(base), "/sign-in/email", {
        body: { email: who.email, password: who.password },
      });
      seen[base] = [
        alike(no),
        alike(off),
        alike(signIn),
        left.length,
        await row(who.id),
        [before.length, after.length],
        (await events(who.id)).filter((k) => k === "two_factor_disabled")
          .length,
      ];
    }
    expect(seen[RUST]).toEqual(seen[NODE]);
  });

  it("counts the requests of one address", async () => {
    for (const base of BOTH) {
      const ip = freshIp();
      let last: Got | undefined;
      for (let at = 0; at < 11; at++)
        last = await post(base, "/two-factor/verify-totp", {
          ip,
          body: { code: "1" },
        });
      expect([
        last!.status,
        last!.headers["x-retry-after"] !== undefined,
        last!.text,
      ]).toEqual([
        429,
        true,
        '{"message":"Too many requests. Please try again later."}',
      ]);
    }
  });
});
