/**
 * The OAuth 2.1 / OpenID Connect provider in Rust (web-rs/crates/api/src/auth/provider) against the plugins in Node, on
 * one database: the same answers, and what one server makes (a signed request, a code, a token, a key) the other takes.
 * How to run it: lib.ts.
 */
import {
  createHash,
  generateKeyPairSync,
  randomBytes,
  sign as signWith,
} from "node:crypto";
import { request as httpRequest } from "node:http";
import { expect, it } from "vitest";
import {
  describeRust,
  freshIp,
  type Got,
  jar,
  member,
  NODE,
  ORIGIN,
  plain,
  RUST,
  send as fetched,
  type Sent,
  sql,
} from "./lib";

const BASE = `${ORIGIN}/api/auth`;
const CLIENT = "industrial-messiah";
const REDIRECT = "http://127.0.0.1:53682/callback";
const SCOPE = "openid profile offline_access worlds";
const BOTH = [NODE, RUST] as const;
const FORM = "application/x-www-form-urlencoded";

const b64 = (value: Buffer | string) =>
  Buffer.from(value).toString("base64url");
const sha = (value: string) =>
  createHash("sha256").update(value).digest("base64url");
const browse = { "sec-fetch-mode": "navigate", accept: "text/html" };

/** `fetch` says `sec-fetch-mode: cors` of itself, so a browser that navigates is played by `node:http`. */
function send(base: string, path: string, sent: Sent = {}): Promise<Got> {
  if (sent.headers?.["sec-fetch-mode"] !== "navigate")
    return fetched(base, path, sent);
  const body =
    sent.body === undefined
      ? undefined
      : typeof sent.body === "string"
        ? sent.body
        : JSON.stringify(sent.body);
  const headers: Record<string, string> = {
    "x-forwarded-for": sent.ip ?? freshIp(),
    "user-agent": "rust-auth-compare",
  };
  if (sent.origin !== false) headers.origin = sent.origin ?? ORIGIN;
  if (sent.cookie) headers.cookie = sent.cookie;
  if (body !== undefined) headers["content-type"] = "application/json";
  Object.assign(headers, sent.headers);
  const HEADERS = [
    "cache-control",
    "content-security-policy",
    "content-type",
    "location",
    "pragma",
    "www-authenticate",
  ];
  return new Promise((done, failed) => {
    const made = httpRequest(
      `${base}/api/auth${path}`,
      { method: sent.method ?? (body === undefined ? "GET" : "POST"), headers },
      (got) => {
        let text = "";
        got.setEncoding("utf8");
        got.on("data", (part) => (text += part));
        got.on("end", () => {
          const setCookies = got.headers["set-cookie"] ?? [];
          let json: Got["json"];
          try {
            json = JSON.parse(text);
          } catch {
            json = undefined;
          }
          done({
            status: got.statusCode!,
            text,
            json,
            headers: Object.fromEntries(
              HEADERS.flatMap((name) => {
                // The site's own policy is added by its edge to every answer; only a page's own is compared.
                const value = got.headers[name];
                if (
                  value === undefined ||
                  (name === "content-security-policy" &&
                    !String(value).startsWith("default-src 'none'"))
                )
                  return [];
                return [[name, String(value)]];
              }),
            ),
            setCookies,
            cookie: jar(sent.cookie, setCookies),
          });
        });
      },
    );
    made.on("error", failed);
    made.end(body);
  });
}

