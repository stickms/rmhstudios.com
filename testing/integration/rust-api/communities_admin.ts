import type { Domain, World } from "./cases";
import { anew, at, both, inside, serial, slug } from "./community_inside";
import { insert } from "./insert";
import { ago } from "./rows";

const then = ago(2, "day");

/** Posts to pin and report, a second moderator for the handover, and an offer and settings to change. */
async function extra(world: World) {
  const { db, ids } = world;
  const id = (name: string) => at(world, name);
  const mine = [ids.member, ids.other, ids.admin, ids.banned];
  await db.query(
    "delete from community where name like 'Founded %' and \"createdById\" = any($1)",
    [mine],
  );
  await db.query('delete from notification where "userId" = any($1)', [mine]);
  // The history of who joined and left outlives its community.
  await db.query(
    'delete from community_member_event where "communityId" = any($1)',
    [[id("den"), id("yard")]],
  );
  // The request that a path names.
  await db.query(
    `update community_join_request set id = $2 where "communityId" = $1 and status = 'PENDING'`,
    [id("den"), serial(world, 5)],
  );
  await db.query("delete from rmheet where id = any($1)", [
    ["pin1", "pin2", "pin3", "pin4"].map(id),
  ]);
  const post = (name: string, community: string, more = {}) => ({
    id: id(name),
    userId: ids.other,
    content: `${name} said 👍`,
    communityId: id(community),
    createdAt: then,
    updatedAt: then,
    ...more,
  });
  await insert(db, "rmheet", [
    post("pin1", "yard"),
    post("pin2", "yard"),
    post("pin3", "yard", { userId: ids.member }),
    post("pin4", "yard"),
  ]);
  await insert(
    db,
    "community_pinned_post",
    ["pin1", "pin2"].map((name, position) => ({
      communityId: id("yard"),
      postId: id(name),
      position,
      pinnedById: ids.other,
    })),
  );
  await db.query(
    `update community_member set role = 'MOD' where "communityId" = $1 and "userId" = $2`,
    [id("yard"), ids.member],
  );
  await insert(db, "community_handover", [
    {
      id: id("offer"),
      communityId: id("yard"),
      fromId: ids.other,
      toId: ids.member,
      createdAt: then,
      expiresAt: new Date("2031-01-01T00:00:00Z"),
    },
  ]);
  await insert(db, "community_automod_rule", [
    {
      id: id("am"),
      communityId: id("den"),
      name: "Links",
      action: "flag",
      conditions: { noAvatar: true, keywords: ["spam"] },
      createdAt: then,
      updatedAt: then,
    },
    {
      id: id("broken"),
      communityId: id("den"),
      name: "Broken",
      action: "flag",
      position: 1,
      conditions: { nonsense: 1 },
      createdAt: then,
      updatedAt: then,
    },
  ]);
  await insert(db, "community_onboarding_question", [
    {
      id: id("q1"),
      communityId: id("den"),
      prompt: "Who?",
      options: [
        { id: "o1", label: "A", roleTag: "Ace", flairIds: [id("flair1")] },
        { id: "o2", label: "B", flairIds: [] },
      ],
      createdAt: then,
    },
  ]);
}

const before = async (world: World) => {
  await anew(world);
  await extra(world);
};

/** Everything a write here may leave behind, without ids and clocks. */
const rows = (world: World) => {
  const communities = [at(world, "den"), at(world, "yard")];
  const people = Object.values(world.ids);
  return [
    `select "userId", role::text, "roleTags", "followedFlairIds" from community_member where "communityId" = any($1) order by "communityId", "userId"`,
    `select "createdById", "memberCount", "verificationLevel", "verificationValue", "flairRequired", "starThreshold", "publicModLog", "requireImageAlt", "rulesRequireAgreement" from community where id = any($1) order by id`,
    `select "userId", status::text, message, "decidedById" from community_join_request where "communityId" = any($1) order by "communityId", "userId"`,
    `select "userId", kind from community_member_event where "communityId" = any($1) order by 1, 2`,
    `select "userId", kind, "ruleId", reason, "createdById", "liftedById" from community_ban where "communityId" = any($1) order by "communityId", "userId", "createdAt"`,
    `select name, color, position from community_flair where "communityId" = any($1) order by position, name`,
    `select name, enabled, "appliesTo", action, conditions from community_automod_rule where "communityId" = any($1) order by name`,
    `select position, title, description from community_rule where "communityId" = any($1) order by position, title`,
    `select prompt, position, options from community_onboarding_question where "communityId" = any($1) order by position`,
    `select "userId", "optionId" from community_onboarding_answer where "communityId" = any($1) order by 1, 2`,
    `select "relatedCommunityId", position from community_sister where "communityId" = any($1) order by position`,
    `select "postId", position, "pinnedById" from community_pinned_post where "communityId" = any($1) order by position`,
    `select "fromId", "toId", status from community_handover where "communityId" = any($1) order by "createdAt"`,
    `select "entityId", "authorId", "ruleName", snapshot, payload->>'reporters' as reporters from community_mod_item where "communityId" = any($1) order by 1, 3`,
    `select "actorId", action, "targetUserId", "targetType", "ruleTitle", reason, detail from community_mod_action where "communityId" = any($1) and "createdAt" > now() - interval '1 hour' order by action, "targetUserId"`,
  ]
    .map((text) => ({ text, values: [communities] as unknown[] }))
    .concat([
      {
        text: `select "userId", "actorId", "entityType", "entityId", link from notification where "userId" = any($1) order by 1, 3`,
        values: [people],
      },
      {
        text: `select c.name, c.description, c.icon, c.color, c."isPrivate", m."userId", m.role::text from community c join community_member m on m."communityId" = c.id where c.name like 'Founded %' and c."createdById" = any($1) order by c.name`,
        values: [people],
      },
    ]);
};

