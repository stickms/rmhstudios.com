import type { Domain, World } from "./cases";
import { anew, at, base, both, inside, slug } from "./community_inside";

const read = (what: string, queries: string[] = [""]) => ({
  endpoint: `GET /api/communities/$slug/${what}`,
  paths: (world: World) =>
    queries.flatMap((query) => both(world, `/${what}${query}`)),
});

/** What a moderator's write leaves behind. */
const rows = (world: World) =>
  [
    `select id, "authorId" from community_announcement where "communityId" = any($1) order by 1`,
    `select position, title, description from community_rule where "communityId" = any($1) order by 1, 2`,
    `select "createdById", title, body from mod_macro where "communityId" = any($1) order by 2, 3`,
    `select "subjectId", "authorId", body, "banId", "modItemId", "editedAt" is not null as edited, "deletedById" from community_member_note where "communityId" = any($1) order by 3, 2`,
    `select "actorId", action, "targetUserId", "targetType", "targetId" from community_mod_action where "communityId" = any($1) and "createdAt" > now() - interval '1 hour' order by 2, 5`,
  ].map((text) => ({ text, values: [[at(world, "den"), at(world, "yard")]] }));

const write = (
  endpoint: string,
  paths: (world: World) => string[],
  bodies?: (world: World) => unknown[],
) => ({
  endpoint,
  paths,
  bodies,
  before: anew,
  rows,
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
      paths: (world) =>
        [world.ids.other, world.ids.member, "nobody"].flatMap((who) =>
          both(world, `/notes/${who}`),
        ),
    },
    {
      endpoint: "GET /api/communities/$slug/notes/counts",
      paths: (world) => {
        const { other, member } = world.ids;
        const many = Array.from({ length: 51 }, (_, i) => `u${i}`).join();
        return [
          "",
          "?userIds=",
          "?userIds=,,",
          `?userIds=${other},${member}, ${other},7`,
          `?userIds=${many}`,
          `?userIds=${"x".repeat(65)}`,
        ].flatMap((query) => both(world, `/notes/counts${query}`));
      },
    },
    {
      endpoint: "GET /api/communities/$slug/modlog",
      paths: (world) => [
        ...[
          "",
          "?scope=full",
          "?scope=public",
          "?scope=no",
          "?group=content",
          "?group=members",
          "?group=settings",
          "?group=x",
          `?actor=${world.ids.member}`,
          "?actor=",
          "?cursor=123",
          "?cursor=1767225630000.99999999",
          "?cursor=a.b",
          "?cursor=999999999999999999.1",
          "?scope=public&cursor=1767225615000.1",
        ].flatMap((query) => both(world, `/modlog${query}`)),
        `/api/communities/${slug(world, "den")}/modlog?actor=${at(world, "none")}`,
        `${base(world, "den")}/modlog?scope=full&cursor=1767225620000.999999999&group=content`,
      ],
    },
    write("DELETE /api/communities/$slug/announcements/$id", (world) =>
      ["news-a", "nothing"].flatMap((name) =>
        both(world, `/announcements/${at(world, name)}`),
      ),
    ),
    write(
      "POST /api/communities/$slug/macros",
      (world) => both(world, "/macros"),
      () => [
        { title: " Hi ", body: "there 👍" },
        { title: "", body: "x" },
        { title: "x".repeat(81), body: "x" },
        {},
      ],
    ),
    write("DELETE /api/communities/$slug/macros", (world) =>
      [
        "",
        "?id=",
        `?id=${at(world, "macro1")}`,
        "?id=nothing",
        `?id=${"x".repeat(41)}`,
      ].flatMap((query) => both(world, `/macros${query}`)),
    ),
    write(
      "POST /api/communities/$slug/notes/$userId",
      (world) =>
        [world.ids.other, "nobody"].flatMap((who) =>
          both(world, `/notes/${who}`),
        ),
      (world) => [
        { body: " seen 👍 " },
        { body: "x", banId: at(world, "old") },
        { body: "x", banId: at(world, "ban") },
        { body: "x", modItemId: at(world, "held") },
        { body: "x", modItemId: "nothing" },
        { body: "" },
        { body: "x".repeat(501) },
      ],
    ),
    write(
      "PATCH /api/communities/$slug/notes/$userId/$noteId",
      (world) =>
        ["fresh", "note1", "note2", "note3", "nothing"].flatMap((name) =>
          both(world, `/notes/${world.ids.other}/${at(world, name)}`),
        ),
      () => [{ body: "changed" }, { body: " " }],
    ),
    write("DELETE /api/communities/$slug/notes/$userId/$noteId", (world) =>
      ["note1", "note3", "nothing"].flatMap((name) =>
        both(world, `/notes/${world.ids.other}/${at(world, name)}`),
      ),
    ),
    write(
      "POST /api/communities/$slug/announcements",
      (world) => both(world, "/announcements"),
      () => [{ body: " new 👍 " }, { body: " " }, {}, ""],
    ),
    write(
      "PUT /api/communities/$slug/rules",
      (world) => both(world, "/rules"),
      (world) => [
        {
          rules: [
            { id: at(world, "rule2"), title: " Second ", description: "  " },
            { title: "New", description: null },
          ],
          requireAgreement: true,
        },
        { rules: [], requireAgreement: false },
        { rules: [{ id: "nothing", title: "x" }], requireAgreement: true },
        {
          rules: [
            { id: at(world, "rule1"), title: "a" },
            { id: at(world, "rule1"), title: "b" },
          ],
          requireAgreement: true,
        },
        { rules: [{ title: "" }], requireAgreement: true },
        { rules: [] },
      ],
    ),
    read("modlog/export"),
    {
      endpoint: "GET /api/communities/$slug/invite-preview",
      paths: (world) => [
        ...["live", "spent", "over", "revoked", "none"].flatMap((code) =>
          both(world, `/invite-preview?code=${at(world, code)}`),
        ),
        ...["", "?code=", "?code=short", `?code=${"x".repeat(65)}`].flatMap(
          (query) => both(world, `/invite-preview${query}`),
        ),
      ],
    },
  ],
};
