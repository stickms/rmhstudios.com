/**
 * `/api/auth/passkey/*` in Rust beside `@better-auth/passkey`, with an authenticator written here: it makes keys, signs
 * as a browser's would, and can be told to get any one thing wrong. How to run: `lib.ts`.
 */
import {
  createHash,
  generateKeyPairSync,
  type KeyObject,
  randomBytes,
  sign,
} from "node:crypto";
import { beforeAll, expect, it } from "vitest";
import {
  describeRust,
  type Got,
  member,
  NODE,
  ORIGIN,
  RUST,
  type Sent,
  send,
  shape,
  sql,
} from "./lib";

const RP_ID = process.env.PASSKEY_RP_ID ?? new URL(ORIGIN).hostname;
const SERVERS = [NODE, RUST] as const;

/* ── CBOR, as much as a key and an attestation need ───────────────────────── */

type Cbor = number | string | Buffer | Cbor[] | Map<number | string, Cbor>;

function head(major: number, n: number): Buffer {
  if (n < 24) return Buffer.from([(major << 5) | n]);
  if (n < 256) return Buffer.from([(major << 5) | 24, n]);
  if (n < 65536) return Buffer.from([(major << 5) | 25, n >> 8, n & 255]);
  const out = Buffer.alloc(5);
  out[0] = (major << 5) | 26;
  out.writeUInt32BE(n, 1);
  return out;
}

function cbor(value: Cbor): Buffer {
  if (typeof value === "number")
    return value < 0 ? head(1, -1 - value) : head(0, value);
  if (typeof value === "string")
    return Buffer.concat([
      head(3, Buffer.byteLength(value)),
      Buffer.from(value),
    ]);
  if (Buffer.isBuffer(value))
    return Buffer.concat([head(2, value.length), value]);
  if (Array.isArray(value))
    return Buffer.concat([head(4, value.length), ...value.map(cbor)]);
  return Buffer.concat([
    head(5, value.size),
    ...[...value].flatMap(([k, v]) => [cbor(k), cbor(v)]),
  ]);
}

/* ── The authenticator ────────────────────────────────────────────────────── */

type Alg = -7 | -8 | -257 | -37 | -35;

interface Key {
  alg: Alg;
  id: Buffer;
  private: KeyObject;
  cose: Buffer;
  counter: number;
}

const unb64 = (text: string) => Buffer.from(text, "base64url");

function makeKey(alg: Alg = -7): Key {
  const id = randomBytes(32);
  const pair =
    alg === -7
      ? generateKeyPairSync("ec", { namedCurve: "P-256" })
      : alg === -35
        ? generateKeyPairSync("ec", { namedCurve: "P-384" })
        : alg === -8
          ? generateKeyPairSync("ed25519")
          : generateKeyPairSync("rsa", { modulusLength: 2048 });
  const jwk = pair.publicKey.export({ format: "jwk" });
  const map = new Map<number, Cbor>();
  if (jwk.kty === "EC") {
    map
      .set(1, 2)
      .set(3, alg)
      .set(-1, alg === -7 ? 1 : 2)
      .set(-2, unb64(jwk.x!))
      .set(-3, unb64(jwk.y!));
  } else if (jwk.kty === "OKP") {
    map.set(1, 1).set(3, alg).set(-1, 6).set(-2, unb64(jwk.x!));
  } else {
    map.set(1, 3).set(3, alg).set(-1, unb64(jwk.n!)).set(-2, unb64(jwk.e!));
  }
  return { alg, id, private: pair.privateKey, cose: cbor(map), counter: 0 };
}

function signed(key: Key, data: Buffer): Buffer {
  if (key.alg === -8) return sign(null, data, key.private);
  if (key.alg === -35) return sign("sha384", data, key.private);
  if (key.alg === -37)
    return sign("sha256", data, {
      key: key.private,
      padding: 6,
      saltLength: 32,
    });
  return sign("sha256", data, key.private);
}

const sha256 = (data: Buffer | string) =>
  createHash("sha256").update(data).digest();

