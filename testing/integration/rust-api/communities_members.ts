import type { Domain } from "./cases";
import { anew, at, both, inside } from "./community_inside";

/** A community's members, what each is told of themselves, and what moderators see of who asks to join. */
export const communitiesMembers: Domain = {
  name: "communities_members",
  async seed(world) {
    await inside(world);
    return {};
  },
  cases: [
    ...[
      "members",
      "my-standing",
      "alerts",
      "join-requests",
      "invites",
      "contributors",
    ].map((what) => ({
      endpoint: `GET /api/communities/$slug/${what}`,
      paths: (world: Parameters<typeof both>[0]) => both(world, `/${what}`),
    })),
    {
      endpoint: "PUT /api/communities/$slug/alerts",
      paths: (world) => both(world, "/alerts"),
      bodies: [{ level: "all" }, { level: "off" }, { level: "some" }, {}, "[]"],
      before: anew,
      rows: (world) => [
        {
          text: `select "communityId", "userId", "postAlerts" from community_member where "communityId" = any($1) order by 1, 2`,
          values: [[at(world, "den"), at(world, "yard")]],
        },
      ],
    },
    {
      endpoint: "PUT /api/communities/$slug/flair-follows",
      paths: (world) => both(world, "/flair-follows"),
      bodies: (world) => [
        {
          flairIds: [
            at(world, "flair2"),
            "nope",
            at(world, "flair1"),
            at(world, "flair2"),
          ],
        },
        { flairIds: [] },
        { flairIds: "x" },
        { flairIds: Array.from({ length: 21 }, () => "x") },
        { flairIds: ["x".repeat(65)] },
      ],
      before: anew,
      rows: (world) => [
        {
          text: `select "communityId", "userId", "followedFlairIds" from community_member where "communityId" = any($1) order by 1, 2`,
          values: [[at(world, "den"), at(world, "yard")]],
        },
      ],
    },
  ],
};
