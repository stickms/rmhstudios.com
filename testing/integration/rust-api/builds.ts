import { createHash } from "node:crypto";
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const id = ({ ids }: World, name: string | number) => `${ids.member}-${name}`;

/** Tokens of the command line: a member's, an admin's, one that was taken back, one that ended, a banned member's. */
const tokens = [
  "member",
  "admin",
  "revoked",
  "ended",
  "banned",
  "unknown",
] as const;
const commandLines: Pick<Case, "headers" | "before" | "rows"> = {
  headers: (world) =>
    ["", ...tokens.map((name) => id(world, name))].map((token) => ({
      "X-RMHCode-Token": token,
    })),
  before: async ({ db, ids }) => {
    await db.query(
      `update rmhcode_token set "lastUsedAt" = '2020-01-01' where id like $1 || '%'`,
      [ids.member],
    );
  },
  rows: ({ ids }) => [
    {
      text: `select id, "lastUsedAt" from rmhcode_token where id like $1 || '%' order by id`,
      values: [ids.member],
    },
  ],
};

export const builds: Domain = {
  name: "builds",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin, banned } = ids;
    const at = (name: string | number) => id(world, name);
    const minute = (n: number) =>
      new Date(Date.UTC(2026, 0, 1, 0, n)).toISOString();
    await insert(
      db,
      "build_category",
      ["Tools", 'Gämes "&"', "Empty"].map((name, n) => ({
        id: at(`cat${n}`),
        name: `${name} ${member}`.slice(0, 50),
        slug: `${n}-${member}`,
        description: n ? null : "What <b>helps</b>",
        iconName: n === 1 ? null : "Wrench",
        color: n === 2 ? null : "#123456",
        position: 3 - n,
      })),
    );
    const build = (name: string | number, more: Record<string, unknown>) => ({
      id: at(`b-${name}`),
      userId: other,
      slug: `slug-${at(name)}`.toLowerCase(),
      title: `Build ${name} ${member}`,
      description: 'It does "things" 👍 100%',
      readme: `# Read me ${name}`,
      repoUrl: `https://github.com/x/${name}`,
      demoUrl: `https://demo.example/${name}`,
      createdAt: minute(1),
      updatedAt: minute(2),
      ...more,
    });
    await insert(db, "user_build", [
      build("plain", {
        categoryId: at("cat0"),
        technologies: ["rust", "wasm"],
        likeCount: 3,
        viewCount: 100,
        commentCount: 2,
        publishedAt: new Date(Date.now() - 3 * 86_400_000).toISOString(),
        thumbnailUrl: "/t.png",
        thumbnailAlt: "A pictüre",
        gameId: "rmhbox",
      }),
      build("paid", {
        price: 50,
        featured: true,
        likeCount: 3,
        technologies: ["rust"],
        categoryId: at("cat1"),
      }),
      build("bought", { price: 50, technologies: "rust" }),
      build("free", { price: 0, technologies: { rust: 1 }, featured: true }),
      build("mine-paid", { price: 5, userId: member }),
      build("unlisted", { visibility: "UNLISTED", categoryId: at("cat0") }),
      build("private", { visibility: "PRIVATE", categoryId: at("cat0") }),
      build("my-private", { visibility: "PRIVATE", userId: member, price: 5 }),
      build("my-unlisted", { visibility: "UNLISTED", userId: member }),
      build("curated", { isCurated: true, technologies: ["rust", 5, null] }),
      build("percent", {
        title: `a%b_c\\d ${member}`,
        description: "RUST in capitals",
        technologies: ["Rust"],
        repoUrl: null,
        readme: null,
      }),
      build("by-banned", { userId: banned, categoryId: at("cat1") }),
      // Its id is another's slug: an id comes first.
      build("twin", { slug: at("b-plain"), userId: admin }),
    ]);
    await insert(
      db,
      "user_build",
      Array.from({ length: 55 }, (_, n) =>
        build(`many${n}`, {
          userId: admin,
          likeCount: n % 4,
          viewCount: n % 7,
          commentCount: n % 3,
          createdAt: minute(10 + Math.floor(n / 5)),
          publishedAt: n % 2 ? minute(100 + n) : null,
        }),
      ),
    );
    await insert(
      db,
      "build_tag",
      ["zeta", "alpha", "müde"].map((name) => ({
        id: at(`tag-${name}`),
        buildId: at("b-plain"),
        name,
      })),
    );
    await insert(
      db,
      "build_screenshot",
      [2, 1, 1].map((position, n) => ({
        id: at(`shot${n}`),
        buildId: at("b-plain"),
        url: `/shot${n}.png`,
        width: 800 + n,
        height: 600,
        description: `Shöt ${n}`,
        position,
      })),
    );
    const today = Date.UTC(
      new Date().getUTCFullYear(),
      new Date().getUTCMonth(),
      new Date().getUTCDate(),
    );
    // Noon of the day so many days ago.
    const ago = (days: number, hours = 12) =>
      new Date(today - days * 86_400_000 + hours * 3_600_000).toISOString();
    await insert(
      db,
      "build_version",
      [
        ...["1.10", "1.9", "1.9a", "1.9A", "1-9", "2.0", "v1"].map(
          (version, n) => [version, ago(n < 5 ? 2 : n)] as const,
        ),
        ...Array.from(
          { length: 18 },
          (_, n) => [`0.${n}`, ago(5 + n * 2)] as const,
        ),
      ].map(([version, createdAt], n) => ({
        id: at(`version${n}`),
        buildId: at("b-plain"),
        version,
        changelog: n % 2 ? null : "What **changed**",
        commitHash: n % 3 ? null : "abcdef1",
        createdAt,
      })),
    );
    await insert(db, "build_like", [
      ...[member, admin, banned].map((userId, n) => ({
        id: at(`like${n}`),
        buildId: at("b-plain"),
        userId,
        createdAt: ago(n),
      })),
      {
        id: at("like-paid"),
        buildId: at("b-paid"),
        userId: member,
        createdAt: ago(1),
      },
    ]);
    await insert(
      db,
      "build_unlock",
      [
        ["b-bought", member, ago(2), 50],
        ["b-paid", banned, ago(8), 45],
        ["b-paid", ids.other, ago(1), 50],
        ["b-paid", admin, ago(1), 50],
      ].map(([build, userId, createdAt, pricePaid], n) => ({
        id: at(`unlock${n}`),
        buildId: at(build as string),
        userId,
        createdAt,
        pricePaid,
      })),
    );
    await insert(
      db,
      "build_view",
      [
        0,
        0,
        1,
        1,
        2,
        2,
        3,
        6,
        6.9,
        7,
        8,
        13,
        14,
        29,
        30,
        45,
        59,
        60,
        89,
        90,
        179,
        180,
        -1,
      ].flatMap((days, n) =>
        ["b-plain", "b-curated"].map((build) => ({
          id: at(`view-${build}${n}`),
          buildId: at(build),
          ipHash: at(n),
          createdAt: ago(Math.ceil(days), days % 1 ? 23.99 : 0),
        })),
      ),
    );
    await insert(
      db,
      "build_comment",
      [0, 1, 1, 5, 9, 40].flatMap((days, n) =>
        ["b-plain", "b-curated"].map((build) => ({
          id: at(`comment-${build}${n}`),
          buildId: at(build),
          userId: member,
          content: "Nice",
          createdAt: ago(days),
          updatedAt: ago(days),
          deletedAt: n === 3 ? ago(0) : null,
        })),
      ),
    );
    const digest = (name: string) =>
      createHash("sha256").update(at(name)).digest("hex");
    const token = (
      name: string,
      userId: string,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(`token-${name}`),
      userId,
      token: digest(name),
      expiresAt: "2099-01-01",
      ...more,
    });
    await insert(db, "rmhcode_token", [
      token("member", member),
      token("admin", admin),
      token("revoked", member, { revokedAt: "2026-01-01" }),
      token("ended", member, { expiresAt: "2026-01-01" }),
      token("banned", banned),
    ]);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/user-builds/categories",
      paths: ({ ids }) => [`/api/user-builds/categories?v=${ids.member}`],
    },
    {
      endpoint: "GET /api/user-builds",
      paths: (world) => {
        const at = (name: string) => id(world, name);
        const mine = `search=${world.ids.member}`;
        return [
          "",
          `${mine}&limit=50`,
          `${mine}&limit=7&sort=popular`,
          `${mine}&limit=7&sort=popular&cursor=${at("b-many7")}`,
          `${mine}&limit=7&sort=views&cursor=${at("b-many8")}`,
          `${mine}&limit=7&sort=recent&cursor=${at("b-many22")}`,
          `${mine}&limit=7&sort=x&cursor=gone`,
          `${mine}&sort=&cursor=&limit=2`,
          `${mine}&limit=0`,
          `${mine}&limit=x`,
          `${mine}&limit=500&sort=best&cursor=1780000000000.0`,
          // A list ranked at a moment that is given goes on as it was.
          `${mine}&limit=9&sort=best&cursor=1780000000000.5`,
          `${mine}&limit=9&sort=best&cursor=1780000000000.62`,
          `${mine}&limit=9&sort=best&cursor=1780000000000.999`,
          `category=${at("cat0")}`,
          `category=${at("cat0")}&category=${at("cat1")}`,
          `category=&${mine}&limit=1`,
          `technology=rust&${mine}`,
          `technology=rust&sort=best&${mine}`,
          `technology=%22]&${mine}`,
          "search=a%25b_c%5Cd",
          "search=nothing-at-all",
          "search=%00",
          `curated=true&${mine}`,
          `curated=1&${mine}&limit=1`,
          ...[world.ids.member, world.ids.other, world.ids.banned, "none"].map(
            (user) => `userId=${user}&limit=50`,
          ),
          `userId=&${mine}&limit=1`,
        ].map((query) => `/api/user-builds?${query}`);
      },
    },
    {
      endpoint: "GET /api/user-builds",
      paths: (world) =>
        ["best", "popular"].map(
          (sort) =>
            `/api/user-builds?userId=${world.ids.member}&limit=2&sort=${sort}`,
        ),
      ...commandLines,
      // The moment that the first page was ranked at.
      unstable: ["nextCursor"],
    },
    {
      endpoint: "GET /api/user-builds",
      paths: ({ ids }) => [
        `/api/user-builds?search=${ids.member}&limit=5&sort=best`,
        `/api/user-builds?search=${ids.member}&limit=500&sort=best`,
        `/api/user-builds?search=${ids.member}&limit=5&sort=best&cursor=x`,
        `/api/user-builds?search=${ids.member}&limit=5&sort=best&cursor=999999999999999.5`,
      ],
      // The moment that the first page was ranked at.
      unstable: ["nextCursor"],
    },
    {
      endpoint: "GET /api/user-builds/$id",
      paths: (world) =>
        [
          "b-plain",
          "b-paid",
          "b-bought",
          "b-free",
          "b-mine-paid",
          "b-unlisted",
          "b-private",
          "b-my-private",
          "b-my-unlisted",
          "b-curated",
          "b-percent",
          "b-twin",
        ]
          .map((name) => id(world, name))
          .concat(
            `slug-${id(world, "plain")}`.toLowerCase(),
            `slug-${id(world, "private")}`.toLowerCase(),
            "none",
            "%00",
          )
          .map((name) => `/api/user-builds/${name}`),
    },
    {
      endpoint: "GET /api/user-builds/$id/insights",
      paths: (world) => [
        ...["", "?range=7", "?range=30", "?range=90", "?range=7&range=90"].map(
          (range) =>
            `/api/user-builds/${id(world, "b-plain")}/insights${range}`,
        ),
        ...["?range=8", "?range=", "?range=07"].map(
          (range) =>
            `/api/user-builds/${id(world, "b-plain")}/insights${range}`,
        ),
        `/api/user-builds/slug-${id(world, "plain").toLowerCase()}/insights`,
        ...["paid", "curated", "mine-paid", "my-private", "private", "x"].map(
          (name) => `/api/user-builds/${id(world, `b-${name}`)}/insights`,
        ),
      ],
    },
  ],
};