/** What can be got wrong. */
interface Wrong {
  type?: string;
  challenge?: string;
  origin?: string;
  rpId?: string;
  flags?: number;
  counter?: number;
  tokenBinding?: unknown;
  signature?: boolean;
  format?: string;
  statement?: "self" | "selfWrong" | "x5c";
  trailing?: boolean;
  id?: string;
  rawId?: string;
  credentialType?: string;
  transports?: unknown;
  userHandle?: unknown;
}

function authData(
  key: Key,
  flags: number,
  counter: number,
  rpId: string,
  attested: boolean,
  trailing = false,
) {
  const count = Buffer.alloc(4);
  count.writeUInt32BE(counter);
  const parts = [sha256(rpId), Buffer.from([flags]), count];
  if (attested) {
    const length = Buffer.alloc(2);
    length.writeUInt16BE(key.id.length);
    parts.push(Buffer.alloc(16), length, key.id, key.cose);
  }
  if (trailing) parts.push(Buffer.from([0]));
  return Buffer.concat(parts);
}

function clientData(type: string, challenge: string, wrong: Wrong) {
  return Buffer.from(
    JSON.stringify({
      type: wrong.type ?? type,
      challenge: wrong.challenge ?? challenge,
      origin: wrong.origin ?? ORIGIN,
      crossOrigin: false,
      ...(wrong.tokenBinding === undefined
        ? {}
        : { tokenBinding: wrong.tokenBinding }),
    }),
  );
}

function attestation(key: Key, challenge: string, wrong: Wrong = {}) {
  const client = clientData("webauthn.create", challenge, wrong);
  // UP, UV, attested data.
  const data = authData(
    key,
    wrong.flags ?? 0x45,
    wrong.counter ?? 0,
    wrong.rpId ?? RP_ID,
    true,
    wrong.trailing,
  );
  const statement = new Map<string, Cbor>();
  let format = wrong.format ?? "none";
  if (wrong.statement) {
    format = "packed";
    const signature = signed(key, Buffer.concat([data, sha256(client)]));
    if (wrong.statement === "selfWrong") signature[signature.length - 1]! ^= 1;
    statement.set("alg", key.alg).set("sig", signature);
    if (wrong.statement === "x5c")
      statement.set("x5c", [Buffer.from([0x30, 0])]);
  }
  const id = wrong.id ?? key.id.toString("base64url");
  return {
    id,
    rawId: wrong.rawId ?? id,
    type: wrong.credentialType ?? "public-key",
    response: {
      clientDataJSON: client.toString("base64url"),
      attestationObject: cbor(
        new Map<string, Cbor>()
          .set("fmt", format)
          .set("attStmt", statement)
          .set("authData", data),
      ).toString("base64url"),
      transports:
        wrong.transports === undefined
          ? ["internal", "hybrid"]
          : wrong.transports,
    },
    clientExtensionResults: {},
  };
}

function assertion(key: Key, challenge: string, wrong: Wrong = {}) {
  const client = clientData("webauthn.get", challenge, wrong);
  const data = authData(
    key,
    wrong.flags ?? 0x05,
    wrong.counter ?? key.counter,
    wrong.rpId ?? RP_ID,
    false,
    wrong.trailing,
  );
  const signature = signed(key, Buffer.concat([data, sha256(client)]));
  if (wrong.signature) signature[signature.length - 1]! ^= 1;
  const id = wrong.id ?? key.id.toString("base64url");
  return {
    id,
    rawId: wrong.rawId ?? id,
    type: wrong.credentialType ?? "public-key",
    response: {
      clientDataJSON: client.toString("base64url"),
      authenticatorData: data.toString("base64url"),
      signature: signature.toString("base64url"),
      ...(wrong.userHandle === undefined
        ? {}
        : { userHandle: wrong.userHandle }),
    },
    clientExtensionResults: {},
  };
}

/* ── Ceremonies against either server ─────────────────────────────────────── */

async function options(
  server: string,
  kind: "register" | "authenticate",
  sent: Sent = {},
) {
  const got = await send(server, `/passkey/generate-${kind}-options`, sent);
  expect(got.status, got.text).toBe(200);
  return got;
}

