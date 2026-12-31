/**
 * What a community's moderators see and do, and what it says of itself (`community_mod.rs`, `community_about.rs`).
 *
 * `open` is public: `member` owns it, `other` moderates, `banned` is in it, `admin` (of the site) is not. `shut` is
 * private: `other` owns it, `member` is a plain member. `full` is `member`'s, with every list at its limit.
 */
import type { Domain, World } from "./cases";
import { insert } from "./insert";
import { ago, people } from "./rows";

const at = ({ ids }: World, name: string) =>
  `c${ids.member.toLowerCase().replace(/[^0-9a-z]/g, "")}t${name}`;
const slug = (world: World, name: string) => `${at(world, name)}-s`;
/** The same address for each community, and for one that is not there. */
const each =
  (...tails: string[]) =>
  (world: World) =>
    ["open", "shut", "full", "none"].flatMap((name) =>
      tails.map((tail) => `/api/communities/${slug(world, name)}${tail}`),
    );
const of = (name: string, tail: string) => (world: World) => [
  `/api/communities/${slug(world, name)}${tail}`,
];
/** A time that many whole seconds back, so that two calls make one row. */
const then = (days: number) => ago(days, "day").toISOString();

export const communityTools: Domain = {
  name: "community-tools",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin, banned } = ids;
    const id = (name: string) => at(world, name);
    const extra = ["x1", "x2", "x3", "x4"].map((name) => id(name));
    await people(
      db,
      extra.map((person, i) => ({
        id: person,
        name: `Extra "${i}" =1+1`,
        email: `${person}@example.test`,
        handle: i ? `h${person}`.slice(-20) : null,
        image: i % 2 ? "/a.png" : null,
      })),
    );
    const [x1, x2, x3, x4] = extra as [string, string, string, string];
    await insert(db, "user_profile", [
      {
        id: id("profile-x3"),
        userId: x3,
        hideFromLeaderboards: true,
        updatedAt: then(1),
      },
    ]);
    const community = (name: string, owner: string, more = {}) => ({
      id: id(name),
      slug: slug(world, name),
      name: `Tools ${name}`,
      createdById: owner,
      memberCount: 5,
      ...more,
    });
    await insert(db, "community", [
      community("open", member, {
        publicModLog: true,
        rulesRequireAgreement: true,
      }),
      community("shut", other, { isPrivate: true, memberCount: 6000 }),
      community("full", member),
    ]);
    const joined = (
      name: string,
      who: string,
      role: string,
      days: number,
      more = {},
    ) => ({
      id: id(`${name}-m-${who}`),
      communityId: id(name),
      userId: who,
      role,
      joinedAt: then(days),
      ...more,
    });
    await insert(db, "community_member", [
      joined("open", member, "ADMIN", 40),
      joined("open", other, "MOD", 30, { postAlerts: "all" }),
      joined("open", banned, "MEMBER", 20, { roleTags: ["Gardener", "é 👍"] }),
      joined("open", x1, "MOD", 10),
      joined("open", x2, "MOD", 10),
      joined("open", x3, "MEMBER", 10),
      joined("open", x4, "MEMBER", 10, { postAlerts: "huh" }),
      joined("shut", other, "ADMIN", 40),
      joined("shut", member, "MEMBER", 3),
      joined("full", member, "ADMIN", 3),
    ]);
    await insert(db, "user_block", [
      {
        id: id("block"),
        blockerId: x2,
        blockedId: member,
        createdAt: then(1),
      },
    ]);
    for (const name of ["open", "shut"]) {
      await insert(
        db,
        "community_announcement",
        Array.from({ length: 23 }, (_, i) => ({
          id: id(`${name}-a${String(i).padStart(2, "0")}`),
          communityId: id(name),
          authorId: i % 2 ? other : x1,
          body: `Notice ${i} "quoted" \u2028 👍`,
          createdAt: then(1 + (i >> 1)),
          updatedAt: then(1),
        })),
      );
      await insert(
        db,
        "community_rule",
        [2, 0, 1].map((position) => ({
          id: id(`${name}-r${position}`),
          communityId: id(name),
          position,
          title: `Rule ${position} of ${name}`,
          description: position ? `Why <${position}>` : null,
          updatedAt: then(1),
        })),
      );
    }

    // Sanctions: in force, over, lifted, of both kinds, with and without a rule and a moderator.
    const ban = (name: string, user: string, days: number, more = {}) => ({
      id: id(`ban-${name}`),
      communityId: id("open"),
      userId: user,
      kind: "ban",
      createdAt: then(days),
      ...more,
    });
    await insert(db, "community_ban", [
      ban("forever", x1, 2, {
        reason: "secret note",
        ruleId: id("open-r1"),
        createdById: other,
      }),
      ban("timeout", x2, 2, {
        kind: "timeout",
        endsAt: "2099-01-01T00:00:00.000Z",
        ruleId: id("shut-r1"),
      }),
      ban("odd", x3, 3, { kind: "nonsense" }),
      ban("over", x4, 4, { endsAt: then(1), createdById: member }),
      ban("lifted", x4, 5, { liftedAt: then(1), liftedById: member }),
      ban("admin", admin, 6),
      ban("shut", member, 6, { communityId: id("shut"), kind: "timeout" }),
    ]);

    await insert(db, "mod_macro", [
      ...[1, 2, 2, 3].map((days, i) => ({
        id: id(`macro${i}`),
        communityId: id("open"),
        createdById: member,
        title: `Macro "${i}"`,
        body: "Please don't\nshout",
        createdAt: then(days),
      })),
      ...Array.from({ length: 50 }, (_, i) => ({
        id: id(`full${String(i).padStart(2, "0")}`),
        communityId: id("full"),
        createdById: member,
        title: `T${i}`,
        body: "b",
        createdAt: then(1 + i),
      })),
    ]);

    const report = {
      ruleId: id("open-r1"),
      position: 2,
      keys: ["a", "b", "c"],
    };
    const payloads = [
      null,
      report,
      { ...report, reporters: 7, cited: { position: 1, title: "No spam" } },
      { keys: ["a"] },
      { cited: { position: "1", title: "x" } },
      [1],
      "text",
    ];
    await insert(
      db,
      "community_mod_item",
      payloads.map((payload, i) => ({
        id: id(`item${i}`),
        communityId: id("open"),
        entityType: "rmhark",
        entityId: i % 2 ? id(`post${i}`) : null,
        postId: i % 3 ? id(`post${i}`) : null,
        authorId: i % 2 ? x1 : x2,
        action: i === 3 ? "hold" : "report",
        ruleName: "Rule",
        snapshot: `what was said ${i}`,
        payload,
        status: i === 4 ? "REMOVED" : i === 5 ? "APPROVED" : "PENDING",
        createdAt: then(1 + (i >> 1)),
      })),
    );

    await insert(db, "event", [
      {
        id: id("event-public"),
        owner: "COMMUNITY",
        title: "Open",
        startsAt: then(1),
        updatedAt: then(1),
        visibility: "PUBLIC",
      },
      {
        id: id("event-private"),
        owner: "COMMUNITY",
        title: "Closed",
        startsAt: then(1),
        updatedAt: then(1),
        visibility: "PRIVATE",
      },
    ]);
    const actions = [
      "content_removed",
      "member_banned",
      "settings_changed",
      "post_pinned",
      "event_hosted",
      "event_cancelled",
      "no_such_action",
      "content_approved",
    ];
    // Sixty, two at each moment, so that a page ends between two of one moment.
    await insert(
      db,
      "community_mod_action",
      Array.from({ length: 120 }, (_, i) => ({
        communityId: id("open"),
        actorId: i % 5 === 0 ? null : i % 2 ? other : x1,
        action: actions[i % actions.length],
        targetUserId: i % 3 ? x2 : i % 2 ? "gone" : null,
        targetType: i % 4 === 0 ? "comment" : i % 4 === 1 ? null : "post",
        targetId:
          actions[i % actions.length]!.startsWith("event_") && i % 2
            ? id(i % 3 ? "event-public" : "event-private")
            : id(`target${i}`),
        ruleTitle: i % 7 ? null : '=cmd|"x"',
        reason: i % 6 ? null : "-1, then\nanother",
        detail:
          i % 9 === 0
            ? { via: "api", b: [1, "2"], a: null }
            : i % 11
              ? null
              : [1],
        createdAt: then(1 + (i >> 1)),
      })),
    );
    await insert(db, "community_mod_action", [
      {
        communityId: id("open"),
        actorId: member,
        action: "content_removed",
        createdAt: then(400),
      },
    ]);

    const note = (name: string, subject: string, more = {}) => ({
      id: id(`note-${name}`),
      communityId: id("open"),
      subjectId: subject,
      authorId: other,
      body: `Note ${name} "q"`,
      createdAt: then(2),
      ...more,
    });
    await insert(db, "community_member_note", [
      note("1", x1),
      note("2", x1, {
        authorId: member,
        banId: id("ban-forever"),
        createdAt: then(1),
      }),
      note("3", x1, { authorId: null, editedAt: then(1) }),
      note("deleted", x1, { deletedAt: then(1) }),
      note("x2", x2, { modItemId: id("item0") }),
      note("elsewhere", x1, { communityId: id("shut") }),
      ...Array.from({ length: 50 }, (_, i) =>
        note(`full${String(i).padStart(2, "0")}`, x1, {
          communityId: id("full"),
          createdAt: then(1 + i),
        }),
      ),
    ]);

    await insert(
      db,
      "community_invite",
      [
        {},
        { maxUses: 2, uses: 2 },
        { expiresAt: then(1) },
        { expiresAt: "2099-01-01T00:00:00.000Z", maxUses: 9 },
        { revokedAt: then(1) },
      ].map((more, i) => ({
        communityId: id("shut"),
        createdById: other,
        code: `${id("code")}${i}`,
        createdAt: then(1 + i),
        ...more,
      })),
    );
    await insert(db, "community_join_request", [
      { communityId: id("shut"), userId: x1, message: "Please 👍" },
      { communityId: id("shut"), userId: x2 },
      { communityId: id("shut"), userId: x3, status: "DENIED" },
    ]);

    await insert(
      db,
      "community_recurring_thread",
      [
        { cadence: "weekly", weekday: 2, minuteOfDay: 5 },
        {
          cadence: "monthly",
          dayOfMonth: 28,
          minuteOfDay: 1439,
          active: false,
          pausedReason: "gate_refused",
          failures: 3,
        },
        {
          cadence: "daily",
          minuteOfDay: 600,
          active: false,
          pausedReason: "made_up",
          lastPostId: id("post1"),
          lastPostedAt: then(2),
          flairId: id("flair"),
        },
      ].map((more, i) => ({
        id: id(`thread${i}`),
        communityId: id("open"),
        createdById: i ? x1 : member,
        title: `Weekly ${i}`,
        body: "Talk",
        timeZone: "Europe/Paris",
        nextAt: `2099-01-0${3 - i}T00:00:00.000Z`,
        updatedAt: then(1),
        ...more,
      })),
    );

    // The latest census of each: open and unanswered, closed with enough, closed with too few.
    const questions = [
      {
        id: "q1",
        prompt: 'Tea "or" coffee?',
        kind: "single",
        options: [
          { id: "q1o1", label: "Tea" },
          { id: "q1o2", label: "Coffee" },
          { id: "q1o3", label: "Neither" },
        ],
      },
    ];
    const census = (name: string, more = {}) => ({
      id: id(`census-${name}`),
      communityId: id(name),
      title: `Census of ${name}`,
      questions,
      createdById: member,
      ...more,
    });
    await insert(db, "community_census", [
      census("open", {
        responseCount: 9,
        closesAt: "2099-01-01T00:00:00.000Z",
      }),
      census("shut", {
        responseCount: 8,
        closedAt: then(1),
        description: "Closed",
      }),
      census("full", { responseCount: 2, closesAt: then(1) }),
    ]);
    await insert(db, "community_census_participant", [
      { censusId: id("census-open"), userId: member },
    ]);
    await insert(db, "community_census_tally", [
      {
        censusId: id("census-shut"),
        questionId: "q1",
        optionId: "q1o1",
        count: 5,
      },
      {
        censusId: id("census-shut"),
        questionId: "q1",
        optionId: "q1o2",
        count: 3,
      },
    ]);

    await insert(
      db,
      "community_contributor_score",
      [member, other, banned, x1, x2, x3, x4].map((user, i) => ({
        communityId: id("open"),
        userId: user,
        starPosts: i,
        challengeWins: i % 2,
        score: i === 6 ? 0 : 10 - (i >> 1),
      })),
    );

    const handover = (name: string, from: string, to: string, more = {}) => ({
      id: id(`handover-${name}`),
      communityId: id(name.split("-")[0]!),
      fromId: from,
      toId: to,
      status: "pending",
      expiresAt: "2099-01-01T00:00:00.000Z",
      createdAt: then(2),
      ...more,
    });
    await insert(db, "community_handover", [
      handover("open", member, other),
      handover("shut", other, member),
      handover("shut-old", other, x1, {
        expiresAt: then(1),
        status: "expired",
      }),
      handover("full", member, other, { expiresAt: then(1) }),
    ]);
    await insert(
      db,
      "community_onboarding_question",
      [
        [
          { id: "a", label: "Grow", roleTag: "Gardener", flairIds: ["f", 2] },
          { id: "b", label: "Look" },
          { id: 3, label: "no" },
          "text",
          null,
        ],
        { not: "a list" },
      ].map((options, position) => ({
        id: id(`question${position}`),
        communityId: id("open"),
        position,
        prompt: `Why ${position}?`,
        options,
      })),
    );
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/communities/$slug/announcements",
      paths: each("/announcements"),
    },
    { endpoint: "GET /api/communities/$slug/members", paths: each("/members") },
    { endpoint: "GET /api/communities/$slug/rules", paths: each("/rules") },
    { endpoint: "GET /api/communities/$slug/census", paths: each("/census") },
    {
      endpoint: "GET /api/communities/$slug/contributors",
      paths: each("/contributors"),
    },
    {
      endpoint: "GET /api/communities/$slug/handover",
      paths: each("/handover"),
    },
    { endpoint: "GET /api/communities/$slug/alerts", paths: each("/alerts") },
    {
      endpoint: "PUT /api/communities/$slug/alerts",
      paths: each("/alerts"),
      bodies: [{ level: "all" }, { level: "off", x: 1 }, { level: "some" }, {}],
      before: async (world) => {
        await world.db.query(
          `update community_member set "postAlerts" = 'off' where id = $1`,
          [`${at(world, "open")}-m-${world.ids.member}`],
        );
      },
      rows: (world) => [
        {
          text: `select "communityId", "userId", "postAlerts" from community_member where "communityId" = any($1) order by 1, 2`,
          values: [[at(world, "open"), at(world, "shut")]],
        },
      ],
    },

    {
      endpoint: "GET /api/communities/$slug/bans",
      paths: each(
        "/bans",
        "/bans?status=past",
        "/bans?status=active&status=past",
        "/bans?status=all",
      ),
    },
    {
      endpoint: "GET /api/communities/$slug/my-standing",
      paths: each("/my-standing"),
    },
    { endpoint: "GET /api/communities/$slug/macros", paths: each("/macros") },
    {
      endpoint: "GET /api/communities/$slug/modqueue",
      paths: each(
        "/modqueue",
        "/modqueue?view=log",
        "/modqueue?view=pending",
        "/modqueue?view=",
      ),
    },
    {
      endpoint: "GET /api/communities/$slug/modlog",
      paths: (world) => [
        ...each("/modlog", "/modlog?scope=public")(world),
        ...[
          "?group=content",
          "?group=members",
          "?group=settings",
          "?group=none",
          `?actor=${world.ids.other}`,
          "?actor=nobody",
          "?actor=",
          "?scope=private",
          "?cursor=",
          "?cursor=5",
          "?cursor=abc",
          "?cursor=1.2.3",
          "?cursor=9999999999999999999.1",
          "?cursor=99999999999999999.1",
          `?cursor=${Date.now() - 20 * 86_400_000}.999999999`,
          `?scope=public&cursor=${Date.now() - 20 * 86_400_000}.999999999`,
          `?group=content&cursor=${Date.now() - 2 * 86_400_000}.1`,
          "?scope=public&cursor=1.1",
        ].map(
          (query) => `/api/communities/${slug(world, "open")}/modlog${query}`,
        ),
      ],
    },
    {
      endpoint: "GET /api/communities/$slug/modlog/export",
      paths: each("/modlog/export"),
    },
    {
      endpoint: "GET /api/communities/$slug/notes/$userId",
      paths: (world) =>
        ["x1", "x2", "x3"].flatMap((user) =>
          each(`/notes/${at(world, user)}`)(world),
        ),
    },
    {
      endpoint: "GET /api/communities/$slug/notes/counts",
      paths: (world) => [
        ...each(
          `/notes/counts?userIds=${at(world, "x1")},%20${at(world, "x2")},,${at(world, "x1")},nobody,20,3`,
        )(world),
        ...[
          "",
          "?userIds=",
          "?userIds=,",
          `?userIds=${"x".repeat(65)}`,
          `?userIds=${Array.from({ length: 51 }, (_, i) => `u${i}`).join()}`,
          `?userIds=${"a".repeat(3501)}`,
        ].map(
          (query) =>
            `/api/communities/${slug(world, "open")}/notes/counts${query}`,
        ),
      ],
    },
    {
      endpoint: "GET /api/communities/$slug/onboarding",
      paths: each("/onboarding"),
    },
    { endpoint: "GET /api/communities/$slug/invites", paths: each("/invites") },
    {
      endpoint: "GET /api/communities/$slug/join-requests",
      paths: each("/join-requests"),
    },
    {
      endpoint: "GET /api/communities/$slug/recurring",
      paths: each("/recurring"),
    },

    {
      endpoint: "POST /api/communities/$slug/macros",
      paths: each("/macros"),
      bodies: [
        { title: " new one ", body: "b" },
        { title: "", body: "b" },
        { title: "new", body: "x".repeat(1001) },
        { title: "x".repeat(81), body: "b" },
        { title: "new" },
      ],
      before: async (world) => {
        await world.db.query(
          `delete from mod_macro where "communityId" = any($1) and title like 'new%'`,
          [[at(world, "open"), at(world, "shut"), at(world, "full")]],
        );
      },
      rows: (world) => [
        {
          text: `select "communityId", "createdById", title, body from mod_macro where "communityId" = any($1) order by 1, 3, 4`,
          values: [[at(world, "open"), at(world, "shut"), at(world, "full")]],
        },
      ],
    },
    {
      endpoint: "DELETE /api/communities/$slug/macros",
      paths: (world) => [
        ...each(`/macros?id=${at(world, "gone")}`)(world),
        ...["", "?id=", `?id=${"x".repeat(41)}`, "?id=nothing"].map(
          (query) => `/api/communities/${slug(world, "open")}/macros${query}`,
        ),
        // Another community's macro.
        `/api/communities/${slug(world, "open")}/macros?id=${at(world, "full00")}`,
      ],
      before: async (world) => {
        await insert(world.db, "mod_macro", [
          {
            id: at(world, "gone"),
            communityId: at(world, "open"),
            createdById: world.ids.member,
            title: "gone",
            body: "b",
            createdAt: then(9),
          },
        ]);
      },
      rows: (world) => [
        {
          text: `select id from mod_macro where "communityId" = any($1) order by 1`,
          values: [[at(world, "open"), at(world, "full")]],
        },
      ],
    },
    {
      endpoint: "POST /api/communities/$slug/notes/$userId",
      paths: (world) => [
        ...each(`/notes/${at(world, "x1")}`)(world),
        `/api/communities/${slug(world, "open")}/notes/nobody`,
        `/api/communities/${slug(world, "open")}/notes/${at(world, "x2")}`,
      ],
      bodies: (world) => [
        { body: " new note " },
        { body: "new", banId: at(world, "ban-forever") },
        { body: "new", modItemId: at(world, "item0") },
        { body: "new", banId: at(world, "ban-shut") },
        { body: "" },
        { body: "x".repeat(501) },
        { body: "new", banId: "" },
        { body: "new", modItemId: null },
      ],
      before: async (world) => {
        await world.db.query(
          `delete from community_member_note where body like 'new%'`,
        );
      },
      rows: (world) => [
        {
          text: `select "communityId", "subjectId", "authorId", body, "banId", "modItemId", "editedAt", "deletedAt"
            from community_member_note where body like 'new%' order by 1, 2, 4`,
        },
      ],
    },
    {
      endpoint: "PATCH /api/communities/$slug/notes/$userId/$noteId",
      paths: (world) => [
        ...["edit", "old", "1", "deleted", "none"].map(
          (name) =>
            `/api/communities/${slug(world, "open")}/notes/${at(world, "x4")}/${at(world, `note-${name}`)}`,
        ),
        `/api/communities/${slug(world, "open")}/notes/${at(world, "x1")}/${at(world, "note-1")}`,
        `/api/communities/${slug(world, "open")}/notes/${at(world, "x1")}/${at(world, "note-elsewhere")}`,
        `/api/communities/${slug(world, "shut")}/notes/${at(world, "x4")}/${at(world, "note-edit")}`,
      ],
      bodies: [{ body: " changed " }, { body: " " }, {}],
      before: async (world) => {
        for (const [name, minutes] of [
          ["edit", 0],
          ["old", 16],
        ] as const)
          await world.db.query(
            `insert into community_member_note (id, "communityId", "subjectId", "authorId", body, "createdAt")
             values ($1, $2, $3, $4, 'as it was', now() - make_interval(mins => $5))
             on conflict (id) do update set body = 'as it was', "editedAt" = null, "createdAt" = excluded."createdAt"`,
            [
              at(world, `note-${name}`),
              at(world, "open"),
              at(world, "x4"),
              world.ids.member,
              minutes,
            ],
          );
      },
      rows: (world) => [
        {
          text: `select id, body, "editedAt" is null as unedited from community_member_note where "subjectId" = $1 order by 1`,
          values: [at(world, "x4")],
        },
      ],
    },
    {
      endpoint: "DELETE /api/communities/$slug/notes/$userId/$noteId",
      paths: (world) => [
        ...["gone", "none"].map(
          (name) =>
            `/api/communities/${slug(world, "open")}/notes/${at(world, "x3")}/${at(world, `note-${name}`)}`,
        ),
        `/api/communities/${slug(world, "open")}/notes/${at(world, "x4")}/${at(world, "note-gone")}`,
        `/api/communities/${slug(world, "shut")}/notes/${at(world, "x3")}/${at(world, "note-gone")}`,
      ],
      before: async (world) => {
        await world.db.query(
          `insert into community_member_note (id, "communityId", "subjectId", "authorId", body)
           values ($1, $2, $3, $4, 'to go')
           on conflict (id) do update set "deletedAt" = null, "deletedById" = null`,
          [
            at(world, "note-gone"),
            at(world, "open"),
            at(world, "x3"),
            world.ids.other,
          ],
        );
        await world.db.query(
          `delete from community_mod_action where action = 'note_deleted' and "communityId" = $1`,
          [at(world, "open")],
        );
      },
      rows: (world) => [
        {
          text: `select id, "deletedAt" is null as live, "deletedById" from community_member_note where "subjectId" = $1 order by 1`,
          values: [at(world, "x3")],
        },
        {
          text: `select "actorId", action, "targetUserId", "targetType", "targetId", "ruleId", "ruleTitle", reason, detail
            from community_mod_action where action = 'note_deleted' and "communityId" = $1 order by id`,
          values: [at(world, "open")],
        },
      ],
    },
  ],
};
