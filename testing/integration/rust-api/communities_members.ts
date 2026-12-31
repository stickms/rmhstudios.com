import type { Domain } from "./cases";
import { both, inside } from "./community_inside";

/** A community's members, what each is told of themselves, and what moderators see of who asks to join. */
export const communitiesMembers: Domain = {
  name: "communities_members",
  async seed(world) {
    await inside(world);
    return {};
  },
  cases: [
    ...["members", "my-standing", "alerts", "join-requests", "invites", "contributors"].map((what) => ({
      endpoint: `GET /api/communities/$slug/${what}`,
      paths: (world: Parameters<typeof both>[0]) => both(world, `/${what}`),
    })),
  ],
};
