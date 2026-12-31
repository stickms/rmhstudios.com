/**
 * Sign-in through other sites, `web-rs/crates/api/src/auth/social.rs` beside Node's. No provider is reached: the Node
 * server asked must send `fetch` of the providers' hosts to `RUST_AUTH_MOCK`, which this file answers.
 *
 * Both servers need fake credentials (DISCORD_CLIENT_ID=fake-discord, DISCORD_CLIENT_SECRET=fake-discord-secret, the
 * same for GITHUB, STEAM_API_KEY=fake-steam). Set `RUST_API_NODE` to that Node server and `RUST_AUTH_URL` to Rust's,
 * with `WEB_RS_AUTH_UNPROVEN=1` for the callbacks. The exchanges with a provider on Rust's side are in
 * `auth/social/tests.rs`.
 */
import { createHmac, randomBytes } from "node:crypto";
import { createServer, type Server } from "node:http";
import { afterAll, beforeAll, expect, it } from "vitest";
import {
  describeRust,
  freshIp,
  member,
  NODE,
  ORIGIN,
  plain,
  RUST,
  send,
  shape,
  sql,
  type Got,
  type Sent,
} from "./lib";

const MOCK = new URL(
  process.env.RUST_AUTH_MOCK_URL ??
    `http://${process.env.RUST_AUTH_MOCK ?? "127.0.0.1:17454"}`,
);
const SERVERS = [NODE, RUST] as const;
/** Who a code is at the stand-in: `code` is also the access token's end. */
const known = new Map<string, unknown>();

let mock: Server;
beforeAll(async () => {
  mock = createServer((request, response) => {
    let body = "";
    request.on("data", (chunk) => (body += chunk));
    request.on("end", () => {
      const url = new URL(request.url!, MOCK);
      const form = new URLSearchParams(body);
      const bearer = (request.headers.authorization ?? "").replace(
        "Bearer at-",
        "",
      );
      let out: unknown = {};
      if (
        url.pathname.endsWith("/token") ||
        url.pathname.endsWith("/access_token")
      ) {
        const code = form.get("code") ?? "";
        out = known.has(code)
          ? {
              access_token: `at-${code}`,
              expires_in: 3600,
              scope: "identify email",
            }
          : { error: "x" };
      } else if (url.pathname.endsWith("/users/%40me"))
        out = known.get(bearer) ?? {};
      else if (url.pathname.endsWith("/openid/login")) {
        out = `ns:http://specs.openid.net/auth/2.0\nis_valid:true\n`;
      }
      response.writeHead(200, {
        "content-type":
          typeof out === "string" ? "text/plain" : "application/json",
      });
      response.end(typeof out === "string" ? out : JSON.stringify(out));
    });
  });
  await new Promise<void>((done) =>
    mock.listen(Number(MOCK.port), MOCK.hostname, done),
  );
});
afterAll(() => new Promise((done) => mock?.close(done)));

/** The state and PKCE's challenge are each run's own. */
const same = (text: string) =>
  plain(
    text
      .replace(/(state(?:=|%3D))[A-Za-z0-9_-]{32}/g, "$1<state>")
      .replace(/(code_challenge=)[A-Za-z0-9_-]{43}/g, "$1<challenge>"),
  ).replace(/(better-auth\.state=)[^;]+/g, "$1<value>");
const alike = (got: Got) => {
  const of = shape(got);
  return {
    ...of,
    body: same(got.text),
    headers: Object.fromEntries(
      Object.entries(of.headers).map(([name, value]) => [name, same(value)]),
    ),
    setCookies: got.setCookies.map(same),
  };
};

/** The same request of both, which must be answered the same. */
async function both(path: string, sent: Sent = {}): Promise<[Got, Got]> {
  const got: Got[] = [];
  for (const base of SERVERS)
    got.push(await send(base, path, { ...sent, ip: freshIp() }));
  expect(alike(got[1]!), `${path} ${JSON.stringify(sent.body)}`).toEqual(
    alike(got[0]!),
  );
  return got as [Got, Got];
}

