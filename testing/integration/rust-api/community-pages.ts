import type { Domain, World } from "./cases";
import { club, clubId, clubSlug } from "./club";
import { insert } from "./insert";

const NAMES = ["wiki", "wikishut"];
const page = (world: World, name: string) => clubId(world, `page-${name}`);
/** In the open club a page of each policy, and one in the private one. */
const PAGES = [
  ["mods", "wiki"],
  ["members", "wiki"],
  ["trusted", "wiki"],
  ["shut", "wikishut"],
] as const;
const BASE = "2026-01-02T03:04:05.006Z";
/** The id of the one revision each page has. */
const revision = (i: number) => 7_000_000 + i;

async function reset(world: World) {
  const { db, ids } = world;
  const clubs = NAMES.map((name) => clubId(world, name));
  await db.query(`delete from community_page where "communityId" = any($1)`, [
    clubs,
  ]);
  await db.query(
    `delete from community_mod_action where "communityId" = any($1)`,
    [clubs],
  );
  await insert(
    db,
    "community_page",
    PAGES.map(([name, of]) => ({
      id: page(world, name),
      communityId: clubId(world, of),
      slug: name,
      title: `Page ${name}`,
      body: "# Old",
      editPolicy: name === "shut" ? "members" : name,
      updatedAt: BASE,
    })),
  );
  await insert(
    db,
    "community_page_revision",
    PAGES.map(([name], i) => ({
      id: revision(i),
      pageId: page(world, name),
      editorId: ids.other,
      body: "# Older",
      summary: i ? null : "first",
      createdAt: "2026-01-01T00:00:00",
    })),
  );
}

const rows = (world: World) => {
  const clubs = NAMES.map((name) => clubId(world, name));
  return [
    {
      text: `select "communityId", slug, title, body, "editPolicy", pinned, "updatedAt" from community_page
        where "communityId" = any($1) order by 1, 2`,
      values: [clubs],
    },
    {
      text: `select r."editorId", r.body, r.summary, p.slug from community_page_revision r
        join community_page p on p.id = r."pageId" where p."communityId" = any($1) order by p.slug, r.id`,
      values: [clubs],
    },
    {
      text: `select "actorId", action, "targetType", detail from community_mod_action
        where "communityId" = any($1) order by id`,
      values: [clubs],
    },
  ];
};

const paths = (suffix: string) => (world: World) =>
  [...PAGES.map(([name]) => name), "none"].map(
    (name) => `/api/community-pages/${page(world, name)}${suffix}`,
  );

export const communityPages: Domain = {
  name: "community-pages",
  async seed(world) {
    for (const name of NAMES) await club(world, name.replace(/shut$/, ""));
    await reset(world);
    return {};
  },
  cases: [
    {
      endpoint: "POST /api/community-pages",
      paths: ["/api/community-pages"],
      bodies: (world) => {
        const communityId = clubId(world, "wiki");
        const good = { communityId, title: " Ünïted Rules! ", body: " text " };
        return [
          good,
          { ...good, slug: "  A/B  ", editPolicy: "trusted", pinned: true },
          { ...good, slug: "" },
          { ...good, slug: "mods" },
          { ...good, body: "  " },
          { ...good, communityId: clubId(world, "wikishut") },
          { ...good, communityId: "cnosuchcommunity" },
          { ...good, communityId: "no" },
          { ...good, title: "a" },
          { ...good, editPolicy: "all" },
          { ...good, pinned: null },
          {},
        ];
      },
      before: reset,
      rows,
    },
    {
      endpoint: "PATCH /api/community-pages/$id",
      paths: paths(""),
      bodies: [
        { baseUpdatedAt: BASE, body: "# New", summary: " why " },
        { baseUpdatedAt: BASE, title: "Renamed", summary: null },
        { baseUpdatedAt: BASE, editPolicy: "members", pinned: true },
        { baseUpdatedAt: BASE, body: "   " },
        { baseUpdatedAt: "2026-01-01T00:00:00Z", body: "stale" },
        { baseUpdatedAt: "2026-01-02T03:04:05.006+00:00", body: "x" },
        { baseUpdatedAt: BASE },
        { body: "x" },
      ],
      before: reset,
      rows,
      atOnce: true,
    },
    {
      endpoint: "DELETE /api/community-pages/$id",
      paths: paths(""),
      before: reset,
      rows,
    },
    {
      endpoint: "GET /api/community-pages/$id/revisions",
      paths: paths("/revisions"),
    },
    {
      endpoint: "POST /api/community-pages/$id/revisions",
      paths: paths("/revisions"),
      bodies: [
        { revisionId: String(revision(0)), baseUpdatedAt: BASE },
        { revisionId: String(revision(1)), baseUpdatedAt: BASE },
        { revisionId: "1", baseUpdatedAt: BASE },
        {
          revisionId: String(revision(0)),
          baseUpdatedAt: "2026-01-01T00:00:00Z",
        },
        { revisionId: "1x", baseUpdatedAt: BASE },
        { revisionId: 1, baseUpdatedAt: BASE },
      ],
      before: reset,
      rows,
    },
  ],
};
