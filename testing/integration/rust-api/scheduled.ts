import type { Domain, World } from "./cases";
import { ago, put } from "./put";

const at = ({ ids }: World, name: string) => `${ids.member}-sch-${name}`;
const far = new Date("2099-01-02T03:04:05Z");

/**
 * The drafts, scheduled posts and capsules of `admin`, none due, as before a write. `member` has drafts of the history
 * domain.
 */
async function restore(world: World) {
  const { db, ids } = world;
  const mine = `${ids.member}-sch-%`;
  await db.query(`delete from scheduled_post where id like $1`, [mine]);
  await db.query(`delete from notification where id like $1`, [mine]);
  const post = (name: string, more: Record<string, unknown> = {}) => ({
    id: at(world, name),
    userId: ids.admin,
    content: `Draft "${name}" é`,
    createdAt: ago(3, name.length),
    updatedAt: ago(1, name.length),
    ...more,
  });
  await put(world, "scheduled_post", [
    post("plain"),
    post("full", {
      gifUrl: "https://example.com/a.gif",
      gifAlt: "a",
      contentWarning: "w",
      imageUrls: ["/a", "/b"],
      imageAlts: ["x"],
      audience: "FOLLOWERS",
      unlockPrice: 3,
      poll: JSON.stringify({ question: "q", options: ["a", "b"] }),
      scheduledAt: far,
    }),
    post("refused", { scheduledAt: far }),
    post("sealed", { isCapsule: true, scheduledAt: far, imageUrls: ["/a"] }),
    post("opened", {
      isCapsule: true,
      scheduledAt: ago(2),
      publishedId: at(world, "post"),
    }),
    post("long-ago", {
      isCapsule: true,
      scheduledAt: ago(90),
      publishedId: at(world, "post2"),
    }),
    post("theirs", { userId: ids.other }),
  ]);
  const notice = (name: string, days: number, preview: string) => ({
    id: at(world, name),
    userId: ids.admin,
    type: "SYSTEM",
    entityType: "scheduled-refused",
    entityId: at(world, "refused"),
    preview,
    createdAt: ago(days),
  });
  await put(world, "notification", [
    notice("n1", 0, "Newest"),
    notice("n2", 0.5, "Older"),
  ]);
}

export const scheduled: Domain = {
  name: "scheduled",
  async seed(world) {
    await restore(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/scheduled",
      before: restore,
      paths: ["/api/scheduled"],
    },
    {
      endpoint: "GET /api/scheduled/capsules",
      before: restore,
      paths: ["/api/scheduled/capsules"],
    },
    {
      endpoint: "DELETE /api/scheduled/$id",
      before: restore,
      rows: (world) => [
        {
          text: `select id, "userId" from scheduled_post where id like $1 order by id`,
          values: [`${world.ids.member}-sch-%`],
        },
      ],
      paths: (world) =>
        ["plain", "sealed", "opened", "theirs", "none"].map(
          (name) => `/api/scheduled/${at(world, name)}`,
        ),
    },
  ],
};
