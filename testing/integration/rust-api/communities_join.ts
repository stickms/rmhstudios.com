import type { Domain, World } from "./cases";
import { anew, at, base, both, inside, serial } from "./community_inside";

const theirs = (world: World, text: string) => ({
  text,
  values: [[at(world, "den"), at(world, "yard")]],
});

/** Everything a change of membership writes. */
const rows = (world: World) =>
  [
    `select "communityId", "userId", role, "rulesAcceptedAt" is not null as agreed from community_member where "communityId" = any($1) order by 1, 2`,
    `select id, "memberCount" from community where id = any($1) order by 1`,
    `select code, uses, "maxUses", "revokedAt" is not null as revoked from community_invite where "communityId" = any($1) and "expiresAt" is null order by 1`,
    `select "communityId", "userId", status, "decidedAt" is not null as decided, "decidedById" from community_join_request where "communityId" = any($1) order by 1, 2`,
    `select "communityId", "userId", kind from community_member_event where "communityId" = any($1) order by 1, 2, 3`,
  ].map((text) => theirs(world, text));

export const communitiesJoin: Domain = {
  name: "communities_join",
  async seed(world) {
    await inside(world);
    return {};
  },
  cases: [
    {
      endpoint: "POST /api/communities/$slug/join",
      paths: (world) => both(world, "/join"),
      bodies: (world) => [
        "",
        {},
        { acceptRules: true },
        { acceptRules: "yes" },
        { invite: at(world, "live") },
        { invite: at(world, "spent") },
        { invite: at(world, "over") },
        { invite: at(world, "revoked") },
        { invite: "" },
        "[]",
      ],
      before: anew,
      rows,
    },
    {
      // Two tabs open on one invite: one use of it, one member, one row of history.
      endpoint: "POST /api/communities/$slug/join",
      paths: (world) => [`${base(world, "den")}/join`],
      bodies: (world) => [{ invite: at(world, "live") }],
      together: true,
      readers: ["admin"],
      before: anew,
      rows,
    },
    {
      endpoint: "DELETE /api/communities/$slug/join-request",
      paths: (world) => both(world, "/join-request"),
      before: anew,
      rows,
    },
    {
      endpoint: "POST /api/communities/$slug/invites",
      paths: (world) => both(world, "/invites"),
      bodies: [
        "",
        {},
        { maxUses: 3, expiresInDays: 7 },
        { maxUses: null },
        { maxUses: 0 },
        { maxUses: 1.5 },
        { expiresInDays: 91 },
      ],
      // A code is made of chance, the id comes from a sequence, and an end is counted from the moment of asking.
      unstable: ["id", "code", "expiresAt"],
      before: anew,
      rows: (world) =>
        [
          `select "createdById", "maxUses", uses, "expiresAt" is not null as ends from community_invite where "communityId" = any($1) order by 1, 2, 3, 4`,
          `select "actorId", action, "targetType", detail from community_mod_action where "communityId" = any($1) and action = 'invite_created' order by detail::text`,
        ].map((text) => theirs(world, text)),
    },
    {
      endpoint: "DELETE /api/communities/$slug/invites/$id",
      paths: (world) =>
        [String(serial(world, 1)), "0", "-1", "x", "1".repeat(19)].flatMap(
          (id) => both(world, `/invites/${id}`),
        ),
      before: anew,
      rows: (world) => [
        ...rows(world),
        theirs(
          world,
          `select "actorId", action, "targetType" from community_mod_action where "communityId" = any($1) and action = 'invite_revoked'`,
        ),
      ],
    },
  ],
};