const stateOf = (got: Got) => {
  const url = new URL(got.json.url);
  return (
    url.searchParams.get("state") ??
    new URL(url.searchParams.get("openid.return_to")!).searchParams.get(
      "state",
    )!
  );
};

/** The kept row of a state, with what is each run's own made the same. Field order is kept. */
async function row(state: string) {
  const [found] = await sql<{ value: string; minutes: string }>(
    `select value, round(extract(epoch from "expiresAt" - "createdAt")) as minutes from verification where identifier = $1`,
    [`auth-state:${state}`],
  );
  expect(found).toBeDefined();
  const value = found!.value
    .replaceAll(state, "<state>")
    .replace(/("codeVerifier":")[A-Za-z0-9_-]{128}"/, '$1<verifier>"')
    .replace(/("expiresAt":)\d+/, "$1<at>")
    .replace(/("encryptedSessionToken":")[0-9a-f]{144}"/, '$1<sealed>"');
  return { value: plain(value), seconds: found!.minutes };
}

const AFTER = {
  callbackURL: "/in",
  newUserCallbackURL: "/new",
  errorCallbackURL: "/err?from=1",
};
const start = (base: string, path: string, body: unknown, cookie?: string) =>
  send(base, path, { body, cookie, ip: freshIp() });

function signedQuery(
  query: string,
  expires = Math.floor(Date.now() / 1000) + 600,
) {
  const params = new URLSearchParams(query);
  params.set("ba_iat", String(Date.now()));
  params.set("exp", String(expires));
  const sorted = new URLSearchParams(
    [...params].sort(([a, b], [c, d]) =>
      a < c ? -1 : a > c ? 1 : b < d ? -1 : 1,
    ),
  );
  const sig = createHmac("sha256", process.env.BETTER_AUTH_SECRET!)
    .update(sorted.toString())
    .digest("base64");
  params.set("sig", sig);
  return params.toString();
}

describeRust("sign-in through other sites", () => {
  it("refuses a wrong body as Node does", async () => {
    const bodies: unknown[] = [
      {},
      [],
      '"x"',
      "{",
      { provider: 1 },
      { provider: "nope" },
      { provider: "discord", callbackURL: 1 },
      { provider: "discord", callbackURL: 0 },
      { provider: "discord", callbackURL: "https://evil.example" },
      { provider: "discord", errorCallbackURL: "//evil.example" },
      { provider: "discord", newUserCallbackURL: "https://evil.example" },
      { provider: "discord", idToken: {} },
      { provider: "discord", idToken: { token: "a" } },
      { provider: "discord", idToken: "x" },
      {
        provider: "discord",
        idToken: {
          token: 1,
          user: { name: { firstName: 2 }, email: 3 },
          expiresAt: "a",
        },
      },
      {
        provider: "discord",
        scopes: "a",
        disableRedirect: "a",
        requestSignUp: null,
        loginHint: 2,
      },
      { provider: "discord", scopes: [1, "a", null] },
      { provider: "discord", additionalParams: { a: 1 } },
      { provider: "discord", additionalParams: { state: "x" } },
      { provider: "discord", additionalParams: [1] },
      { provider: "discord", additionalData: [1] },
      { provider: "discord", oauth_query: "a=1&sig=x&exp=9999999999" },
      { provider: "discord", oauth_query: signedQuery("client_id=a", 1) },
    ];
    for (const body of bodies) await both("/sign-in/social", { body });
    for (const body of [{}, [], { callbackURL: 1, errorCallbackURL: 2 }])
      await both("/sign-in/steam", { body });
    for (const path of [
      "/link-social",
      "/unlink-account",
      "/get-access-token",
      "/refresh-token",
    ]) {
      for (const body of [
        {},
        [],
        { accountId: 1 },
        { accountId: "a" },
        { provider: "discord" },
      ])
        await both(path, { body });
      await both(path, { body: { accountId: "a", providerId: "x", more: 1 } });
    }
    await both("/link/steam", { body: {} });
    await both("/link/steam", { method: "POST" });
    for (const query of [
      "",
      "?accountId=a",
      "?accountId=a&accountId=b",
      "?accountId=a&x=1",
    ]) {
      await both(`/account-info${query}`);
    }
    await both("/list-accounts");
  });

  it("posts only from the site, and a few at a time", async () => {
    for (const base of SERVERS) {
      const headers = { cookie: "a=b" };
      const got = await send(base, "/sign-in/social", {
        body: { provider: "discord" },
        origin: "https://evil.example",
        headers,
      });
      expect(got.status).toBe(403);
    }
    await both("/sign-in/social", {
      body: { provider: "discord" },
      origin: "https://evil.example",
      headers: { cookie: "a=b" },
    });
    for (const path of ["/sign-in/social", "/sign-in/steam"]) {
      const statuses = [];
      for (const base of SERVERS) {
        const ip = freshIp();
        const all = [];
        for (let i = 0; i < 4; i++)
          all.push(
            (await send(base, path, { body: { provider: "discord" }, ip }))
              .status,
          );
        statuses.push(all);
      }
      expect(statuses[1]).toEqual(statuses[0]);
      expect(statuses[1]![3]).toBe(429);
    }
  });

  it("sends a browser away as Node does, with the same row kept", async () => {
    const asks: [string, unknown][] = [
      ["/sign-in/social", { provider: "discord" }],
      [
        "/sign-in/social",
        {
          provider: "discord",
          disableRedirect: true,
          scopes: ["bot"],
          loginHint: "x",
          ...AFTER,
        },
      ],
      [
        "/sign-in/social",
        {
          provider: "github",
          scopes: ["repo"],
          loginHint: "a b",
          requestSignUp: true,
          additionalData: {
            z: 1,
            callbackURL: "https://evil.example",
            link: { userId: "x", email: "y" },
            "7": "s",
            oauthState: "q",
          },
          additionalParams: { prompt: "x y", login_hint: "é*" },
          ...AFTER,
        },
      ],
      [
        "/sign-in/social",
        {
          provider: "discord",
          oauth_query: signedQuery("client_id=a&scope=openid+email&state=s%26"),
        },
      ],
      ["/sign-in/steam", {}],
      ["/sign-in/steam", AFTER],
    ];
    for (const [path, body] of asks) {
      const [node, rust] = await both(path, { body });
      expect(node.status).toBe(200);
      const rows = [await row(stateOf(node)), await row(stateOf(rust))];
      const issued = (text: string) =>
        text.replace(/("signedQueryIssuedAtMs":)\d+/, "$1<at>");
      // The built Node loses `serverContext` (its bundle holds the request's state twice); the installed Better Auth,
      // and Rust, keep it.
      const context = /"serverContext":\{[^}]*\},/;
      if (
        path === "/sign-in/social" &&
        JSON.stringify(body).includes("oauth_query")
      )
        expect(rows[1]!.value).toMatch(context);
      const without = (text: string) => issued(text).replace(context, "");
      expect({ ...rows[1]!, value: without(rows[1]!.value) }).toEqual({
        ...rows[0]!,
        value: without(rows[0]!.value),
      });
    }
  });

  it("takes the way back of a state the other made, once, and only in the browser that asked", async () => {
    for (const [maker, taker] of [
      [NODE, RUST],
      [RUST, NODE],
      [RUST, RUST],
    ] as const) {
      const begin = () =>
        start(maker, "/sign-in/social", { provider: "discord", ...AFTER });
      const back = (
        state: string,
        cookie: string,
        query = "error=access_denied",
      ) =>
        send(taker, `/callback/discord?${query}&state=${state}`, {
          cookie,
          ip: freshIp(),
        });
      let got = await begin();
      const [state, cookie] = [stateOf(got), got.cookie];
      expect((await back(state, "")).headers.location).toBe(
        "/err?from=1&error=state_mismatch",
      );
      expect((await back(state, (await begin()).cookie)).headers.location).toBe(
        "/err?from=1&error=state_mismatch",
      );
      expect(
        (await back(state, cookie.replace(/.=?$/, "x"))).headers.location,
      ).toContain("state_mismatch");
      const taken = await back(state, cookie);
      expect(taken.headers.location).toBe("/err?from=1&error=access_denied");
      expect(taken.setCookies.map(same)).toEqual([
        "better-auth.state=; Max-Age=0; Path=/; HttpOnly; SameSite=Lax",
      ]);
      expect((await back(state, cookie)).headers.location).toContain(
        "/api/auth/error?error=state_mismatch",
      );
      got = await begin();
      await sql(
        `update verification set value = regexp_replace(value, '"expiresAt":\\d+', '"expiresAt":1') where identifier = $1`,
        [`auth-state:${stateOf(got)}`],
      );
      expect((await back(stateOf(got), got.cookie)).headers.location).toBe(
        "/err?from=1&error=state_mismatch",
      );
      got = await begin();
      const at = await Promise.all(
        [0, 1, 2].map(() => back(stateOf(got), got.cookie)),
      );
      expect(
        at.filter(
          (one) => one.headers.location === "/err?from=1&error=access_denied",
        ).length,
      ).toBeGreaterThan(0);
    }
    for (const path of [
      "/callback/discord",
      "/callback/discord?state=zz",
      "/steam/callback",
      "/steam/callback?state=zz",
    ]) {
      await both(path);
    }
    for (const path of [
      "/callback/discord?state=a&state=b",
      "/steam/callback?state=a&state=b&x=1&x=2",
    ])
      await both(path);
    await both("/callback/discord?state=q&x=1&code=Q", {
      body: { code: "c", error: "e", user: "a b&", zz: 1 },
    });
    await both("/callback/discord", { body: { code: 1 } });
    await both("/callback/discord", {
      method: "POST",
      body: "state=s&code=c+d&iss=i",
      headers: { "content-type": "application/x-www-form-urlencoded" },
    });
  });

  it("connects accounts across the two: Node takes Rust's link, whose session it unseals", async () => {
    for (const base of SERVERS) {
      const who = await member("linker");
      const got = await start(
        base,
        "/link-social",
        { provider: "discord", callbackURL: "/s", errorCallbackURL: "/e" },
        who.cookie,
      );
      expect(got.status).toBe(200);
      const code = randomBytes(8).toString("hex");
      known.set(code, {
        id: `8${Date.now()}${Math.floor(Math.random() * 1000)}`,
        avatar: null,
        discriminator: "0",
        verified: true,
        email: who.email,
      });
      const back = await send(
        NODE,
        `/callback/discord?code=${code}&state=${stateOf(got)}`,
        { cookie: got.cookie, ip: freshIp() },
      );
      expect(back.headers.location).toBe("/s");
      const accounts = await sql<{ providerId: string }>(
        `select "providerId" from account where "userId" = $1 order by 1`,
        [who.id],
      );
      expect(accounts.map((account) => account.providerId)).toEqual([
        "credential",
        "discord",
      ]);

      // Steam's, from either.
      const steam = await start(
        base,
        "/link/steam",
        { callbackURL: "/s" },
        who.cookie,
      );
      const state = stateOf(steam);
      const id = `7656119${String(Math.floor(Math.random() * 1e10)).padStart(10, "0")}`;
      const claimed = `https://steamcommunity.com/openid/id/${id}`;
      const query = new URLSearchParams({
        state,
        "openid.ns": "http://specs.openid.net/auth/2.0",
        "openid.mode": "id_res",
        "openid.op_endpoint": "https://steamcommunity.com/openid/login",
        "openid.claimed_id": claimed,
        "openid.identity": claimed,
        "openid.return_to": `${ORIGIN}/api/auth/steam/callback?state=${state}`,
        "openid.signed":
          "op_endpoint,claimed_id,identity,return_to,response_nonce,assoc_handle",
        "openid.sig": "c2ln",
      });
      const connected = await send(
        base === NODE ? RUST : NODE,
        `/steam/callback?${query}`,
        { cookie: steam.cookie, ip: freshIp() },
      );
      // Rust cannot reach the stand-in, so of a Node state it goes as far as asking Steam.
      expect(connected.headers.location).toContain(
        base === NODE ? "steam_verification_failed" : "/s",
      );
    }
  });

  it("wants a recent sign-in to change how one signs in, and lists and reads accounts as Node does", async () => {
    const who = await member("accounts");
    const [listed] = await both("/list-accounts", { cookie: who.cookie });
    const id = listed.json[0].id as string;
    await sql(
      `insert into account (id, "userId", "providerId", "accountId", scope, "accessToken", "accessTokenExpiresAt", "createdAt", "updatedAt")
       values ($1, $2, 'discord', $3, 'identify, email,', 'kept-plain', '2030-01-01', now(), now())`,
      [
        `t-${randomBytes(12).toString("hex")}`,
        who.id,
        randomBytes(8).toString("hex"),
      ],
    );
    const [all] = await both("/list-accounts", { cookie: who.cookie });
    const discord = all.json.find(
      (one: { providerId: string }) => one.providerId === "discord",
    ).id as string;
    for (const accountId of [id, discord, "nobody"]) {
      for (const path of ["/get-access-token", "/refresh-token"])
        await both(path, { cookie: who.cookie, body: { accountId } });
    }
    for (const body of [
      { useAccountCookie: true },
      { useAccountCookie: true, accountId: "a" },
      { accountId: id, userId: "b" },
    ]) {
      await both("/get-access-token", { cookie: who.cookie, body });
    }
    await both(`/account-info?accountId=${id}`, { cookie: who.cookie });
    await both(`/account-info?accountId=nobody`, { cookie: who.cookie });
    await both("/unlink-account", {
      cookie: who.cookie,
      body: { accountId: "nobody" },
    });
    await both("/link-social", {
      cookie: who.cookie,
      body: { provider: "nope" },
    });
    await both("/link-social", {
      cookie: who.cookie,
      body: { provider: "discord", idToken: { token: "a" } },
    });
    const [node, rust] = await both("/link-social", {
      cookie: who.cookie,
      body: { provider: "github", ...AFTER },
    });
    expect(await row(stateOf(rust))).toEqual(await row(stateOf(node)));
    const [a, b] = await both("/link/steam", {
      cookie: who.cookie,
      body: AFTER,
    });
    expect(await row(stateOf(b))).toEqual(await row(stateOf(a)));

    // Unlinking, in each.
    for (const base of SERVERS) {
      const one = await member("unlinker");
      await both("/unlink-account", {
        cookie: one.cookie,
        body: { accountId: "x" },
      });
      const added = `t-${randomBytes(12).toString("hex")}`;
      await sql(
        `insert into account (id, "userId", "providerId", "accountId", "createdAt", "updatedAt") values ($1, $2, 'github', $1, now(), now())`,
        [added, one.id],
      );
      const got = await send(base, "/unlink-account", {
        cookie: one.cookie,
        body: { accountId: added },
        ip: freshIp(),
      });
      expect([got.status, got.text]).toEqual([200, '{"status":true}']);
      expect(
        await sql(`select id from account where "userId" = $1`, [one.id]),
      ).toHaveLength(1);
    }

    await sql(
      `update session set "createdAt" = now() at time zone 'utc' - interval '11 minutes' where "userId" = $1`,
      [who.id],
    );
    for (const [path, body] of [
      ["/link-social", { provider: "discord" }],
      ["/unlink-account", { accountId: discord }],
      ["/link/steam", {}],
    ] as const) {
      const [stale] = await both(path, { cookie: who.cookie, body });
      expect(stale.status).toBe(403);
    }
    // An ended session is nobody's, whatever the copy in the cookie says.
    await sql(`delete from session where "userId" = $1`, [who.id]);
    for (const [path, body] of [
      ["/link-social", { provider: "discord" }],
      ["/get-access-token", { accountId: discord }],
      ["/link/steam", {}],
    ] as const) {
      const [gone] = await both(path, { cookie: who.cookie, body });
      expect(gone.status).toBe(401);
    }
  });
});
