import type { Case, Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const id = ({ ids }: World, name: string | number) => `${ids.member}-n-${name}`;
const KINDS = [
  "LIKE",
  "COMMENT",
  "REPLY",
  "FOLLOW",
  "MENTION",
  "REPOST",
  "SYSTEM",
];

/** Two unread and one read of the member, and one of somebody else. */
const inbox: Case["before"] = async ({ db, ids }) => {
  await db.query(`delete from notification where id like 'nw-%'`);
  for (const [id, userId, type, read] of [
    ["nw-1", ids.member, "LIKE", false],
    ["nw-2", ids.member, "FOLLOW", false],
    ["nw-3", ids.member, "SYSTEM", true],
    ["nw-4", ids.other, "LIKE", false],
  ])
    await db.query(
      `insert into notification (id, "userId", type, read, "createdAt") values ($1, $2, $3::text::"NotificationType", $4, '2001-01-01')`,
      [id, userId, type, read],
    );
};
const marked: Case["rows"] = () => [
  {
    text: `select id, "userId", read from notification where id like 'nw-%' order by id`,
  },
];
const one = ["nw-1", "nw-3", "nw-4", "none"].map(
  (id) => `/api/notifications/${id}`,
);

const writes: Case[] = [
  {
    endpoint: "PATCH /api/notifications/$id",
    paths: one,
    bodies: [{ read: true }, { read: false }, { read: "true" }, {}],
    before: inbox,
    rows: marked,
  },
  {
    endpoint: "DELETE /api/notifications/$id",
    paths: one,
    before: inbox,
    rows: marked,
  },
  {
    endpoint: "POST /api/notifications/dismiss",
    paths: ["/api/notifications/dismiss"],
    bodies: [
      { ids: ["nw-1", "nw-3", "nw-4"] },
      { ids: ["nw-4"] },
      { ids: ["nw-1", "nw-1"] },
      { ids: [] },
      { ids: [""] },
      { ids: Array.from({ length: 101 }, () => "a") },
      {},
    ],
    before: inbox,
    rows: marked,
  },
  {
    endpoint: "POST /api/notifications/read",
    paths: ["/api/notifications/read"],
    bodies: [
      "",
      {},
      { ids: ["nw-1", "nw-3", "nw-4"] },
      { ids: ["nw-3"], read: false },
      { ids: ["nw-1", "nw-1"] },
      { ids: [] },
      { all: false, ids: ["nw-2"] },
      { ids: ["x".repeat(65)] },
      { ids: Array.from({ length: 201 }, () => "a") },
      { filter: "x" },
      // Marks the seeded ones too, so last and by few.
      { all: true, filter: "follows" },
    ],
    before: inbox,
    rows: marked,
  },
];

export const notifications: Domain = {
  name: "notifications",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin } = ids;
    const at = (name: string | number) => id(world, name);
    await people(db, [
      { id: at("gone"), name: 'Somebody "é"', isVerified: true },
    ]);
    const row = (n: number, more: Record<string, unknown> = {}) => ({
      id: at(n),
      userId: member,
      actorId: [other, admin, at("gone"), null][n % 4],
      type: KINDS[n % 7],
      entityType: n % 5 ? "rmhark" : null,
      entityId: n % 5 ? `post-${n}` : null,
      preview: n % 6 ? `Preview "${n}" 👍 <b>` : null,
      link: n % 3 ? `/post/${n}` : null,
      read: n % 2 === 0,
      // Two at a time are of one moment.
      createdAt: ago(n >> 1, "hour"),
      ...more,
    });
    await put(db, "notification", [
      ...Array.from({ length: 60 }, (_, n) => row(n)),
      row(60, {
        previewKey: "message-request-accepted",
        previewParams: JSON.stringify({ b: 1, a: ["x"], 2: null }),
      }),
      row(61, { userId: other, createdAt: new Date(), read: false }),
      row(62, { userId: other, createdAt: ago(3, "hour"), read: true }),
    ]);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/notifications",
      paths: (world) => {
        const of = (query: string) => `/api/notifications?${query}`;
        const ids = (...names: (string | number)[]) =>
          names.map((name) => id(world, name)).join();
        return [
          "/api/notifications",
          of("limit=1"),
          of("limit=50"),
          ...[10, 11, 59, 60].map((n) => of(`limit=5&cursor=${id(world, n)}`)),
          // Somebody else's, and none.
          of(`limit=5&cursor=${id(world, 62)}`),
          of("cursor=none"),
          ...["all", "mentions", "follows", "likes", "system"].flatMap(
            (filter) => [
              of(`filter=${filter}&limit=6`),
              of(
                `filter=${filter}&unread=true&limit=6&cursor=${id(world, 21)}`,
              ),
            ],
          ),
          of("unread=true"),
          // Those that were unread when the reader began, and one of somebody else.
          of(`unread=true&limit=9&unreadIds=${ids(0, 2, 2, 62)}`),
          of(
            `unread=true&limit=9&unreadIds=${ids(...Array.from({ length: 100 }, (_, n) => n % 50))}`,
          ),
          of(`unreadIds=${ids(0)}`),
          of(
            `unread=true&unreadIds=${ids(...Array.from({ length: 101 }, () => 1))}`,
          ),
          of("unread=true&unreadIds="),
          of("unread=true&unreadIds=a,"),
          of("unread=true&unreadIds=a%20b"),
          of(`unreadIds=${"x".repeat(65)}`),
          ...[
            "unread=false",
            "unread=",
            "filter=",
            "filter=x",
            "limit=0",
            "limit=51",
            "limit=",
            "limit=x",
            "cursor=",
          ].map(of),
          of(`cursor=${"x".repeat(65)}`),
        ];
      },
    },

    ...writes,
  ],
};
