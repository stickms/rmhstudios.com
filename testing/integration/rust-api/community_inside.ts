/** What the cases of communities_members.ts and communities_mod.ts read: two communities and everybody's place in them. */
import { insert } from "./insert";
import type { World } from "./cases";
import { ago } from "./rows";

/** An id the site itself would give. */
export const at = ({ ids }: World, name: string) =>
  `ci${ids.member.toLowerCase().replace(/[^0-9a-z]/g, "")}${name}`;
export const slug = (world: World, name: string) => `${at(world, name)}-s`;
export const base = (world: World, name: string) =>
  `/api/communities/${slug(world, name)}`;

/** Fixed for the run, so that rows put back are the rows that were there. */
const then = ago(2, "day");
const [dayAgo, threeAgo, hourAgo, fresh] = [
  ago(1, "day"),
  ago(3, "day"),
  ago(1, "hour"),
  ago(1, "minute"),
];

/** Numbers of this run's own, for the rows whose id a path names. */
export const serial = ({ ids }: World, n: number) =>
  ([...ids.member].reduce(
    (sum, letter) => (sum * 31 + letter.charCodeAt(0)) % 1_000_000,
    7,
  ) +
    1) *
    1000 +
  n;

/** Puts both communities back as `inside` made them. */
export async function anew(world: World) {
  const both = [at(world, "den"), at(world, "yard")];
  for (const table of ["mod_macro", "community_member_note"])
    await world.db.query(`delete from ${table} where "communityId" = any($1)`, [
      both,
    ]);
  await world.db.query("delete from community where id = any($1)", [both]);
  await inside(world);
}

/**
 * `den` is private: `member` moderates it, `other` is in it, `banned` is banned from it, `admin` asked to be let in.
 * `yard` is open: `other` owns it, `member` is in it, `banned` is timed out in it.
 */