async function register(
  begin: string,
  end: string,
  cookie: string,
  key: Key,
  wrong: Wrong = {},
  body: Record<string, unknown> = {},
) {
  const started = await options(begin, "register", { cookie });
  return send(end, "/passkey/verify-registration", {
    cookie: started.cookie,
    body: {
      response: attestation(key, started.json.challenge, wrong),
      ...body,
    },
  });
}

async function signIn(begin: string, end: string, key: Key, wrong: Wrong = {}) {
  const started = await options(begin, "authenticate");
  return send(end, "/passkey/verify-authentication", {
    cookie: started.cookie,
    body: { response: assertion(key, started.json.challenge, wrong) },
  });
}

const rows = (userId: string) =>
  sql<Record<string, unknown>>(
    'select * from passkey where "userId" = $1 order by "createdAt", id',
    [userId],
  );

/** Ids of passkeys, challenges and keys differ from one run to the other. */
const masked = (got: Got) => {
  const of = shape(got);
  return {
    ...of,
    setCookies: of.setCookies.map((line) =>
      line.replace(/(better-auth-passkey=)[^;]+/, "$1<value>"),
    ),
    body: of.body
      .replace(/"ipAddress":"[^"]+"/g, '"ipAddress":"<ip>"')
      .replace(/"handle":"([a-z]+)(_\d+)?"/g, '"handle":"$1"')
      .replace(/"(challenge|publicKey|credentialID)":"[^"]+"/g, '"$1":"<$1>"')
      .replace(/"user":\{"id":"[A-Za-z0-9_-]{43}"/g, '"user":{"id":"<handle>"')
      .replace(
        /"(excludeCredentials|allowCredentials)":\[\{"id":"[^"]+"/g,
        '"$1":[{"id":"<id>"',
      )
      .replace(/[a-z-]+-[a-z0-9]+-\d+@example\.test/g, "<email>"),
    headers: of.headers,
  };
};

/** The same request of both, each with its own member or challenge: the answers are one. */
async function same(of: (server: string) => Promise<Got>, status?: number) {
  const [node, rust] = [await of(NODE), await of(RUST)];
  expect(masked(rust)).toEqual(masked(node));
  if (status !== undefined) expect(node.status, node.text).toBe(status);
  return { node, rust };
}

/** A member whose session was made `minutes` ago, with the copy in the cookie left out so that the row is read. */
async function aged(minutes: number) {
  const who = await member("aged");
  await sql(
    `update session set "createdAt" = "createdAt" - make_interval(mins => $2) where token = $1`,
    [who.token, minutes],
  );
  return {
    ...who,
    cookie: who.cookie.replace(
      /(better-auth\.session_data[^=]*=[^;]*;? ?)/g,
      "",
    ),
  };
}

describeRust("passkeys", () => {
  beforeAll(async () => {
    expect((await send(RUST, "/passkey/list-user-passkeys")).status).toBe(401);
  });

  it("says what to sign in with as Node does, and keeps the challenge the same way", async () => {
    const { node, rust } = await same(
      (server) => options(server, "authenticate"),
      200,
    );
    const kept = async (got: Got) => {
      const token = decodeURIComponent(
        /better-auth-passkey=([^;]+)/.exec(got.cookie)![1]!,
      ).split(".")[0]!;
      const [row] = await sql<{
        id: string;
        value: string;
        expiresAt: Date;
        createdAt: Date;
      }>("select * from verification where identifier = $1", [token]);
      expect(
        Math.round(
          (row!.expiresAt.getTime() - row!.createdAt.getTime()) / 1000,
        ),
      ).toBe(300);
      return [
        token.length,
        row!.id.length,
        row!.value.replace(got.json.challenge, "<challenge>"),
      ];
    };
    expect(await kept(rust)).toEqual(await kept(node));
  });

  it("refuses options for registration as Node does", async () => {
    await same((server) => send(server, "/passkey/generate-register-options"));
    const who = await member("options");
    for (const query of [
      "",
      "?name=Laptop&authenticatorAttachment=platform&context=c",
      "?authenticatorAttachment=cross-platform&name=",
      "?authenticatorAttachment=other",
      "?authenticatorAttachment=",
      "?name=a&name=b",
      "?context=a&context=b&authenticatorAttachment=x",
      "?unknown=1",
    ]) {
      const { node, rust } = await same((server) =>
        send(server, `/passkey/generate-register-options${query}`, {
          cookie: who.cookie,
        }),
      );
      if (node.status === 200)
        expect(Object.keys(rust.json)).toEqual(Object.keys(node.json));
    }
    const old = await aged(11);
    await same(
      (server) =>
        send(server, "/passkey/generate-register-options", {
          cookie: old.cookie,
        }),
      403,
    );
    const recent = await aged(9);
    await same(
      (server) =>
        send(server, "/passkey/generate-register-options", {
          cookie: recent.cookie,
        }),
      200,
    );
  });

  it.each([-7, -8, -257, -37, -35] as const)(
    "registers and signs in with alg %i, across the two",
    async (alg) => {
      for (const [first, second] of [SERVERS, [RUST, NODE]] as const) {
        const who = await member("cross");
        const key = makeKey(alg);
        const made = await register(first, second, who.cookie, key);
        // -35 is verified by neither: ES384 is not among the library's algorithms.
        if (alg === -35) {
          expect(made.status, made.text).toBe(400);
          continue;
        }
        expect(made.status, made.text).toBe(200);
        for (const [begin, end] of [
          SERVERS,
          [RUST, NODE],
          [NODE, NODE],
          [RUST, RUST],
        ] as const) {
          key.counter += 1;
          const got = await signIn(begin, end, key);
          expect(got.status, `${alg} ${begin} ${end} ${got.text}`).toBe(200);
          expect(got.json.user.id).toBe(who.id);
          const session = await send(
            end === NODE ? RUST : NODE,
            "/get-session",
            { cookie: got.cookie },
          );
          expect(session.json?.user?.id).toBe(who.id);
        }
        expect((await rows(who.id))[0]!.counter).toBe(key.counter);
      }
    },
  );

  it("writes the same row and answers the same", async () => {
    const made = new Map<string, Record<string, unknown>>();
    const { node, rust } = await same(async (server) => {
      const who = await member("row");
      const got = await register(
        server,
        server,
        who.cookie,
        makeKey(),
        {},
        { name: "  My key  " },
      );
      made.set(server, (await rows(who.id))[0]!);
      return got;
    }, 200);
    expect(Object.keys(rust.json)).toEqual(Object.keys(node.json));
    const plainRow = (row: Record<string, unknown>) => ({
      ...row,
      id: String(row.id).length,
      userId: 0,
      createdAt: 0,
      publicKey: String(row.publicKey).length,
      credentialID: String(row.credentialID).length,
    });
    expect(plainRow(made.get(RUST)!)).toEqual(plainRow(made.get(NODE)!));

    for (const transports of [null, [], ["usb"], "usb", [1, null]]) {
      await same(async (server) => {
        const who = await member("transports");
        const got = await register(
          server,
          server,
          who.cookie,
          makeKey(),
          { transports },
          { name: "" },
        );
        if (got.status === 200) made.set(server, (await rows(who.id))[0]!);
        return got;
      });
      expect(made.get(RUST)!.transports).toBe(made.get(NODE)!.transports);
    }
    await same(async (server) => {
      const who = await member("session");
      return register(
        server,
        server,
        who.cookie,
        makeKey(),
        {},
        { createSession: true },
      );
    }, 200);
  });

  it("stores what either server can exclude and allow", async () => {
    const who = await member("lists");
    const key = makeKey();
    expect((await register(RUST, RUST, who.cookie, key)).status).toBe(200);
    expect(
      (await register(NODE, NODE, who.cookie, makeKey(-8), { transports: [] }))
        .status,
    ).toBe(200);
    for (const path of [
      "generate-register-options",
      "generate-authenticate-options",
      "list-user-passkeys",
    ]) {
      const [node, rust] = [
        await send(NODE, `/passkey/${path}`, { cookie: who.cookie }),
        await send(RUST, `/passkey/${path}`, { cookie: who.cookie }),
      ];
      expect(rust.status, rust.text).toBe(node.status);
      const plainBody = (got: Got) =>
        got.text
          .replace(/"(challenge)":"[^"]+"/g, "")
          .replace(/"user":\{"id":"[^"]+"/g, "");
      expect(plainBody(rust)).toBe(plainBody(node));
      expect(rust.headers).toEqual(node.headers);
      expect(rust.setCookies.map((c) => c.split("=")[0])).toEqual(
        node.setCookies.map((c) => c.split("=")[0]),
      );
    }
  });

  const wrongRegistrations: [string, Wrong][] = [
    ["another origin", { origin: "https://evil.test" }],
    ["another trusted origin", { origin: "https://rmhstudios.com" }],
    ["another rp", { rpId: "evil.test" }],
    ["another challenge", { challenge: "AAAA" }],
    ["the type of a sign-in", { type: "webauthn.get" }],
    ["nobody present", { flags: 0x44 }],
    ["nobody verified", { flags: 0x41 }],
    ["backed up but single device", { flags: 0x55 }],
    ["backed up", { flags: 0x5d }],
    ["no key", { flags: 0x05 }],
    ["bytes left over", { trailing: true }],
    ["an unknown format", { format: "made-up" }],
    ["an empty apple statement", { format: "apple" }],
    ["an empty u2f statement", { format: "fido-u2f" }],
    ["an empty packed statement", { format: "packed" }],
    ["a statement by the key itself", { statement: "self" }],
    ["a broken statement by the key itself", { statement: "selfWrong" }],
    ["a broken certificate chain", { statement: "x5c" }],
    ["id that is not rawId", { rawId: "AAAA" }],
    ["another credential type", { credentialType: "other" }],
    ["a token binding of its own", { tokenBinding: { status: "other" } }],
    [
      "a token binding that is allowed",
      { tokenBinding: { status: "supported" } },
    ],
  ];

  it.each(wrongRegistrations)(
    "takes or refuses a registration with %s as Node does",
    async (_name, wrong) => {
      const kept: number[] = [];
      await same(async (server) => {
        const who = await member("wrong");
        const got = await register(
          server,
          server,
          who.cookie,
          makeKey(),
          wrong,
        );
        kept.push((await rows(who.id)).length);
        return got;
      });
      expect(kept[1]).toBe(kept[0]);
    },
  );

  it("refuses a registration without its challenge, a second use, and another member", async () => {
    const who = await member("challenge");
    const other = await member("other");
    const body = { response: attestation(makeKey(), "AAAA") };
    await same(
      (server) => send(server, "/passkey/verify-registration", { body }),
      401,
    );
    await same(
      (server) =>
        send(server, "/passkey/verify-registration", {
          cookie: who.cookie,
          body,
        }),
      400,
    );
    await same((server) =>
      send(server, "/passkey/verify-registration", {
        cookie: `${who.cookie}; better-auth.better-auth-passkey=x.${"A".repeat(43)}%3D`,
        body,
      }),
    );
    // A challenge to sign in with, used to register.
    await same(async (server) => {
      const started = await options(server, "authenticate", {
        cookie: who.cookie,
      });
      return send(server, "/passkey/verify-registration", {
        cookie: started.cookie,
        body,
      });
    }, 400);
    await same(async (server) => {
      const started = await options(server, "register", { cookie: who.cookie });
      const theirs = started.cookie.match(
        /better-auth\.better-auth-passkey=[^;]+/,
      )![0];
      return send(server, "/passkey/verify-registration", {
        cookie: `${other.cookie}; ${theirs}`,
        body,
      });
    }, 401);
    for (const server of SERVERS) {
      const started = await options(server, "register", { cookie: who.cookie });
      const sent = {
        cookie: started.cookie,
        body: { response: attestation(makeKey(), started.json.challenge) },
      };
      const twice = await Promise.all(
        [NODE, RUST].map((at) =>
          send(at, "/passkey/verify-registration", sent),
        ),
      );
      expect(twice.map((got) => got.status).sort()).toEqual([200, 400]);
      await same((at) => send(at, "/passkey/verify-registration", sent), 400);
    }
    const old = await aged(11);
    await same(
      (server) =>
        send(server, "/passkey/verify-registration", {
          cookie: old.cookie,
          body,
        }),
      403,
    );
  });

  it("checks the body and the origin of the page as Node does", async () => {
    const who = await member("body");
    const bodies = [
      "[]",
      "null",
      '"x"',
      "{}",
      '{"name":1,"createSession":"y"}',
      '{"response":1}',
      '{"response":[]}',
      '{"response":null}',
      '{"response":{}}',
      '{"response":{"response":{"clientDataJSON":"!!!"}}}',
      '{"id":1}',
      '{"id":""}',
      '{"id":"none","name":" "}',
      '{"id":"none","name":1}',
      '{"id":"none","name":"x"}',
      '{"id":"none","name":"x","oauth_query":"a=1&sig=x"}',
      '{"response":{},"oauth_query":"a=1"}',
    ];
    for (const path of [
      "verify-registration",
      "verify-authentication",
      "delete-passkey",
      "update-passkey",
    ]) {
      for (const body of bodies) {
        await same((server) =>
          send(server, `/passkey/${path}`, { cookie: who.cookie, body }),
        );
        await same((server) => send(server, `/passkey/${path}`, { body }));
      }
      for (const origin of ["https://evil.test", "null", false] as const) {
        await same(
          (server) =>
            send(server, `/passkey/${path}`, {
              cookie: who.cookie,
              body: {},
              origin,
            }),
          403,
        );
      }
    }
  });

  const wrongSignIns: [string, Wrong][] = [
    ["another origin", { origin: "https://evil.test" }],
    ["another trusted origin", { origin: "https://www.rmhstudios.com" }],
    ["another rp", { rpId: "evil.test" }],
    ["another challenge", { challenge: "AAAA" }],
    ["the type of a registration", { type: "webauthn.create" }],
    ["nobody present", { flags: 0x04 }],
    ["nobody verified", { flags: 0x01 }],
    ["backed up but single device", { flags: 0x11 }],
    ["a signature that does not hold", { signature: true }],
    ["bytes left over", { trailing: true }],
    ["an unknown passkey", { id: "AAAA" }],
    ["id that is not rawId", { rawId: "AAAA" }],
    ["another credential type", { credentialType: "other" }],
    ["a counter that did not go up", { counter: 5 }],
    ["a counter that went back to none", { counter: 0 }],
    ["a user handle that is no text", { userHandle: 7 }],
    ["a user handle", { userHandle: "abc" }],
    ["a token binding", { tokenBinding: { status: "notSupported" } }],
    [
      "a token binding of registration",
      { tokenBinding: { status: "not-supported" } },
    ],
  ];

  it.each(wrongSignIns)(
    "takes or refuses a sign-in with %s as Node does",
    async (_name, wrong) => {
      await same(async (server) => {
        const who = await member("signin");
        const key = makeKey();
        expect((await register(NODE, NODE, who.cookie, key)).status).toBe(200);
        key.counter = 5;
        expect((await signIn(NODE, NODE, key)).status).toBe(200);
        key.counter = 6;
        return signIn(server, server, key, wrong);
      });
    },
  );

  it("signs in once with one challenge, and counts not at all for a key that does not", async () => {
    const who = await member("once");
    const key = makeKey();
    expect((await register(RUST, RUST, who.cookie, key)).status).toBe(200);
    for (const server of SERVERS) {
      const started = await options(server, "authenticate");
      const sent = {
        cookie: started.cookie,
        body: { response: assertion(key, started.json.challenge) },
      };
      const twice = await Promise.all(
        [NODE, RUST].map((at) =>
          send(at, "/passkey/verify-authentication", sent),
        ),
      );
      expect(twice.map((got) => got.status).sort()).toEqual([200, 400]);
      await same((at) => send(at, "/passkey/verify-authentication", sent), 400);
    }
    await sql(
      "update verification set \"expiresAt\" = now() - interval '1 day' where value like $1",
      ["%AUTH-NONE%"],
    );
    for (const server of SERVERS) {
      const started = await options(server, "authenticate");
      await sql(
        `update verification set "expiresAt" = "expiresAt" - interval '1 day' where value like $1`,
        [`%${started.json.challenge}%`],
      );
      await same(
        (at) =>
          send(at, "/passkey/verify-authentication", {
            cookie: started.cookie,
            body: { response: assertion(key, started.json.challenge) },
          }),
        400,
      );
    }
  });

  it("renames and removes a passkey of one’s own alone", async () => {
    const who = await member("own");
    const other = await member("theirs");
    const of = async (server: string, cookie: string) => {
      const made = await register(NODE, NODE, cookie, makeKey());
      expect(made.status, made.text).toBe(200);
      return made.json.id as string;
    };
    for (const path of ["update-passkey", "delete-passkey"]) {
      const theirs = await of(NODE, other.cookie);
      await same((server) =>
        send(server, `/passkey/${path}`, {
          cookie: who.cookie,
          body: { id: theirs, name: "mine now" },
        }),
      );
      expect(
        (await rows(other.id)).some(
          (row) => row.id === theirs && row.name !== "mine now",
        ),
      ).toBe(true);
      const mine = new Map([
        [NODE, await of(NODE, who.cookie)],
        [RUST, await of(RUST, who.cookie)],
      ]);
      await same(
        (server) =>
          send(server, `/passkey/${path}`, {
            cookie: who.cookie,
            body: { id: mine.get(server), name: "  New  " },
          }),
        200,
      );
      const left = await rows(who.id);
      for (const id of mine.values()) {
        const row = left.find((row) => row.id === id);
        if (path === "update-passkey") expect(row!.name).toBe("New");
        else expect(row).toBeUndefined();
      }
    }
  });

  it("records and tells of what was done as Node does", async () => {
    const done = [];
    for (const server of SERVERS) {
      const who = await member("log");
      const key = makeKey();
      const made = await register(server, server, who.cookie, key);
      // A scheduled deletion is called off by signing in.
      await sql(
        `update "user" set "deletionScheduledAt" = now() + interval '7 days' where id = $1`,
        [who.id],
      );
      key.counter = 1;
      expect((await signIn(server, server, key)).status).toBe(200);
      await send(server, "/passkey/delete-passkey", {
        cookie: who.cookie,
        body: { id: made.json.id },
      });
      const kinds = async () =>
        (
          await sql<{ kind: string }>(
            'select kind from security_event where "userId" = $1',
            [who.id],
          )
        )
          .map((row) => row.kind)
          .sort();
      await expect
        .poll(kinds)
        .toEqual(expect.arrayContaining(["passkey_added", "passkey_removed"]));
      await expect
        .poll(async () => (await kinds()).includes("deletion_cancelled"))
        .toBe(true);
      await new Promise((resolve) => setTimeout(resolve, 1000));
      const notices = await sql(
        `select type, "entityType", preview, link from notification where "userId" = $1 order by preview`,
        [who.id],
      );
      const mails = await sql<{ dedupeKey: string }>(
        'select "dedupeKey" from email_delivery where "userId" = $1 order by 1',
        [who.id],
      );
      const [user] = await sql(
        'select "deletionScheduledAt" from "user" where id = $1',
        [who.id],
      );
      done.push({
        kinds: await kinds(),
        notices: JSON.parse(
          JSON.stringify(notices).replace(
            /revoke=[A-Za-z0-9]+/g,
            "revoke=<id>",
          ),
        ),
        mails: mails.map((row) =>
          row.dedupeKey.replace(/[A-Za-z0-9]{32}|\d{6,}/g, "<n>"),
        ),
        user,
      });
    }
    expect(done[1]).toEqual(done[0]);
  });

  it("limits as Node does", async () => {
    const counts = [];
    for (const server of SERVERS) {
      const ip = `10.99.${Math.floor(Math.random() * 250)}.${Math.floor(Math.random() * 250)}`;
      let at = 0;
      let got: Got;
      do {
        got = await send(server, "/passkey/list-user-passkeys", { ip });
        at += 1;
      } while (got.status !== 429 && at < 250);
      counts.push([at, got.text, Object.keys(got.headers).sort()]);
    }
    expect(counts[1]).toEqual(counts[0]);
  });
});