/** What differs between any two runs, made the same. */
const clean = (text: string) =>
  plain(text)
    .replace(/eyJ[\w-]+\.[\w-]+\.[\w-]+/g, "<jwt>")
    .replace(
      /(?<=(?:sig|exp|ba_iat|code|state|code_challenge|nonce|max_age_at)=)[^&"]+/g,
      "<v>",
    )
    .replace(/"(exp|iat|expires_at|expires_in|auth_time)":\d+/g, '"$1":<n>')
    .replace(/(?<![A-Za-z0-9])[A-Za-z]{32}(?![A-Za-z0-9])/g, "<token>")
    .replace(/(?<![A-Za-z0-9])c[a-z0-9]{24}(?![A-Za-z0-9])/g, "<cuid>");

const seen = (got: Got) => ({
  status: got.status,
  body: clean(got.text),
  headers: Object.fromEntries(
    Object.entries(got.headers).map(([name, value]) => [name, clean(value)]),
  ),
  cookies: got.setCookies.map(clean),
});

/** The same request to both, the same answer. Gives Rust's. */
async function same(path: string, sent: Sent = {}, note = path): Promise<Got> {
  const [node, rust] = [
    await send(NODE, path, sent),
    await send(RUST, path, sent),
  ];
  expect(seen(rust), note).toEqual(seen(node));
  return rust;
}

const form = (
  params: Record<string, string> | [string, string][],
  sent: Sent = {},
): Sent => ({
  origin: false,
  ...sent,
  method: "POST",
  body: new URLSearchParams(params).toString(),
  headers: { "content-type": FORM, ...sent.headers },
});

const token = (base: string, params: Record<string, string>, sent: Sent = {}) =>
  send(base, "/oauth2/token", form(params, sent));

function request(more: Record<string, string> = {}) {
  const verifier = randomBytes(32).toString("base64url");
  const params: Record<string, string> = {
    response_type: "code",
    client_id: CLIENT,
    redirect_uri: REDIRECT,
    scope: SCOPE,
    state: randomBytes(8).toString("hex"),
    code_challenge: sha(verifier),
    code_challenge_method: "S256",
    ...more,
  };
  return {
    verifier,
    params,
    path: `/oauth2/authorize?${new URLSearchParams(params)}`,
  };
}

type Member = Awaited<ReturnType<typeof member>>;

/** A consent given on `asks`, and the code on `answers`. */
async function code(
  who: Member,
  asks: string,
  answers: string,
  more: Record<string, string> = {},
) {
  await sql('delete from oauth_consent where "userId" = $1', [who.id]);
  const asked = request(more);
  const at = await send(asks, asked.path, {
    cookie: who.cookie,
    headers: browse,
  });
  expect(at.status, at.text).toBe(302);
  expect(at.headers.location).toMatch(/^\/oauth\/ask\?/);
  const oauth_query = at.headers.location!.slice("/oauth/ask?".length);
  const done = await send(answers, "/oauth2/consent", {
    cookie: who.cookie,
    body: { accept: true, oauth_query },
  });
  expect(done.status, done.text).toBe(200);
  const url = new URL(done.json.url);
  expect(url.origin + url.pathname).toBe(REDIRECT);
  expect(url.searchParams.get("state")).toBe(asked.params.state);
  expect(url.searchParams.get("iss")).toBe(BASE);
  return {
    code: url.searchParams.get("code")!,
    verifier: asked.verifier,
    oauth_query,
  };
}

const exchange = (
  base: string,
  grant: { code: string; verifier: string },
  more: Record<string, string> = {},
) =>
  token(base, {
    grant_type: "authorization_code",
    client_id: CLIENT,
    redirect_uri: REDIRECT,
    code: grant.code,
    code_verifier: grant.verifier,
    ...more,
  });

const refresh = (
  base: string,
  refresh_token: string,
  more: Record<string, string> = {},
) =>
  token(base, {
    grant_type: "refresh_token",
    client_id: CLIENT,
    refresh_token,
    ...more,
  });

async function signedIn(
  who: Member,
  at: string = NODE,
  more: Record<string, string> = {},
) {
  const got = await exchange(at, await code(who, at, at, more));
  expect(got.status, got.text).toBe(200);
  return got.json as {
    access_token: string;
    refresh_token: string;
    id_token: string;
  };
}

const userinfo = (
  base: string,
  access: string,
  scheme = "Bearer",
  headers: Record<string, string> = {},
) =>
  send(base, "/oauth2/userinfo", {
    origin: false,
    headers: { authorization: `${scheme} ${access}`, ...headers },
  });

const claimsOf = (jwt: string) =>
  JSON.parse(Buffer.from(jwt.split(".")[1]!, "base64url").toString());
const rows = async (user: string) =>
  (
    await sql<{ a: string; r: string }>(
      `select (select count(*) from oauth_access_token where "userId" = $1) a,
              (select count(*) from oauth_refresh_token where "userId" = $1) r`,
      [user],
    )
  )[0]!;

describeRust("oauth provider", () => {
  it("tells the same of itself and publishes the same keys", async () => {
    await same("/.well-known/openid-configuration");
    await same("/.well-known/oauth-authorization-server");
    await same("/jwks");
  });

  it("refuses a wrong authorization request the same way", async () => {
    const who = await member("refused");
    const cases: Record<string, string>[] = [
      {},
      { client_id: "nobody" },
      { client_id: "" },
      { redirect_uri: "http://127.0.0.1:1/other" },
      { redirect_uri: "https://evil.test/callback" },
      { redirect_uri: "http://evil.test/callback" },
      { redirect_uri: "http://localhost:5/callback" },
      { redirect_uri: "not a url" },
      { redirect_uri: "javascript:alert(1)" },
      { redirect_uri: `${REDIRECT}#x` },
      { redirect_uri: "" },
      { response_type: "token" },
      { response_type: "" },
      { scope: "openid email" },
      { scope: "" },
      { code_challenge: "" },
      { code_challenge_method: "plain" },
      { code_challenge_method: "" },
      { prompt: "none" },
      { prompt: "login" },
      { prompt: "create" },
      { prompt: "consent" },
      { prompt: "select_account" },
      { prompt: "nothing" },
      { prompt: "none login" },
      { prompt: " " },
      { max_age: "-1" },
      { max_age: "" },
      { max_age: "a" },
      { max_age: "0" },
      { max_age: "0100" },
      { claims: "nonsense" },
      { claims: '{"userinfo":{"name":null}}' },
      { claims: '{"userinfo":1}' },
      { claims: '{"id_token":{"acr":{"essential":true,"values":["1"]}}}' },
      { scope: "profile", claims: "{}" },
      { request: "x" },
      { request_uri: "urn:x" },
      { resource: "https://api.example.test" },
      { resource: "nonsense" },
      { resource: `${BASE}/oauth2/userinfo#a` },
      { dpop_jkt: "short" },
      { response_mode: "fragment", scope: "email" },
      { extra: "kept", ui_locales: "sv", zzz: "last" },
    ];
    for (const more of cases) {
      const { path } = request({
        state: "S",
        code_challenge: sha("v"),
        ...more,
      });
      await same(
        path,
        { headers: browse },
        `signed out ${JSON.stringify(more)}`,
      );
      await same(
        path,
        { headers: browse, cookie: who.cookie },
        `signed in ${JSON.stringify(more)}`,
      );
    }
    // As a fetch is answered, a name twice, a `POST`, and what is missing.
    const asked = request({ state: "S", code_challenge: sha("v") });
    await same(asked.path, { headers: { "sec-fetch-mode": "cors" } });
    await same(asked.path, { headers: { accept: "application/json" } });
    for (const name of [
      "scope",
      "client_id",
      "redirect_uri",
      "response_type",
      "state",
      "max_age",
      "claims",
    ]) {
      await same(
        `${asked.path}&${name}=1&${name}=2`,
        { headers: browse },
        `twice ${name}`,
      );
    }
    await same("/oauth2/authorize", { headers: browse });
    await same(
      "/oauth2/authorize",
      form(asked.params, { headers: browse, origin: ORIGIN }),
    );
    await same(
      "/oauth2/authorize",
      form(asked.params, {
        headers: browse,
        origin: "https://evil.test",
        cookie: who.cookie,
      }),
    );
    await same("/oauth2/authorize", { body: asked.params });
  });

  it("asks consent and takes the answer, whichever server signed the question", async () => {
    const who = await member("consent");
    for (const [asks, answers] of [
      [NODE, RUST],
      [RUST, NODE],
      [RUST, RUST],
    ] as const) {
      const grant = await code(who, asks, answers);
      const [row] = await sql<{ value: string; identifier: string }>(
        "select value, identifier from verification where identifier = $1",
        [sha(grant.code)],
      );
      expect(JSON.parse(row!.value).userId).toBe(who.id);
    }
    // Asked again once consent is kept: a code at once.
    const again = request();
    const at = await send(RUST, again.path, {
      cookie: who.cookie,
      headers: browse,
    });
    expect(at.headers.location).toMatch(
      new RegExp(`^${REDIRECT}\\?code=[A-Za-z0-9]{32}&state=`),
    );

    // The stored code's value, field for field.
    const values: string[] = [];
    for (const base of BOTH) {
      const asked = request({
        state: "S",
        code_challenge: sha("v"),
        nonce: "n",
      });
      const got = await send(base, asked.path, {
        cookie: who.cookie,
        headers: browse,
      });
      const made = new URL(got.headers.location!).searchParams.get("code")!;
      const [row] = await sql<{ value: string }>(
        "select value from verification where identifier = $1",
        [sha(made)],
      );
      values.push(row!.value.replace(/"authTime":\d+/, '"authTime":0'));
    }
    expect(values[1]).toBe(values[0]);

    const { oauth_query } = await code(who, NODE, NODE);
    const bad = oauth_query.replace(/sig=../, "sig=AA");
    const late = oauth_query.replace(/exp=\d+/, "exp=1");
    const bodies: unknown[] = [
      { accept: true },
      { accept: "yes", oauth_query },
      { oauth_query },
      { accept: true, oauth_query: bad },
      { accept: true, oauth_query: late },
      { accept: true, oauth_query: `${oauth_query}&sig=x` },
      { accept: true, oauth_query: `${oauth_query}&added=1` },
      { accept: true, oauth_query: 5 },
      { accept: false, oauth_query },
      { accept: true, oauth_query, scope: "openid email" },
      { accept: true, oauth_query, claims: { userinfo: { name: null } } },
      { accept: true, oauth_query, claims: [] },
      { accept: true, oauth_query, scope: "openid" },
    ];
    for (const body of bodies) {
      await sql('delete from oauth_consent where "userId" = $1', [who.id]);
      await same(
        "/oauth2/consent",
        { cookie: who.cookie, body },
        `consent ${JSON.stringify(body)}`,
      );
    }
    await same("/oauth2/consent", { body: { accept: true, oauth_query } });
    await same("/oauth2/consent", {
      cookie: who.cookie,
      body: { accept: true, oauth_query },
      origin: "https://evil.test",
    });
    for (const body of [
      {},
      { selected: true },
      { created: true, oauth_query },
      { postLogin: true, oauth_query },
      { selected: "y" },
    ]) {
      await same(
        "/oauth2/continue",
        { cookie: who.cookie, body },
        `continue ${JSON.stringify(body)}`,
      );
    }
  });

  it("goes on with the app after a sign-in that carried its request", async () => {
    const who = await member("resume");
    for (const prompt of [undefined, "login"]) {
      for (const signs of BOTH) {
        const asked = request(prompt ? { prompt } : {});
        const at = await send(signs === NODE ? RUST : NODE, asked.path, {
          headers: browse,
        });
        const oauth_query = at.headers.location!.slice(
          "/oauth/sign-in?".length,
        );
        const body = { email: who.email, password: who.password, oauth_query };
        const got = await send(signs, "/sign-in/email", { body });
        expect(got.status, got.text).toBe(200);
        expect(got.json.url, got.text).toMatch(/^\/oauth\/ask\?/);
        expect(got.setCookies.join()).toContain("better-auth.session_token=");
      }
    }
    const asked = request();
    const at = await send(NODE, asked.path, { headers: browse });
    const oauth_query = at.headers.location!.slice("/oauth/sign-in?".length);
    const ip = freshIp();
    for (const more of [
      { oauth_query: `${oauth_query}x` },
      { oauth_query, password: "wrong horse 9" },
    ]) {
      await same("/sign-in/email", {
        ip,
        body: { email: who.email, password: who.password, ...more },
      });
    }
  });

  it("exchanges the codes of one server on the other", async () => {
    const who = await member("codes");
    for (const [makes, takes] of [
      [NODE, RUST],
      [RUST, NODE],
      [RUST, RUST],
      [NODE, NODE],
    ] as const) {
      const grant = await code(who, makes, makes, { nonce: "n-1" });
      const got = await exchange(takes, grant);
      expect(got.status, got.text).toBe(200);
      expect(Object.keys(got.json)).toEqual([
        "access_token",
        "expires_in",
        "expires_at",
        "token_type",
        "refresh_token",
        "scope",
        "id_token",
      ]);
      expect(got.headers["cache-control"]).toBe("no-store");
      expect(Object.keys(claimsOf(got.json.id_token))).toEqual([
        "auth_time",
        "acr",
        "at_hash",
        "iss",
        "sub",
        "aud",
        "nonce",
        "iat",
        "exp",
      ]);
      // Each server's userinfo and introspection of the token, and the key set of the other verifies the ID token.
      for (const base of BOTH) {
        const info = await userinfo(base, got.json.access_token);
        expect(info.json, info.text).toEqual(
          expect.objectContaining({ sub: who.id }),
        );
        const jwks = (await send(base, "/jwks")).json.keys;
        const [head, body, signature] = got.json.id_token.split(".");
        const kid = JSON.parse(Buffer.from(head!, "base64url").toString()).kid;
        const key = jwks.find((one: { kid: string }) => one.kid === kid);
        const { verify, createPublicKey } = await import("node:crypto");
        expect(
          verify(
            null,
            Buffer.from(`${head}.${body}`),
            createPublicKey({ key, format: "jwk" }),
            Buffer.from(signature!, "base64url"),
          ),
        ).toBe(true);
      }
      await userinfoSame(got.json.access_token);
    }
  });

  async function userinfoSame(access: string) {
    await same("/oauth2/userinfo", {
      origin: false,
      headers: { authorization: `Bearer ${access}` },
    });
  }

  it("refuses a wrong exchange the same way and leaves the code", async () => {
    const who = await member("wrong");
    const grant = await code(who, NODE, NODE);
    const good = {
      grant_type: "authorization_code",
      client_id: CLIENT,
      redirect_uri: REDIRECT,
      code: grant.code,
      code_verifier: grant.verifier,
    };
    const without = (name: string) =>
      Object.fromEntries(Object.entries(good).filter(([key]) => key !== name));
    const cases: Record<string, string>[] = [
      {},
      without("grant_type"),
      { ...good, grant_type: "  " },
      { ...good, grant_type: "password" },
      { ...good, grant_type: "client_credentials" },
      without("client_id"),
      { ...good, client_id: "nobody" },
      without("code"),
      without("code_verifier"),
      without("redirect_uri"),
      { ...good, redirect_uri: "http://127.0.0.1:1/callback" },
      { ...good, redirect_uri: "nonsense" },
      { ...good, code_verifier: "x".repeat(43) },
      { ...good, client_secret: "s" },
      { ...good, client_assertion: "a" },
      { ...good, resource: "https://api.example.test" },
      { ...good, resource: "nonsense" },
    ];
    for (const params of cases)
      await same("/oauth2/token", form(params), JSON.stringify(params));
    await same(
      "/oauth2/token",
      form([...Object.entries(good), ["client_id", CLIENT]]),
    );
    await same(
      "/oauth2/token",
      form([
        ...Object.entries(good),
        ["client_secret", "a"],
        ["client_secret", "b"],
      ]),
    );
    for (const authorization of [
      "Basic eDp5",
      "Basic !!!",
      "Bearer abc",
      "Digest x",
      '"',
    ]) {
      await same(
        "/oauth2/token",
        form(good, { headers: { authorization } }),
        authorization,
      );
    }
    await same("/oauth2/token", { body: good, origin: false });
    await same(
      "/oauth2/token",
      form(good, { cookie: who.cookie, origin: "https://evil.test" }),
    );
    await same("/oauth2/token", { method: "POST", origin: false });
    expect((await exchange(RUST, grant)).status).toBe(200);
  });

  it("gives nothing for a code that comes back, and takes what it gave", async () => {
    const who = await member("reuse");
    for (const [first, second] of [
      [NODE, RUST],
      [RUST, NODE],
      [RUST, RUST],
    ] as const) {
      await sql('delete from oauth_refresh_token where "userId" = $1', [
        who.id,
      ]);
      await sql('delete from oauth_access_token where "userId" = $1', [who.id]);
      const grant = await code(who, NODE, NODE);
      expect((await exchange(first, grant)).status).toBe(200);
      const again = await exchange(second, grant);
      expect([again.status, again.json]).toEqual([
        400,
        { error_description: "invalid code", error: "invalid_grant" },
      ]);
      expect(await rows(who.id)).toEqual({ a: "0", r: "0" });
    }
    // Expired.
    const grant = await code(who, NODE, NODE);
    await sql(
      `update verification set "expiresAt" = now() at time zone 'utc' - interval '1 minute' where identifier = $1`,
      [sha(grant.code)],
    );
    await same(
      "/oauth2/token",
      form({
        grant_type: "authorization_code",
        client_id: CLIENT,
        redirect_uri: REDIRECT,
        code: grant.code,
        code_verifier: grant.verifier,
      }),
    );
    // The session it was made in is gone.
    const other = await member("gone");
    const orphan = await code(other, NODE, NODE);
    await sql('delete from session where "userId" = $1', [other.id]);
    const got = await exchange(RUST, orphan);
    expect([got.status, got.json]).toEqual([
      400,
      {
        error_description: "session no longer exists",
        error: "invalid_request",
      },
    ]);
  });

  it("gives one code to one of two who bring it at once", async () => {
    const who = await member("race");
    for (const pair of [
      [RUST, RUST],
      [RUST, NODE],
      [NODE, RUST],
    ] as const) {
      for (let turn = 0; turn < 4; turn++) {
        const grant = await code(who, NODE, NODE);
        const got = await Promise.all(
          pair.map((base) => exchange(base, grant)),
        );
        expect(
          got.filter((one) => one.status === 200).length,
          got.map((one) => one.text).join(),
        ).toBeLessThanOrEqual(1);
        expect(
          got.filter((one) => one.status === 400).length,
        ).toBeGreaterThanOrEqual(1);
      }
    }
  });

  it("rotates a refresh token, answers the same again for a while, and ends the family after", async () => {
    const who = await member("rotate");
    for (const [makes, turns, again] of [
      [NODE, RUST, NODE],
      [RUST, NODE, RUST],
      [RUST, RUST, RUST],
    ] as const) {
      const first = await signedIn(who, makes);
      const second = await refresh(turns, first.refresh_token);
      expect(second.status, second.text).toBe(200);
      expect(second.json.refresh_token).not.toBe(first.refresh_token);
      const replay = await refresh(again, first.refresh_token);
      expect(replay.status, replay.text).toBe(200);
      expect({ ...replay.json, expires_in: 0 }).toEqual({
        ...second.json,
        expires_in: 0,
      });
      expect(Object.keys(replay.json)).toEqual(Object.keys(second.json));
      // Asked differently within the interval: refused, and the family stays.
      const narrowed = await same(
        "/oauth2/token",
        form({
          grant_type: "refresh_token",
          client_id: CLIENT,
          refresh_token: first.refresh_token,
          scope: "openid",
        }),
      );
      expect(narrowed.status).toBe(400);
      expect((await userinfo(RUST, second.json.access_token)).status).toBe(200);
      // After it: theft. Every token of this member for this app ends.
      await sql(
        `update oauth_refresh_token set "rotationReplayExpiresAt" = "rotationReplayExpiresAt" - interval '1 hour' where "userId" = $1`,
        [who.id],
      );
      const stolen = await refresh(again, first.refresh_token);
      expect([stolen.status, stolen.json]).toEqual([
        400,
        { error_description: "invalid refresh token", error: "invalid_grant" },
      ]);
      expect(await rows(who.id)).toEqual({ a: "0", r: "0" });
      expect((await refresh(turns, second.json.refresh_token)).status).toBe(
        400,
      );
    }
  });

  it("refuses a wrong refresh the same way, narrows scopes, and keeps what offline_access keeps", async () => {
    const who = await member("refresh");
    const first = await signedIn(who);
    const good = {
      grant_type: "refresh_token",
      client_id: CLIENT,
      refresh_token: first.refresh_token,
    };
    for (const params of [
      { grant_type: "refresh_token" },
      { grant_type: "refresh_token", client_id: CLIENT },
      { ...good, client_id: "nobody" },
      { ...good, refresh_token: "x".repeat(32) },
      { ...good, scope: "openid email" },
      { ...good, resource: "https://api.example.test" },
    ]) {
      await same("/oauth2/token", form(params), JSON.stringify(params));
    }
    // Signed out: the grant lives on with `offline_access`, without a session, and cannot then be narrowed below it.
    await sql('delete from session where "userId" = $1', [who.id]);
    const narrowed = await same(
      "/oauth2/token",
      form({ ...good, scope: "openid profile" }),
    );
    expect(narrowed.status).toBe(400);
    const lives = await refresh(RUST, first.refresh_token);
    expect(lives.status, lives.text).toBe(200);
    // Narrowed while the session lives, the new token is bound to it.
    const bound = await member("bound");
    const tokens = await signedIn(bound);
    const after = await refresh(RUST, tokens.refresh_token, {
      scope: "openid profile",
    });
    expect(after.json.scope, after.text).toBe("openid profile");
    await sql('delete from session where "userId" = $1', [bound.id]);
    const more = await same(
      "/oauth2/token",
      form({ ...good, refresh_token: after.json.refresh_token }),
    );
    expect(more.status).toBe(400);
    const expired = await signedIn(await member("old"));
    await sql(
      `update oauth_refresh_token set "expiresAt" = "createdAt" - interval '1 day' where token = $1`,
      [sha(expired.refresh_token)],
    );
    await same(
      "/oauth2/token",
      form({ ...good, refresh_token: expired.refresh_token }),
    );
  });

  it("gives a refresh token to one of two who bring it at once", async () => {
    const who = await member("twice");
    for (const pair of [
      [RUST, RUST],
      [RUST, NODE],
      [NODE, RUST],
    ] as const) {
      for (let turn = 0; turn < 4; turn++) {
        const first = await signedIn(who);
        const got = await Promise.all(
          pair.map((base) => refresh(base, first.refresh_token)),
        );
        const given = new Set(
          got
            .filter((one) => one.status === 200)
            .map((one) => one.json.refresh_token),
        );
        expect(given.size, got.map((one) => one.text).join()).toBe(1);
      }
    }
  });

  it("tells and revokes tokens the same way", async () => {
    const who = await member("revoke");
    const tokens = await signedIn(who);
    const cases: Record<string, string>[] = [
      {},
      { token: tokens.access_token },
      { token: tokens.access_token, client_id: CLIENT },
      { token: tokens.access_token, client_id: CLIENT, client_secret: "s" },
      { token: tokens.access_token, client_id: "nobody", client_secret: "s" },
      { token: "", client_id: CLIENT, client_secret: "s" },
    ];
    for (const params of cases)
      await same(
        "/oauth2/introspect",
        form(params),
        `introspect ${JSON.stringify(params)}`,
      );
    for (const params of [
      {},
      { token: "x" },
      { token: "", client_id: CLIENT },
      { token: "x", client_id: "nobody" },
      { token: "x".repeat(32), client_id: CLIENT },
      {
        token: "x".repeat(32),
        client_id: CLIENT,
        token_type_hint: "access_token",
      },
      {
        token: "x".repeat(32),
        client_id: CLIENT,
        token_type_hint: "refresh_token",
      },
      { token: "a.b.c", client_id: CLIENT },
      { token: tokens.id_token, client_id: CLIENT },
    ]) {
      await same(
        "/oauth2/revoke",
        form(params),
        `revoke ${JSON.stringify(params)}`,
      );
    }
    // Made by Node, revoked by each.
    for (const base of BOTH) {
      const made = await signedIn(who);
      const gone = await send(
        base,
        "/oauth2/revoke",
        form({ client_id: CLIENT, token: made.access_token }),
      );
      expect([gone.status, gone.text]).toEqual([200, ""]);
      expect((await userinfo(RUST, made.access_token)).status).toBe(401);
      const ended = await send(
        base,
        "/oauth2/revoke",
        form({ client_id: CLIENT, token: made.refresh_token }),
      );
      expect([ended.status, ended.text]).toEqual([200, ""]);
      expect((await refresh(RUST, made.refresh_token)).status).toBe(400);
    }
    const [left, right] = [await signedIn(who), await signedIn(who)];
    for (const [base, made] of [
      [NODE, left],
      [RUST, right],
    ] as const) {
      await send(
        base,
        "/oauth2/revoke",
        form({ client_id: CLIENT, token: made.refresh_token }),
      );
    }
    // A revoked refresh token that is revoked again ends the family: the same words.
    const [a, b] = [
      await send(
        NODE,
        "/oauth2/revoke",
        form({ client_id: CLIENT, token: left.refresh_token }),
      ),
      await send(
        RUST,
        "/oauth2/revoke",
        form({ client_id: CLIENT, token: right.refresh_token }),
      ),
    ];
    expect(seen(b)).toEqual(seen(a));
  });

  it("answers userinfo the same way", async () => {
    const who = await member("names");
    await sql('update "user" set name = $2 where id = $1', [
      who.id,
      "two  names here",
    ]);
    const tokens = await signedIn(who, NODE, {
      claims: '{"userinfo":{"family_name":null,"email":null}}',
    });
    const noOpenid = await signedIn(who, NODE, {
      scope: "profile offline_access",
    });
    const auth = (authorization: string): Sent => ({
      origin: false,
      headers: { authorization },
    });
    for (const sent of [
      {},
      auth(""),
      auth(`Bearer ${tokens.access_token}`),
      auth(`bearer   ${tokens.access_token}`),
      auth(tokens.access_token),
      auth(`DPoP ${tokens.access_token}`),
      auth("Bearer nothing"),
      auth("DPoP nothing"),
      auth(`Bearer ${tokens.refresh_token}`),
      auth(`Bearer ${tokens.id_token}`),
      auth(`Bearer ${noOpenid.access_token}`),
      form({ access_token: tokens.access_token }),
      form(
        { access_token: tokens.access_token },
        { headers: { authorization: `Bearer ${tokens.access_token}` } },
      ),
      {
        method: "POST",
        origin: false,
        headers: { authorization: `Bearer ${tokens.access_token}` },
      },
    ] as Sent[]) {
      await same("/oauth2/userinfo", sent, JSON.stringify(sent));
    }
    await sql(
      `update oauth_access_token set "expiresAt" = "createdAt" - interval '1 day' where token = $1`,
      [sha(tokens.access_token)],
    );
    await same("/oauth2/userinfo", auth(`Bearer ${tokens.access_token}`));
  });

  it("makes a JWT access token for its own address, which both read", async () => {
    const who = await member("jwt");
    const resource = `${BASE}/oauth2/userinfo`;
    for (const [makes, reads] of [
      [NODE, RUST],
      [RUST, NODE],
    ] as const) {
      const grant = await code(who, NODE, NODE, { resource });
      const got = await exchange(makes, grant, { resource });
      expect(got.status, got.text).toBe(200);
      expect(Object.keys(claimsOf(got.json.access_token))).toEqual([
        "sub",
        "aud",
        "client_id",
        "azp",
        "scope",
        "sid",
        "iss",
        "iat",
        "exp",
        "jti",
      ]);
      const info = await userinfo(reads, got.json.access_token);
      expect(info.status, info.text).toBe(200);
      await same("/oauth2/userinfo", {
        origin: false,
        headers: { authorization: `Bearer ${got.json.access_token}` },
      });
      await same(
        "/oauth2/revoke",
        form({ client_id: CLIENT, token: got.json.access_token }),
      );
      const tampered = `${got.json.access_token.slice(0, -4)}AAAA`;
      await same("/oauth2/userinfo", {
        origin: false,
        headers: { authorization: `Bearer ${tampered}` },
      });
      expect((await refresh(reads, got.json.refresh_token)).status).toBe(200);
    }
  });

  it("binds tokens to a DPoP key and takes a proof once, on either server", async () => {
    const who = await member("dpop");
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const jwk = publicKey.export({ format: "jwk" });
    const proof = (
      htm: string,
      path: string,
      more: Record<string, unknown> = {},
    ) => {
      const head = b64(JSON.stringify({ typ: "dpop+jwt", alg: "EdDSA", jwk }));
      const body = b64(
        JSON.stringify({
          htm,
          htu: `${BASE}${path}`,
          jti: randomBytes(12).toString("hex"),
          iat: Math.floor(Date.now() / 1000),
          ...more,
        }),
      );
      return `${head}.${body}.${b64(signWith(null, Buffer.from(`${head}.${body}`), privateKey))}`;
    };
    const grant = await code(who, NODE, NODE);
    const dpop = proof("POST", "/oauth2/token");
    const got = await token(
      RUST,
      {
        grant_type: "authorization_code",
        client_id: CLIENT,
        redirect_uri: REDIRECT,
        code: grant.code,
        code_verifier: grant.verifier,
      },
      { headers: { dpop } },
    );
    expect(got.status, got.text).toBe(200);
    expect(got.json.token_type).toBe("DPoP");
    const access = got.json.access_token as string;
    const ath = sha(access);
    for (const base of BOTH) {
      const info = await userinfo(base, access, "DPoP", {
        dpop: proof("GET", "/oauth2/userinfo", { ath }),
      });
      expect(info.status, info.text).toBe(200);
    }
    for (const [first, second] of [
      [NODE, RUST],
      [RUST, NODE],
    ] as const) {
      const once = proof("GET", "/oauth2/userinfo", { ath });
      expect(
        (await userinfo(first, access, "DPoP", { dpop: once })).status,
      ).toBe(200);
      const twice = await userinfo(second, access, "DPoP", { dpop: once });
      expect([twice.status, twice.json.error_description]).toEqual([
        401,
        "DPoP proof jti has already been used",
      ]);
    }
    for (const headers of [
      {},
      { dpop: proof("POST", "/oauth2/userinfo", { ath }) },
      { dpop: proof("GET", "/oauth2/token", { ath }) },
      { dpop: proof("GET", "/oauth2/userinfo") },
      { dpop: proof("GET", "/oauth2/userinfo", { ath, iat: 1 }) },
    ] as Record<string, string>[]) {
      await same(
        "/oauth2/userinfo",
        {
          origin: false,
          headers: { authorization: `DPoP ${access}`, ...headers },
        },
        JSON.stringify(headers),
      );
    }
    await same("/oauth2/userinfo", {
      origin: false,
      headers: { authorization: `Bearer ${access}` },
    });
    await same(
      "/oauth2/token",
      form({
        grant_type: "refresh_token",
        client_id: CLIENT,
        refresh_token: got.json.refresh_token,
      }),
    );
    const turned = await refresh(RUST, got.json.refresh_token, {});
    expect(turned.status).toBe(400);
    const rotated = await token(
      NODE,
      {
        grant_type: "refresh_token",
        client_id: CLIENT,
        refresh_token: got.json.refresh_token,
      },
      { headers: { dpop: proof("POST", "/oauth2/token") } },
    );
    expect(rotated.status, rotated.text).toBe(200);
    const again = await token(
      RUST,
      {
        grant_type: "refresh_token",
        client_id: CLIENT,
        refresh_token: got.json.refresh_token,
      },
      { headers: { dpop: proof("POST", "/oauth2/token") } },
    );
    expect(again.json?.refresh_token, again.text).toBe(
      rotated.json.refresh_token,
    );
  });

  it("shows consents and the app, and ends a consent, the same way", async () => {
    const who = await member("consents");
    const other = await member("other");
    await code(who, NODE, NODE);
    const list = await same("/oauth2/get-consents", { cookie: who.cookie });
    const id = list.json[0].id as string;
    await same("/oauth2/get-consents", {});
    for (const query of [`?id=${id}`, "?id=", "?id=none", "", "?id=a&id=b"]) {
      await same(`/oauth2/get-consent${query}`, { cookie: who.cookie }, query);
    }
    await same(`/oauth2/get-consent?id=${id}`, { cookie: other.cookie });
    for (const query of [`?client_id=${CLIENT}`, "?client_id=nobody", ""]) {
      await same(
        `/oauth2/public-client${query}`,
        { cookie: who.cookie },
        query,
      );
    }
    await same(`/oauth2/public-client?client_id=${CLIENT}`, {});
    for (const body of [{}, { client_id: CLIENT }, { client_id: 1 }])
      await same("/oauth2/public-client-prelogin", { body });
    for (const body of [{}, { id: "none" }, { id: "" }])
      await same("/oauth2/delete-consent", { cookie: who.cookie, body });
    await same("/oauth2/delete-consent", {
      cookie: other.cookie,
      body: { id },
    });
    await same("/oauth2/delete-consent", { body: { id } });
    await same("/oauth2/delete-consent", {
      cookie: who.cookie,
      body: { id },
      origin: "https://evil.test",
    });
    const gone = await send(RUST, "/oauth2/delete-consent", {
      cookie: who.cookie,
      body: { id },
    });
    await code(who, NODE, NODE);
    const next = (
      await send(NODE, "/oauth2/get-consents", { cookie: who.cookie })
    ).json[0].id;
    const node = await send(NODE, "/oauth2/delete-consent", {
      cookie: who.cookie,
      body: { id: next },
    });
    expect(seen(gone)).toEqual(seen(node));
  });

  it("signs a browser out at an app’s asking the same way", async () => {
    const who = await member("logout");
    const tokens = await signedIn(who);
    const navigate: Sent = { cookie: who.cookie, headers: browse };
    const stripped = (got: Got) => ({
      ...seen(got),
      cookies: got.setCookies.map((line) => line.replace(/=[^;]*/, "=<v>")),
    });
    for (const [path, sent] of [
      ["/oauth2/end-session", {}],
      ["/oauth2/end-session", navigate],
      ["/oauth2/end-session", { cookie: who.cookie }],
      [`/oauth2/end-session?client_id=${CLIENT}`, navigate],
      ["/oauth2/end-session?client_id=nobody", navigate],
      [`/oauth2/end-session?id_token_hint=${tokens.id_token}`, navigate],
      [`/oauth2/end-session?id_token_hint=${tokens.id_token}`, {}],
      ["/oauth2/end-session?id_token_hint=nonsense", navigate],
      [
        "/oauth2/end-session?post_logout_redirect_uri=http://evil.test/",
        navigate,
      ],
      ["/oauth2/end-session?post_logout_redirect_uri=nonsense", {}],
      ["/oauth2/end-session?state=1&state=2", {}],
      [
        "/oauth2/end-session",
        form(
          { state: "x" },
          { cookie: who.cookie, origin: ORIGIN, headers: browse },
        ),
      ],
    ] as [string, Sent][]) {
      const [node, rust] = [
        await send(NODE, path, sent),
        await send(RUST, path, sent),
      ];
      // Node's server replaces the caching of every HTML answer with that of its pages. Rust keeps the plugin's.
      if (rust.headers["content-type"]?.startsWith("text/html")) {
        expect(rust.headers["cache-control"]).toBe("no-store");
        delete node.headers["cache-control"];
        delete rust.headers["cache-control"];
      }
      expect(stripped(rust), path).toEqual(stripped(node));
    }
    // The page Node asked with is confirmed on Rust, and the other way round.
    for (const [asks, ends] of [
      [NODE, RUST],
      [RUST, NODE],
    ] as const) {
      const one = await member("confirm");
      const page = await send(asks, "/oauth2/end-session", {
        cookie: one.cookie,
        headers: browse,
      });
      const sent = form(
        { action: "confirm" },
        { cookie: page.cookie, origin: ORIGIN, headers: browse },
      );
      const done = await send(ends, "/oauth2/end-session/confirm", sent);
      expect(done.status, done.text).toBe(200);
      expect(done.text).toContain("Logged out.");
      expect(
        (await sql('select 1 from session where "userId" = $1', [one.id]))
          .length,
      ).toBe(0);
    }
    for (const sent of [
      form({}),
      form({ action: "no" }),
      form({ action: "confirm" }, { headers: browse }),
      form({ action: "confirm" }),
    ]) {
      await same("/oauth2/end-session/confirm", sent);
    }
  });

  it("serves a confidential app the same way: introspection, and signing out by its ID token", async () => {
    const id = `test-confidential-${randomBytes(4).toString("hex")}`;
    const secret = "a secret of the app";
    const after = "https://app.example.test/after";
    await sql(
      `insert into oauth_client (id, "clientId", "clientSecret", name, "redirectUris", "postLogoutRedirectUris", scopes,
         "grantTypes", "responseTypes", "tokenEndpointAuthMethod", "applicationType", "requirePKCE", "enableEndSession",
         "createdAt", "updatedAt", contacts)
       values ($1, $1, $2, 'Test', $3, $4, $5, $6, '{code}', 'client_secret_post', 'web', true, true, now(), now(), '{a@example.test}')`,
      [
        id,
        sha(secret),
        ["https://app.example.test/callback"],
        [after],
        SCOPE.split(" "),
        ["authorization_code", "refresh_token"],
      ],
    );
    try {
      const flow = async (
        who: Member,
        at: string,
        more: Record<string, string> = {},
      ) => {
        const asked = request({
          client_id: id,
          redirect_uri: "https://app.example.test/callback",
          ...more,
        });
        const got = await send(at, asked.path, {
          cookie: who.cookie,
          headers: browse,
        });
        let url = got.headers.location!;
        if (url.startsWith("/oauth/ask?")) {
          const done = await send(at, "/oauth2/consent", {
            cookie: who.cookie,
            body: { accept: true, oauth_query: url.slice(11) },
          });
          url = done.json.url;
        }
        const tokens = await token(at, {
          grant_type: "authorization_code",
          client_id: id,
          client_secret: secret,
          redirect_uri: "https://app.example.test/callback",
          code: new URL(url).searchParams.get("code")!,
          code_verifier: asked.verifier,
          ...(more.resource ? { resource: more.resource } : {}),
        });
        expect(tokens.status, tokens.text).toBe(200);
        return tokens.json as {
          access_token: string;
          refresh_token: string;
          id_token: string;
        };
      };
      const who = await member("confidential");
      const basic = {
        authorization: `Basic ${Buffer.from(`${id}:${encodeURIComponent(secret)}`).toString("base64")}`,
      };
      for (const [makes, takes] of [
        [NODE, RUST],
        [RUST, NODE],
      ] as const) {
        const opaque = await flow(who, makes);
        const jwt = await flow(who, makes, {
          resource: `${BASE}/oauth2/userinfo`,
        });
        expect(claimsOf(opaque.id_token).sid).toBeTruthy();
        expect(
          (await refresh(takes, opaque.refresh_token, { client_id: id }))
            .status,
        ).toBe(400);
        const creds = { client_id: id, client_secret: secret };
        for (const value of [
          opaque.access_token,
          `Bearer ${opaque.access_token}`,
          opaque.refresh_token,
          jwt.access_token,
          opaque.id_token,
          "x".repeat(32),
        ]) {
          for (const hint of ["", "access_token", "refresh_token"]) {
            const params = {
              ...creds,
              token: value,
              ...(hint ? { token_type_hint: hint } : {}),
            };
            await same(
              "/oauth2/introspect",
              form(params),
              `introspect ${value.slice(0, 8)} ${hint}`,
            );
          }
        }
        expect(
          (
            await send(
              takes,
              "/oauth2/introspect",
              form({ ...creds, token: opaque.access_token }),
            )
          ).json.active,
        ).toBe(true);
        await same(
          "/oauth2/introspect",
          form({ client_id: id, client_secret: "wrong", token: "x" }),
        );
        await same(
          "/oauth2/introspect",
          form({ token: "x" }, { headers: basic }),
        );
        await same(
          "/oauth2/revoke",
          form({ ...creds, token: jwt.access_token }),
        );
        await same("/oauth2/revoke", form({ client_id: id, token: "x" }));
        // Another app's refresh token is not this one's to end.
        const theirs = await signedIn(who);
        await same(
          "/oauth2/revoke",
          form({ ...creds, token: theirs.refresh_token }),
        );
        await same(
          "/oauth2/revoke",
          form({ ...creds, token: theirs.access_token }),
        );
        await same(
          "/oauth2/token",
          form({
            grant_type: "refresh_token",
            ...creds,
            refresh_token: theirs.refresh_token,
          }),
        );
        expect((await refresh(takes, theirs.refresh_token)).status).toBe(200);
      }
      // Signed out by the ID token of one server at the other; refused and asked the same way otherwise.
      for (const [makes, ends] of [
        [NODE, RUST],
        [RUST, NODE],
        [NODE, NODE],
      ] as const) {
        const one = await member("rp-logout");
        const tokens = await flow(one, makes);
        const path = `/oauth2/end-session?id_token_hint=${tokens.id_token}&post_logout_redirect_uri=${encodeURIComponent(after)}&state=s+1`;
        const done = await send(ends, path, {
          cookie: one.cookie,
          headers: browse,
        });
        expect(done.status, done.text).toBe(302);
        expect(done.headers.location).toBe(`${after}?state=s+1`);
        expect(done.setCookies.join()).toContain(
          "better-auth.session_token=; Max-Age=0",
        );
        expect(
          (await sql('select 1 from session where "userId" = $1', [one.id]))
            .length,
        ).toBe(0);
        const [left] = await sql<{ revoked: Date | null }>(
          "select revoked from oauth_access_token where token = $1",
          [sha(tokens.access_token)],
        );
        expect(left!.revoked).not.toBeNull();
      }
      const one = await member("rp-other");
      const tokens = await flow(one, NODE);
      const stripped = (got: Got) => ({
        ...seen(got),
        cookies: got.setCookies.map((line) => line.replace(/=[^;]*/, "=<v>")),
        headers: {},
      });
      for (const query of [
        `id_token_hint=${tokens.id_token.slice(0, -4)}AAAA`,
        `id_token_hint=${tokens.id_token}&client_id=${CLIENT}`,
        `client_id=${id}&post_logout_redirect_uri=${encodeURIComponent(after)}`,
        `client_id=${id}&post_logout_redirect_uri=https%3A%2F%2Fevil.test%2F`,
      ]) {
        for (const sent of [
          { headers: browse },
          {},
          { cookie: who.cookie, headers: browse },
          { cookie: who.cookie },
        ] as Sent[]) {
          const path = `/oauth2/end-session?${query}`;
          const [node, rust] = [
            await send(NODE, path, sent),
            await send(RUST, path, sent),
          ];
          expect(stripped(rust), path).toEqual(stripped(node));
        }
      }
      for (const [asks, ends] of [
        [NODE, RUST],
        [RUST, NODE],
      ] as const) {
        const last = await member("rp-confirm");
        const path = `/oauth2/end-session?client_id=${id}&post_logout_redirect_uri=${encodeURIComponent(after)}&state=q`;
        const page = await send(asks, path, {
          cookie: last.cookie,
          headers: browse,
        });
        const done = await send(
          ends,
          "/oauth2/end-session/confirm",
          form(
            { action: "confirm" },
            { cookie: page.cookie, origin: ORIGIN, headers: browse },
          ),
        );
        expect(done.headers.location, done.text).toBe(`${after}?state=q`);
      }
      await same(`/oauth2/public-client?client_id=${id}`, {
        cookie: who.cookie,
      });
      await sql(
        'update oauth_client set disabled = true where "clientId" = $1',
        [id],
      );
      await same(`/oauth2/public-client?client_id=${id}`, {
        cookie: who.cookie,
      });
      await same(
        "/oauth2/introspect",
        form({ client_id: id, client_secret: secret, token: "x" }),
      );
      await same(
        request({ client_id: id, state: "S", code_challenge: sha("v") }).path,
        { headers: browse },
      );
    } finally {
      await sql('delete from oauth_client where "clientId" = $1', [id]);
    }
  });

  it("makes a key the other server signs and verifies with", async () => {
    const who = await member("keys");
    for (const [makes, then] of [
      [RUST, NODE],
      [NODE, RUST],
    ] as const) {
      await sql("delete from jwks");
      await send(makes, "/jwks");
      const tokens = await signedIn(who, then, {
        resource: `${BASE}/oauth2/userinfo`,
      }).catch(async () => {
        const grant = await code(who, then, then, {
          resource: `${BASE}/oauth2/userinfo`,
        });
        return (await exchange(then, grant)).json;
      });
      expect((await userinfo(makes, tokens.access_token)).status).toBe(200);
      expect((await sql("select 1 from jwks")).length).toBe(1);
      await same("/jwks");
    }
  });

  it("limits as Node does", async () => {
    for (const [path, most] of [
      ["/oauth2/token", 20],
      ["/oauth2/revoke", 30],
    ] as const) {
      const ips = [freshIp(), freshIp()];
      const last: Got[] = [];
      for (const [at, base] of BOTH.entries()) {
        let got: Got | undefined;
        for (let n = 0; n <= most; n++)
          got = await send(base, path, form({ token: "x" }, { ip: ips[at] }));
        last.push(got!);
      }
      expect(last[1]!.status).toBe(429);
      expect(seen(last[1]!)).toEqual(seen(last[0]!));
    }
  });
});
