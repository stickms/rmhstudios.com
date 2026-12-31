import { createHash } from "node:crypto";
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const at = ({ ids }: World, name: string) => `${ids.member}-token-${name}`;
/** The plain token of a seeded row: 64 characters. */
const plain = (world: World, name: string) =>
  createHash("sha256").update(at(world, name)).digest("hex");

async function put(world: World) {
  const { db, ids } = world;
  await db.query(`delete from rmhcode_token where "userId" = any($1)`, [
    Object.values(ids),
  ]);
  const row = (name: string, userId: string, n: number, more: object = {}) => ({
    id: at(world, name),
    userId,
    token: createHash("sha256").update(plain(world, name)).digest("hex"),
    name: `n "${name}" é`,
    createdAt: `2026-01-0${n}T12:00:00.000`,
    expiresAt: "2099-01-01T00:00:00.000",
    ...more,
  });
  await insert(db, "rmhcode_token", [
    row("one", ids.member, 1, { lastUsedAt: "2026-01-02T00:00:00.000" }),
    row("two", ids.member, 2, { name: null }),
    row("over", ids.member, 3, { expiresAt: "2026-01-01T00:00:00.000" }),
    row("revoked", ids.member, 4, { revokedAt: "2026-01-05T00:00:00.000" }),
    row("theirs", ids.other, 1),
    row("banned", ids.banned, 1),
  ]);
}

const rows = ({ ids }: World) => [
  {
    text: `select "userId", name, length(token) as length, "revokedAt" is null as live, "lastUsedAt" is null as unused, round(extract(epoch from "expiresAt" - "createdAt") / 86400) as days from rmhcode_token where "userId" = any($1) order by "userId", "createdAt", name`,
    values: [Object.values(ids)],
  },
];

const write = (
  path: string,
  bodies: Case["bodies"],
  more: Partial<Case> = {},
): Case => ({
  endpoint: `POST /api/rmhcode/auth/${path}`,
  paths: [`/api/rmhcode/auth/${path}`],
  before: put,
  bodies,
  rows,
  ...more,
});

const callbacks = [
  "http://127.0.0.1:5000/cb",
  "http://localhost:1/?a=b#",
  "http://[::1]:65535",
  "http://127.1:8080",
  "HTTP://LOCALHOST:8080",
  "http://127.0.0.1",
  "http://127.0.0.1:80",
  "https://127.0.0.1:5000",
  "javascript://localhost:1/%0aalert(1)",
  "http://evil.example:5000",
  "http://127.0.0.1.evil.example:5000",
  "http://a:b@127.0.0.1:5000",
  "http://:@127.0.0.1:5000",
  "http://127.0.0.1:5000/#x",
  "127.0.0.1:5000",
  "",
];

export const rmhcode: Domain = {
  name: "rmhcode",
  cases: [
    {
      endpoint: "GET /api/rmhcode/auth/list",
      paths: ["/api/rmhcode/auth/list"],
      before: put,
    },
    // The token is made of chance, the row's id too, and it ends thirty days from the moment.
    write(
      "generate",
      [
        { name: 'a "b" é' },
        {},
        { name: "" },
        { name: "x".repeat(100) },
        { name: "x".repeat(101) },
        { name: null },
        { name: 1 },
      ],
      { unstable: ["id", "token", "expiresAt"] },
    ),
    write(
      "initiate",
      [
        ...callbacks.map((callback) => ({ sessionId: "s", callback })),
        { sessionId: "", callback: callbacks[0] },
        { sessionId: "s".repeat(101), callback: callbacks[0] },
        { callback: callbacks[0] },
        { sessionId: "s" },
        { sessionId: 1, callback: 1 },
        { sessionId: "s", callback: `http://127.0.0.1:1/${"a".repeat(2048)}` },
        {},
      ],
      { unstable: ["token"] },
    ),
    write("revoke", (world) => [
      { tokenId: at(world, "one") },
      { tokenId: at(world, "theirs") },
      { tokenId: at(world, "revoked") },
      { tokenId: "nothing" },
      { tokenId: "" },
      { tokenId: 1 },
      {},
    ]),
    write("validate", (world) => [
      ...["one", "over", "revoked", "theirs", "banned", "never"].map(
        (name) => ({ token: plain(world, name) }),
      ),
      { token: "short" },
      { token: 1 },
      {},
      { token: "a".repeat(5000) },
    ]),
  ],
};
