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

/**
 * `den` is private: `member` moderates it, `other` is in it, `banned` is banned from it, `admin` asked to be let in.
 * `yard` is open: `other` owns it, `member` is in it, `banned` is timed out in it.
 */
export async function inside(world: World) {
  const { db, ids } = world;
  const { member, other, admin, banned } = ids;
  const id = (name: string) => at(world, name);
  const then = ago(2, "day");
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
    joinedAt: ago(days, "day"),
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
      endsAt: ago(1, "day"),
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
      createdAt: ago(3, "day"),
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
    invite("live", { maxUses: 5, uses: 1 }),
    invite("spent", { maxUses: 1, uses: 1 }),
    invite("over", { expiresAt: ago(1, "hour") }),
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
      createdAt: ago(1, "day"),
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
    note("note2", { authorId: null, createdAt: ago(1, "day") }),
    note("note3", { deletedAt: then }),
  ]);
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
