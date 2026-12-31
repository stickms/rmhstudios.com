import type { Domain, World } from "./cases";
import { ago, put } from "./rows";

const at = (world: World, name: string) => `${world.ids.member}-${name}`;
const guides = ["gd-live", "gd-draft", "gd-removed", "gd-others", "nothing"];

export const guidesDomain: Domain = {
  name: "guides",
  async seed(world) {
    const { member, other } = world.ids;
    const id = (name: string) => `${member}-${name}`;
    const guide = (name: string, extra: Record<string, unknown>) => ({
      id: id(name),
      gameId: "g",
      authorId: member,
      title: `Guide ${name} 👍`,
      body: "The body now 👍",
      published: true,
      createdAt: ago(9, "day"),
      updatedAt: ago(1, "day"),
      ...extra,
    });
    await put(world.db, "game_guide", [
      guide("gd-live", {}),
      guide("gd-draft", { published: false }),
      guide("gd-removed", { moderatedAt: new Date() }),
      guide("gd-others", { authorId: other }),
    ]);
    await put(world.db, "game_guide_revision", [
      {
        id: id("gr1"),
        guideId: id("gd-live"),
        body: "one",
        note: null,
        createdAt: ago(5, "day"),
      },
      {
        id: id("gr2"),
        guideId: id("gd-live"),
        body: "two two 👍",
        note: "second",
        createdAt: ago(4, "day"),
      },
      {
        id: id("gr3"),
        guideId: id("gd-others"),
        body: "theirs",
        note: null,
        createdAt: ago(4, "day"),
      },
    ]);
    return { guides: member };
  },
  cases: [
    {
      endpoint: "GET /api/guides/$id",
      paths: (world) => guides.map((n) => `/api/guides/${at(world, n)}`),
    },
    {
      endpoint: "GET /api/guides/$id/revisions",
      paths: (world) =>
        guides.map((n) => `/api/guides/${at(world, n)}/revisions`),
    },
    {
      endpoint: "GET /api/guides/$id/revisions/$revisionId",
      paths: (world) => [
        ...["gr1", "gr2", "gr3", "nothing"].map(
          (n) =>
            `/api/guides/${at(world, "gd-live")}/revisions/${at(world, n)}`,
        ),
        `/api/guides/${at(world, "gd-others")}/revisions/${at(world, "gr3")}`,
      ],
    },
  ],
};
