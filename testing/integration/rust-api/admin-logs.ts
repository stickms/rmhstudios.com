/** The desk's Logs, and the DeepSeek balance as it is now (without a key, which is all a throwaway machine has). */
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const short = ({ ids }: World) => ids.member.slice(-6).toLowerCase();
const slug = (world: World, name: string) => `logs-${name}-${short(world)}`;
const id = (world: World, name: string) => slug(world, name);
const at = (n: number) => new Date(Date.UTC(2026, 0, n)).toISOString();

async function logs(world: World) {
  const { db, ids } = world;
  await db.query("delete from blog_post where slug like 'logs-%'");
  await db.query(
    'delete from admin_audit_log where "adminId" = $1 and "targetId" like \'logs-%\'',
    [ids.admin],
  );
  const log = (
    name: string,
    status: string,
    more: Record<string, unknown>,
  ) => ({
    id: id(world, name),
    slug: slug(world, name),
    title: `Title ${name} é`,
    date: "2026-01-01",
    description: "d",
    content: "c",
    status,
    createdAt: at(1),
    updatedAt: at(2),
    ...more,
  });
  await insert(db, "blog_post", [
    log("live", "published", {
      tags: ["a", "b"],
      publishedAt: at(3),
      announcement: true,
      announcedAt: at(3),
    }),
    log("draft", "draft", { publishedAt: null }),
    log("later", "scheduled", { publishAt: "2099-01-01", publishedAt: null }),
  ]);
  await insert(db, "blog_announcement_seen", [
    { userId: ids.member, postId: id(world, "live") },
    { userId: ids.member, postId: id(world, "draft") },
  ]);
}

const logRows = (world: World) => [
  {
    text: `select slug, title, date, description, image, tags, content, announcement, business,
      "announcedAt" is null, "announcementExpiresAt", "newsroomOnly", status, "publishAt", "publishedAt" is null,
      "updatedById" from blog_post where slug like 'logs-%' order by slug`,
  },
  {
    text: `select p.slug, r."authorId", r.title, r.tags, r.content from blog_post_revision r
      join blog_post p on p.id = r."postId" where p.slug like 'logs-%' order by p.slug, r.id`,
  },
  {
    text: `select p.slug, s."userId" from blog_announcement_seen s join blog_post p on p.id = s."postId"
      where p.slug like 'logs-%' order by 1, 2`,
  },
  {
    text: `select action, "targetId", detail from admin_audit_log where "adminId" = $1 and "targetId" like 'logs-%'
      order by action, detail`,
    values: [world.ids.admin],
  },
];

const body = (
  world: World,
  name: string,
  more: Record<string, unknown> = {},
) => ({
  title: "New é",
  slug: slug(world, name),
  description: "d",
  date: "",
  content: "text",
  ...more,
});

export const adminLogs: Domain = {
  name: "adminLogs",
  cases: [
    {
      endpoint: "GET /api/admin/blog",
      paths: (w) => [
        "/api/admin/blog",
        `/api/admin/blog?slug=${slug(w, "live")}`,
        `/api/admin/blog?slug=${slug(w, "draft")}`,
        "/api/admin/blog?slug=none",
        "/api/admin/blog?slug=",
      ],
      before: logs,
    },
    {
      endpoint: "POST /api/admin/blog",
      paths: ["/api/admin/blog"],
      before: logs,
      bodies: (w) => [
        body(w, "new", { tags: " one ", image: "" }),
        body(w, "new", {
          status: "draft",
          business: "rmh-pmc",
          newsroomOnly: true,
        }),
        body(w, "new", {
          status: "scheduled",
          publishAt: "2099-01-01T00:00:00+02:00",
        }),
        body(w, "live"),
        body(w, "live", { isEdit: true, tags: ["a", "b"], announcement: true }),
        body(w, "live", {
          isEdit: true,
          status: "scheduled",
          publishAt: "2099-01-01T00:00:00Z",
        }),
        body(w, "draft", {
          isEdit: true,
          announcement: true,
          announcementExpiresAt: "2030-01-01T00:00:00Z",
        }),
        body(w, "later", {
          isEdit: true,
          status: "scheduled",
          publishAt: "2020-01-01T00:00:00Z",
        }),
        body(w, "none", { isEdit: true }),
        body(w, "new", { business: "nobody" }),
        body(w, "new", { newsroomOnly: true }),
        body(w, "new", { tags: null }),
        body(w, "Wrong"),
      ],
      rows: logRows,
    },
    {
      endpoint: "GET /api/admin/deepseek/balance",
      paths: ["/api/admin/deepseek/balance"],
    },
    {
      endpoint: "POST /api/admin/deepseek/refresh",
      paths: ["/api/admin/deepseek/refresh"],
      bodies: [""],
    },
  ],
};
