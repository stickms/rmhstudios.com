import type { Domain, World } from "./cases";
import { at, base, both, inside, slug } from "./community_inside";

const read = (what: string, queries: string[] = [""]) => ({
  endpoint: `GET /api/communities/$slug/${what}`,
  paths: (world: World) => queries.flatMap((query) => both(world, `/${what}${query}`)),
});

/** A community's rules and announcements, and what only its moderators see. */
export const communitiesMod: Domain = {
  name: "communities_mod",
  async seed(world) {
    await inside(world);
    return {};
  },
  cases: [
    read("rules"),
    read("announcements"),
    read("bans", ["", "?status=active", "?status=past", "?status=all"]),
    read("modqueue", ["", "?view=pending", "?view=log", "?view=x"]),
    read("macros"),
    {
      endpoint: "GET /api/communities/$slug/notes/$userId",
      paths: (world) => [world.ids.other, world.ids.member, "nobody"].flatMap((who) => both(world, `/notes/${who}`)),
    },
    {
      endpoint: "GET /api/communities/$slug/notes/counts",
      paths: (world) => {
        const { other, member } = world.ids;
        const many = Array.from({ length: 51 }, (_, i) => `u${i}`).join();
        return ["", "?userIds=", "?userIds=,,", `?userIds=${other},${member}, ${other},7`, `?userIds=${many}`, `?userIds=${"x".repeat(65)}`].flatMap(
          (query) => both(world, `/notes/counts${query}`),
        );
      },
    },
    {
      endpoint: "GET /api/communities/$slug/modlog",
      paths: (world) => [
        ...["", "?scope=full", "?scope=public", "?scope=no", "?group=content", "?group=members", "?group=settings", "?group=x", `?actor=${world.ids.member}`, "?actor=", "?cursor=123", "?cursor=1767225630000.99999999", "?cursor=a.b", "?cursor=999999999999999999.1", "?scope=public&cursor=1767225615000.1"].flatMap(
          (query) => both(world, `/modlog${query}`),
        ),
        `/api/communities/${slug(world, "den")}/modlog?actor=${at(world, "none")}`,
        `${base(world, "den")}/modlog?scope=full&cursor=1767225620000.999999999&group=content`,
      ],
    },
  ],
};
