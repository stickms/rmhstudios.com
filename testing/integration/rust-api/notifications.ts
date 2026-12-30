import type { Domain, World } from "./cases";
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
  ],
};
