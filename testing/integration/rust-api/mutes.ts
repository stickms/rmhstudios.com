/** Mutes: on, off, for a time, run out, and of oneself. */
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const id = ({ ids }: World, name: string | number) =>
  `${ids.member}-mute-${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 3, n)).toISOString();
const LATER = "2099-01-01T00:00:00.000Z";

/** The mutes of every reader, as they were. */
async function mutes(world: World) {
  const { db, ids } = world;
  const readers = [ids.member, ids.other, ids.admin, ids.banned];
  await db.query(
    'delete from user_mute where "muterId" = any($1) and "mutedId" like $2',
    [readers, `${ids.member}-mute-%`],
  );
  await insert(
    db,
    "user_mute",
    readers.flatMap((muterId, reader) =>
      (
        [
          ["on", null, 3],
          ["timed", LATER, 3],
          ["over", day(2), 1],
        ] as const
      ).map(([name, expiresAt, n]) => ({
        id: id(world, `${reader}-${name}`),
        muterId,
        mutedId: id(world, name),
        expiresAt,
        createdAt: day(n),
      })),
    ),
  );
}

const rows = (world: World) => [
  {
    text: `select "muterId", "mutedId", "expiresAt" > now() + interval '1 year' as long,
      "expiresAt" is null as forever, "createdAt" < '2026-12-01' as old,
      round(extract(epoch from "expiresAt" - now()) / 3600) as hours
      from user_mute where "mutedId" like $1 order by 1, 2`,
    values: [`${world.ids.member}-mute-%`],
  },
];

const cases: Case[] = [
  {
    endpoint: "GET /api/moderation/mute",
    paths: ["/api/moderation/mute"],
    before: mutes,
    // Some were muted at one moment.
    anyOrder: ["muted"],
  },
  {
    endpoint: "POST /api/moderation/mute",
    paths: ["/api/moderation/mute"],
    bodies: (world) => [
      ...["on", "timed", "over", "fresh"].flatMap((name) => [
        { targetUserId: id(world, name) },
        { targetUserId: id(world, name), mute: true },
        { targetUserId: id(world, name), mute: false },
        { targetUserId: id(world, name), duration: "week" },
        { targetUserId: id(world, name), duration: "forever" },
        { targetUserId: id(world, name), duration: "day", mute: false },
      ]),
      { targetUserId: world.ids.member },
      { targetUserId: "" },
      { targetUserId: "x".repeat(65) },
      { targetUserId: id(world, "on"), duration: "year" },
      { targetUserId: id(world, "on"), mute: "yes" },
      {},
      "not json",
    ],
    before: mutes,
    rows,
    // A moment counted from when each server was asked.
    unstable: ["expiresAt"],
    readers: ["nobody", "member", "banned"],
  },
];

export const mutesDomain: Domain = {
  name: "mutes",
  async seed(world) {
    await insert(
      world.db,
      "user",
      ["on", "timed", "over", "fresh"].map((name) => ({
        id: id(world, name),
        name: `Muted ${name}`,
        email: `${id(world, name)}@example.test`,
        updatedAt: day(1),
      })),
    );
    return {};
  },
  cases,
};
