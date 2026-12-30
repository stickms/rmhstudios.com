import type { Domain, World } from "./cases";
import { ago, put } from "./put";

const at = ({ ids }: World, name: string) => `${ids.member}-bl-${name}`;

/** An announcement with comments of every kind, and posts that have no discussion, as before a write. */
async function restore(world: World) {
  const { db, ids } = world;
  await db.query(`delete from blog_post where id like $1`, [
    `${ids.member}-bl-%`,
  ]);
  const post = (name: string, more: Record<string, unknown> = {}) => ({
    id: at(world, name),
    slug: at(world, name),
    title: "t",
    description: "d",
    content: "c",
    date: "2026-01-01",
    announcement: true,
    publishedAt: ago(1),
    updatedAt: ago(1),
    ...more,
  });
  await put(world, "blog_post", [
    post("live"),
    post("plain", { announcement: false }),
    post("draft", { status: "draft" }),
    post("later", { publishedAt: new Date("2099-01-01") }),
    post("newsroom", { newsroomOnly: true }),
  ]);
  const comment = (
    name: string,
    userId: string,
    hours: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(world, name),
    postId: at(world, "live"),
    userId,
    content: `Said "${name}" é`,
    createdAt: ago(0, hours * 60),
    updatedAt: ago(0, hours * 60),
    ...more,
  });
  await put(world, "blog_comment", [
    comment("mine", ids.member, 5),
    comment("theirs", ids.other, 4),
    comment("admins", ids.admin, 3),
    comment("banned", ids.banned, 2),
    comment("gone", ids.member, 1, { deletedAt: ago(0) }),
  ]);
}

export const blog: Domain = {
  name: "blog",
  async seed(world) {
    await restore(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/blog/$slug/comments",
      before: restore,
      fresh: true,
      paths: (world) =>
        ["live", "plain", "draft", "later", "newsroom", "none"].map(
          (name) => `/api/blog/${at(world, name)}/comments`,
        ),
    },
    {
      endpoint: "DELETE /api/blog/comments/$id",
      before: restore,
      rows: (world) => [
        {
          text: `select id, "deletedAt", "updatedAt" from blog_comment where id like $1 order by id`,
          values: [`${world.ids.member}-bl-%`],
        },
      ],
      paths: (world) =>
        ["mine", "theirs", "gone", "none"].map(
          (name) => `/api/blog/comments/${at(world, name)}`,
        ),
    },
  ],
};