const write = (
  endpoint: string,
  rest: (world: World) => string[],
  bodies?: (world: World) => unknown[],
) => ({
  endpoint,
  paths: (world: World) => rest(world).flatMap((path) => both(world, path)),
  bodies,
  before,
  rows,
  unstable: ["id", "createdAt", "expiresAt", "decidedAt", "retryAt"],
});

const rule = (more = {}) => ({
  name: " Spam ",
  action: "hold",
  conditions: { keywords: [" buy "], accountAgeLtDays: 3 },
  ...more,
});

/** What a community's owner and moderators set up, and who gets in, out and on top. */
export const communitiesAdmin: Domain = {
  name: "communities_admin",
  async seed(world) {
    await inside(world);
    await extra(world);
    return {};
  },
  cases: [
    {
      endpoint: "POST /api/communities",
      paths: ["/api/communities"],
      bodies: [
        { name: "Founded here", description: " x ", isPrivate: true },
        { name: "!!" },
        { name: "a" },
        { name: "Founded", icon: "123456789" },
        {},
        "",
      ],
      before,
      rows,
    },
    {
      endpoint: "GET /api/communities/$slug/automod",
      paths: (world) => both(world, "/automod"),
      before,
    },
    write(
      "POST /api/communities/$slug/automod",
      () => ["/automod"],
      () => [
        rule(),
        rule({ conditions: {} }),
        rule({ conditions: { zz: 1, yy: 2 } }),
        rule({ conditions: { accountAgeLtDays: 1.5 } }),
        rule({ action: "ban" }),
        {},
        "",
      ],
    ),
    write(
      "PATCH /api/communities/$slug/automod/$ruleId",
      (world) => [`/automod/${at(world, "am")}`, "/automod/nothing"],
      () => [{}, { enabled: false, name: "New" }, { conditions: {} }, ""],
    ),
    write("DELETE /api/communities/$slug/automod/$ruleId", (world) => [
      `/automod/${at(world, "am")}`,
      "/automod/nothing",
    ]),
    write(
      "POST /api/communities/$slug/flairs",
      () => ["/flairs"],
      () => [
        { name: "New" },
        { name: "flair1", color: "danger" },
        { name: "" },
        { name: "x", color: "red" },
      ],
    ),
    write(
      "PATCH /api/communities/$slug/flairs/$flairId",
      (world) => [`/flairs/${at(world, "flair1")}`, "/flairs/nothing"],
      () => [{ name: "New", color: "success" }, { name: "flair2" }],
    ),
    write("DELETE /api/communities/$slug/flairs/$flairId", (world) => [
      `/flairs/${at(world, "flair1")}`,
      "/flairs/nothing",
    ]),
    write(
      "PATCH /api/communities/$slug/members/$userId",
      (world) =>
        [world.ids.other, world.ids.member, "nobody"].map(
          (who) => `/members/${who}`,
        ),
      () => [{ role: "MOD" }, { role: "MEMBER" }, { role: "ADMIN" }, ""],
    ),
    write("DELETE /api/communities/$slug/members/$userId", (world) =>
      [world.ids.other, world.ids.member, world.ids.banned, "nobody"].map(
        (who) => `/members/${who}`,
      ),
    ),
    write(
      "PATCH /api/communities/$slug/settings",
      () => ["/settings"],
      () => [
        { verificationLevel: "account_age", verificationValue: 0 },
        { verificationValue: 900000 },
        { flairRequired: true, starThreshold: 9, publicModLog: true },
        { starThreshold: 1.5 },
        {},
      ],
    ),
    write(
      "PUT /api/communities/$slug/sisters",
      () => ["/sisters"],
      (world) => [
        { slugs: [` ${slug(world, "yard").toUpperCase()} `] },
        { slugs: [slug(world, "den")] },
        { slugs: ["nothing"] },
        { slugs: [] },
        { slugs: ["a", "b", "c", "d", "e", "f"] },
      ],
    ),
    {
      endpoint: "GET /api/communities/$slug/onboarding",
      paths: (world) => both(world, "/onboarding"),
      before,
    },
    write(
      "PUT /api/communities/$slug/onboarding",
      () => ["/onboarding"],
      (world) => [
        {
          questions: [
            {
              prompt: "Why?",
              options: [
                { label: "a", flairIds: [at(world, "flair2"), "nothing"] },
                { label: "b", roleTag: "B" },
              ],
            },
          ],
        },
        { questions: [] },
        { questions: [{ prompt: "p", options: [{ label: "a" }] }] },
      ],
    ),
    write(
      "POST /api/communities/$slug/onboarding",
      () => ["/onboarding"],
      (world) => [
        { answers: [{ questionId: at(world, "q1"), optionId: "o1" }] },
        { answers: [{ questionId: at(world, "q1"), optionId: "o9" }] },
        { answers: [] },
      ],
    ),
    {
      endpoint: "GET /api/communities/$slug/extras",
      paths: (world) => both(world, "/extras"),
      before,
      // How long is left is counted from the clock.
      unstable: ["remainingMs"],
    },
    write(
      "POST /api/communities/$slug/pins",
      () => ["/pins"],
      (world) => [
        { postId: at(world, "pin3") },
        { postId: at(world, "pin1") },
        { postId: "nothing" },
        {},
      ],
    ),
    write(
      "PUT /api/communities/$slug/pins",
      () => ["/pins"],
      (world) => [
        { postIds: [at(world, "pin2"), at(world, "pin1")] },
        { postIds: [at(world, "pin1")] },
        { postIds: [] },
      ],
    ),
    write("DELETE /api/communities/$slug/pins/$postId", (world) => [
      `/pins/${at(world, "pin1")}`,
      "/pins/nothing",
    ]),
    write(
      "POST /api/communities/$slug/join-request",
      () => ["/join-request"],
      () => [{ message: " hi " }, { message: "x".repeat(281) }, ""],
    ),
    write(
      "POST /api/communities/$slug/join-requests/$id",
      (world) => [
        `/join-requests/${serial(world, 5)}`,
        "/join-requests/1",
        "/join-requests/x",
      ],
      () => [{ decision: "approve" }, { decision: "deny" }, { decision: "no" }],
    ),
    write(
      "POST /api/communities/$slug/report",
      () => ["/report"],
      (world) => [
        { postId: at(world, "pin1"), ruleId: at(world, "rule1") },
        { postId: "nothing", ruleId: at(world, "rule1") },
        { postId: at(world, "pin1"), ruleId: "nothing" },
      ],
    ),
    write(
      "POST /api/communities/$slug/bans",
      () => ["/bans"],
      (world) => [
        { userId: world.ids.other, kind: "ban", duration: "7d", reason: "no" },
        { userId: world.ids.other, kind: "timeout", duration: "30d" },
        { userId: world.ids.member, kind: "timeout", duration: "1h" },
        { userId: "nobody", kind: "ban", duration: "forever" },
        {
          userId: world.ids.other,
          kind: "ban",
          duration: "1d",
          ruleId: at(world, "rule1"),
        },
      ],
    ),
    write("DELETE /api/communities/$slug/bans/$banId", (world) =>
      ["ban", "old", "timeout", "nothing"].map(
        (name) => `/bans/${at(world, name)}`,
      ),
    ),
    {
      endpoint: "GET /api/communities/$slug/handover",
      paths: (world) => both(world, "/handover"),
      before,
    },
    write(
      "POST /api/communities/$slug/handover",
      () => ["/handover"],
      (world) => [{ toId: world.ids.member }, { toId: world.ids.other }, {}],
    ),
    write("DELETE /api/communities/$slug/handover", () => ["/handover"]),
    write(
      "POST /api/communities/$slug/handover/respond",
      () => ["/handover/respond"],
      () => [{ action: "accept" }, { action: "decline" }, {}],
    ),
  ],
};
