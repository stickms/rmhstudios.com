/** Notifications, communities and RMHTube as the developer API reads them. */
import type { Case, World } from "./cases";
import { insert } from "./insert";
import { forgetSpent, presented, read } from "./developer-read";

const iso = (day: number) =>
  `2026-12-${String(day).padStart(2, "0")}T12:00:00.000`;

/** A slug of this run: addresses must be made from what the world holds. */
const slug = ({ ids }: World, name: string) =>
  `${name}-${ids.member.slice(0, 12).toLowerCase()}`;

export async function seedSocial(world: World) {
  const { member, other } = world.ids;
  const at = (name: string) => `${member}-${name}`;
  const db = world.db;
  const notice = (n: number, more: Record<string, unknown> = {}) => ({
    id: at(`n${n}`),
    userId: member,
    actorId: other,
    type: "FOLLOW",
    entityType: "user",
    entityId: other,
    createdAt: iso(n),
    ...more,
  });
  await insert(db, "notification", [
    notice(1, { read: true, actorId: null, preview: "p é", link: "/x" }),
    notice(2, {
      previewKey: "k",
      previewParams: { b: 1.5, aa: "x", no: null, list: [1], "2": 3 },
    }),
    notice(3, { previewKey: "k", previewParams: [1] }),
    notice(4, { previewParams: { a: 1 } }),
    { ...notice(5), id: at("n5b"), createdAt: iso(4) },
  ]);
  const community = (name: string, more: Record<string, unknown> = {}) => ({
    id: at(name),
    slug: slug(world, name),
    name: `C ${name}`,
    createdById: other,
    createdAt: iso(1),
    ...more,
  });
  await insert(db, "community", [
    community("open", {
      description: "d",
      icon: "i",
      color: "c",
      memberCount: 2,
      verificationLevel: "account_age",
      verificationValue: 9999,
      flairRequired: true,
    }),
    community("shut", { isPrivate: true }),
    community("in", {
      isPrivate: true,
      verificationLevel: "email",
      verificationValue: 4,
    }),
  ]);
  const joined = (n: number, name: string, userId: string, role: string) => ({
    id: at(`m${n}`),
    communityId: at(name),
    userId,
    role,
    joinedAt: iso(n === 3 ? 2 : n),
  });
  await insert(db, "community_member", [
    joined(1, "open", member, "MOD"),
    joined(2, "in", member, "MEMBER"),
    joined(3, "open", other, "ADMIN"),
  ]);
  await insert(db, "community_flair", [
    {
      id: at("fl2"),
      communityId: at("open"),
      name: "two",
      color: "#fff",
      position: 1,
      createdAt: iso(1),
    },
    {
      id: at("fl1"),
      communityId: at("open"),
      name: "one",
      color: "danger",
      position: 0,
      createdAt: iso(1),
    },
  ]);
  await insert(db, "community_rule", [
    {
      id: at("r2"),
      communityId: at("open"),
      position: 2,
      title: "b",
      createdAt: iso(1),
      updatedAt: iso(1),
    },
    {
      id: at("r1"),
      communityId: at("open"),
      position: 1,
      title: "a",
      description: "d",
      createdAt: iso(1),
      updatedAt: iso(1),
    },
  ]);
  await insert(db, "rmhtube_user_stats", [
    {
      userId: member,
      totalWatchTimeMinutes: 9,
      videosWatched: 2,
      paused: true,
      updatedAt: iso(1),
    },
  ]);
  const day = (ago: number) =>
    new Date(Date.now() - ago * 86_400_000).toISOString().slice(0, 10);
  await insert(
    db,
    "rmhtube_watch_day",
    [0, 1, 29, 30].map((ago) => ({
      userId: member,
      day: day(ago),
      minutes: ago + 1,
    })),
  );
  await insert(
    db,
    "rmhtube_watch_later",
    [1, 2, 3].map((n) => ({
      id: at(`w${n}`).slice(-40),
      userId: n === 3 ? other : member,
      url: `https://example.test/${n}`,
      title: `v${n}`,
      createdAt: iso(1),
    })),
  );
}

export function socialCases(): Case[] {
  const q = (path: string, ...queries: string[]) =>
    read(path, ...queries.map((query) => `${path}?${query}`));
  const community = (end: string): Case => ({
    ...read(`/api/v1/communities/$slug${end}`),
    paths: (world) =>
      ["open", "shut", "in", "none"]
        .map((name) => `/api/v1/communities/${slug(world, name)}${end}`)
        .concat([
          `/api/v1/communities/-x${end}`,
          `/api/v1/communities/${"x".repeat(81)}${end}`,
        ]),
  });
  const saved = ({ ids }: World, n: number) => `${ids.member}-w${n}`.slice(-40);
  return [
    q(
      "/api/v1/me/notifications",
      "limit=2",
      "limit=x",
      "limit=999",
      "unread=true",
      "unread=false",
      "unread=x",
      `cursor=${encodeURIComponent("2026-12-04T12:00:00.000Z|zzz")}`,
      "cursor=2026-12-04T12:00:00.000Z",
      "cursor=",
      "cursor=x",
      `cursor=${"x".repeat(121)}`,
    ),
    q("/api/v1/me/communities", "limit=1", "limit=0", "cursor=none"),
    {
      ...read("/api/v1/me/communities"),
      paths: ({ ids }) =>
        ["m1", "m2", "m3"].map(
          (m) => `/api/v1/me/communities?limit=1&cursor=${ids.member}-${m}`,
        ),
    },
    community(""),
    community("/rules"),
    q("/api/v1/me/rmhtube/stats"),
    q(
      "/api/v1/me/rmhtube/watch-later",
      "limit=1",
      "limit=51",
      `cursor=${encodeURIComponent("2026-12-01T12:00:00.000Z|a")}`,
      "cursor=x",
    ),
    {
      endpoint: "DELETE /api/v1/me/rmhtube/watch-later/$id",
      paths: (world) =>
        [saved(world, 1), saved(world, 3), "none", "x".repeat(41)].map(
          (id) => `/api/v1/me/rmhtube/watch-later/${id}`,
        ),
      headers: presented,
      readers: ["nobody", "member"],
      // A test key answers with an id made up for it.
      unstable: ["request_id", "id"],
      before: async (world) => {
        await forgetSpent();
        await insert(world.db, "rmhtube_watch_later", [
          {
            id: saved(world, 1),
            userId: world.ids.member,
            url: "https://example.test/1",
            title: "v1",
            createdAt: iso(1),
          },
        ]);
      },
      rows: ({ ids }) => [
        {
          text: `select id from rmhtube_watch_later where "userId" = any($1) order by id`,
          values: [[ids.member, ids.other]],
        },
      ],
    },
  ];
}