export async function inside(world: World) {
  const { db, ids } = world;
  const { member, other, admin, banned } = ids;
  const id = (name: string) => at(world, name);
  const community = (name: string, more: Record<string, unknown>) => ({
    id: id(name),
    slug: slug(world, name),
    name: `Inside "${name}" 👍`,
    createdById: other,
    memberCount: 3,
    ...more,
  });
  await insert(db, "community", [
    community("den", { isPrivate: true, publicModLog: false }),
    community("yard", {
      publicModLog: true,
      rulesRequireAgreement: true,
      memberCount: 6000,
    }),
  ]);
  const joins = (
    name: string,
    who: string,
    role: string,
    days: number,
    more = {},
  ) => ({
    id: id(`${name}-${who}`),
    communityId: id(name),
    userId: who,
    role,
    joinedAt: new Date(then.getTime() - days * 86_400_000),
    ...more,
  });
  await insert(db, "community_member", [
    joins("den", member, "MOD", 3),
    joins("den", other, "MEMBER", 9, {
      postAlerts: "all",
      roleTags: ["Pilot"],
    }),
    joins("yard", other, "ADMIN", 9),
    joins("yard", member, "MEMBER", 2),
    joins("yard", banned, "MEMBER", 5),
  ]);
  await insert(db, "community_ban", [
    {
      id: id("ban"),
      communityId: id("den"),
      userId: banned,
      kind: "ban",
      endsAt: null,
      reason: 'rude & "loud"',
      createdById: member,
      createdAt: then,
      ruleId: id("rule1"),
    },
    {
      id: id("old"),
      communityId: id("den"),
      userId: other,
      kind: "timeout",
      endsAt: dayAgo,
      createdById: null,
      createdAt: then,
    },
    {
      id: id("lifted"),
      communityId: id("den"),
      userId: admin,
      kind: "ban",
      endsAt: null,
      createdById: other,
      createdAt: threeAgo,
      liftedAt: then,
    },
    {
      id: id("timeout"),
      communityId: id("yard"),
      userId: banned,
      kind: "timeout",
      endsAt: new Date("2031-09-03T00:05:00Z"),
      createdById: other,
      createdAt: then,
    },
  ]);
  const rule = (name: string, position: number, title: string) => ({
    id: id(name),
    communityId: id("den"),
    position,
    title,
    description: position ? null : "No <b>shouting</b>",
    createdAt: then,
    updatedAt: then,
  });
  await insert(db, "community_rule", [
    rule("rule1", 0, "Be kind"),
    rule("rule2", 1, "Stay on topic"),
  ]);
  await insert(
    db,
    "community_announcement",
    ["a", "b"].map((name) => ({
      id: id(`news-${name}`),
      communityId: id("den"),
      authorId: member,
      body: `${name} 👍`,
      createdAt: then,
      updatedAt: then,
    })),
  );
  const request = (community: string, userId: string, status: string) => ({
    communityId: id(community),
    userId,
    status,
    message: status === "PENDING" ? 'let me "in"' : null,
    createdAt: then,
  });
  await insert(db, "community_join_request", [
    request("den", admin, "PENDING"),
    request("den", banned, "REMOVED"),
  ]);
  const invite = (code: string, more: Record<string, unknown>) => ({
    communityId: id("den"),
    createdById: member,
    code: id(code),
    createdAt: then,
    ...more,
  });
  await insert(db, "community_invite", [
    invite("live", { id: serial(world, 1), maxUses: 5, uses: 1 }),
    invite("spent", { maxUses: 1, uses: 1 }),
    invite("over", { expiresAt: hourAgo }),
    invite("revoked", { revokedAt: then }),
  ]);
  const item = (name: string, more: Record<string, unknown>) => ({
    id: id(name),
    communityId: id("den"),
    entityType: "rmhark",
    entityId: id("post"),
    postId: id("post"),
    authorId: other,
    ruleName: "Be kind",
    snapshot: "what was said",
    createdAt: then,
    ...more,
  });
  await insert(db, "community_mod_item", [
    item("held", { action: "hold", status: "PENDING" }),
    item("reported", {
      action: "report",
      status: "PENDING",
      payload: {
        ruleId: id("rule1"),
        position: 1,
        reporters: 2,
        keys: ["a", "b"],
      },
    }),
    item("cited", {
      action: "report",
      status: "REMOVED",
      payload: {
        cited: { ruleId: id("rule1"), position: 1, title: "Be kind" },
      },
    }),
  ]);
  await insert(db, "mod_macro", [
    {
      id: id("macro1"),
      communityId: id("den"),
      createdById: member,
      title: "Hello",
      body: "{{user}}, no.",
      createdAt: then,
    },
    {
      id: id("macro2"),
      communityId: id("den"),
      createdById: member,
      title: "Again",
      body: "No.",
      createdAt: dayAgo,
    },
  ]);
  const note = (name: string, more: Record<string, unknown>) => ({
    id: id(name),
    communityId: id("den"),
    subjectId: other,
    authorId: member,
    body: `note ${name}`,
    createdAt: then,
    ...more,
  });
  await insert(db, "community_member_note", [
    note("note1", {}),
    note("note2", { authorId: null, createdAt: dayAgo }),
    note("note3", { deletedAt: then }),
    note("fresh", { createdAt: fresh }),
  ]);
  await insert(
    db,
    "community_flair",
    ["flair1", "flair2"].map((name, position) => ({
      id: id(name),
      communityId: id("den"),
      name,
      position,
      createdAt: then,
    })),
  );
  const actions = [
    "content_removed",
    "member_banned",
    "settings_changed",
    "post_pinned",
    "event_hosted",
    "not_an_action",
  ];
  await insert(
    db,
    "community_mod_action",
    ["den", "yard"].flatMap((name) =>
      Array.from({ length: 62 }, (_, i) => ({
        communityId: id(name),
        actorId: i % 3 === 0 ? null : member,
        action: actions[i % actions.length],
        targetUserId: i % 2 ? other : null,
        targetType: i % 4 === 0 ? "comment" : "post",
        targetId: `t${i}`,
        reason: i % 5 ? null : 'because "so"',
        detail: i % 7 ? null : { fields: ["a"], count: 2 },
        // Two at each moment, so that the id decides.
        createdAt: new Date(Date.UTC(2026, 0, 1, 0, 0, Math.floor(i / 2))),
      })),
    ),
  );
  await insert(
    db,
    "community_contributor_score",
    [member, other, banned].map((userId) => ({
      communityId: id("yard"),
      userId,
      starPosts: 2,
      challengeWins: 1,
      score: 7,
      updatedAt: then,
    })),
  );
}

/** The community that is there, the private one, one that is not. */
export const both = (world: World, rest: string) => [
  `${base(world, "den")}${rest}`,
  `${base(world, "yard")}${rest}`,
  `/api/communities/nowhere${rest}`,
];
