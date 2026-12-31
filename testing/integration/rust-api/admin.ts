/** The admin desk. Every reader asks every address, so a member who is no admin is refused on each. */
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const id = ({ ids }: World, name: string | number) =>
  `${ids.member}-adm-${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 0, n)).toISOString();
/** A domain name of this run. */
const host = (world: World, name: string) =>
  `${name}-${world.ids.member.toLowerCase().replace(/[^a-z0-9]/g, "")}.example`;

/** What the actions of the tests wrote to the audit log. */
const audit = ({ ids }: World) => ({
  text: `select "adminId", action, "targetType", "targetId", detail from admin_audit_log
    where "adminId" = $1 order by action, detail, "targetId"`,
  values: [ids.admin],
});
const forgetAudit = ({ db, ids }: World) =>
  db.query('delete from admin_audit_log where "adminId" = $1', [ids.admin]);

async function macro(world: World) {
  await world.db.query("delete from mod_macro where title like 'Case %'");
  await insert(world.db, "mod_macro", [
    {
      id: id(world, "gone-macro"),
      createdById: world.ids.admin,
      title: "Case to delete",
      body: "b",
      createdAt: day(1),
    },
  ]);
  await forgetAudit(world);
}

const macroRows = (world: World) => [
  {
    text: `select "communityId", "createdById", title, body from mod_macro where title like 'Case %'
      order by title, body`,
  },
  audit(world),
];

async function rule(world: World) {
  await world.db.query(
    "delete from link_domain_rule where domain like $1 or domain like $2",
    [`%${host(world, "new")}`, `%${host(world, "gone")}`],
  );
  await insert(world.db, "link_domain_rule", [
    {
      domain: host(world, "gone"),
      kind: "DENY",
      note: "n",
      addedById: world.ids.other,
      createdAt: day(1),
    },
  ]);
  await forgetAudit(world);
}

const ruleRows = (world: World) => [
  {
    text: 'select domain, kind, note, "addedById" from link_domain_rule order by domain',
  },
  audit(world),
];

async function prompts(world: World) {
  await world.db.query(
    "delete from qotd_prompt where text like 'Case prompt%'",
  );
  await insert(
    world.db,
    "qotd_prompt",
    (
      [
        ["past", "2025-01-01"],
        ["future", "2031-03-01"],
        ["queued", null],
      ] as const
    ).map(([name, dayKey]) => ({
      id: id(world, `prompt-${name}`),
      text: `Case prompt ${name}`,
      dayKey,
      createdById: world.ids.admin,
      createdAt: day(1),
    })),
  );
}

const promptRows = () => [
  {
    text: `select text, "dayKey", "createdById" from qotd_prompt where text like 'Case prompt%'
      order by text, "dayKey"`,
  },
];

const get = (endpoint: string, paths: Case["paths"]): Case => ({
  endpoint,
  paths,
});

export const admin: Domain = {
  name: "admin",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin: boss, banned } = ids;

    await insert(db, "content_report", [
      ...["PENDING", "PENDING", "REVIEWING", "RESOLVED"].map((status, n) => ({
        id: id(world, `report${n}`),
        reporterId: other,
        reason: "SPAM",
        entityType: "rmhark",
        entityId: id(world, "nothing"),
        targetUserId: member,
        status,
        createdAt: day(2 + n),
      })),
    ]);
    await insert(
      db,
      "redemption_request",
      (
        [
          [member, "SUB_CREDIT", "PENDING", 3],
          [other, "MERCH", "PENDING", 3],
          [banned, "PAYOUT", "PENDING", 2],
          [other, "PAYOUT", "APPROVED", 1],
        ] as const
      ).map(([userId, kind, status, when], n) => ({
        id: id(world, `redeem${n}`),
        userId,
        kind,
        status,
        amountCoins: 100 + n,
        tierGranted: n ? null : "pro",
        monthsGranted: n ? null : 2,
        fiatValueCents: n === 2 ? 500 : null,
        note: n ? null : 'é "quoted" 👍',
        createdAt: day(when),
      })),
    );
    await insert(
      db,
      "user_strike",
      ["PENDING", "NONE", "UPHELD"].map((appealStatus, n) => ({
        id: id(world, `strike${n}`),
        userId: member,
        adminId: boss,
        reason: `Strike ${n}`,
        appealStatus,
        createdAt: day(1 + n),
      })),
    );

    // Packs that wait, one private, one empty, one approved, two changed at one moment, one with many items.
    const pack = (n: number, more: Record<string, unknown> = {}) => ({
      id: id(world, `pack${n}`),
      ownerId: [member, other, boss][n % 3],
      slug: `adm-${n}-${member.slice(-8)}`,
      name: `Pack "${n}"`,
      description: n % 2 ? null : "d é",
      status: "PENDING",
      itemCount: 2,
      createdAt: day(1),
      updatedAt: day(10 - n),
      ...more,
    });
    await insert(db, "emoji_pack", [
      pack(0, { itemCount: 30 }),
      pack(1),
      pack(2, { visibility: "private" }),
      pack(3, { itemCount: 0 }),
      pack(4, { status: "APPROVED" }),
      pack(5, { visibility: "friends", kind: "sticker" }),
      pack(6, { updatedAt: day(4) }),
    ]);
    await insert(
      db,
      "emoji_pack_item",
      [0, 1, 5].flatMap((p) =>
        Array.from({ length: p === 0 ? 30 : 2 }, (_, n) => ({
          id: id(world, `item${p}-${String(n).padStart(2, "0")}`),
          packId: id(world, `pack${p}`),
          name: `e${n}`,
          url: `/u/${n}.png`,
          alt: `alt ${n}`,
          animated: n % 2 === 0,
          position: 40 - n,
          createdAt: day(1),
        })),
      ),
    );

    const listing = (name: string, more: Record<string, unknown>) => ({
      id: id(world, name),
      kind: "COSMETIC",
      sellerId: other,
      inventoryId: id(world, `inv-${name}`),
      itemId: "color.ocean",
      priceCoins: 500,
      status: "HELD",
      createdAt: day(2),
      updatedAt: day(2),
      ...more,
    });
    const sold = (itemId: string, prices: number[]) =>
      prices.map((priceCoins, n) =>
        listing(`sold-${itemId}-${n}`.slice(0, 40), {
          itemId,
          priceCoins,
          status: "SOLD",
          closedAt: new Date(Date.now() - (n + 1) * 3_600_000).toISOString(),
        }),
      );
    await insert(db, "listing", [
      listing("held-a", {}),
      listing("held-b", { sellerId: member }),
      listing("held-c", { itemId: "badge.star", createdAt: day(1) }),
      listing("held-d", { itemId: "gone.item", sellerId: banned }),
      ...sold("badge.star", [3, 9, 4]),
      ...sold("gone.item", [3, 4]),
      listing("sold-old", {
        itemId: "badge.star",
        priceCoins: 1000,
        status: "SOLD",
        closedAt: day(1),
      }),
    ]);

    // Links of the member: two to one host, one proven. Others claim it too, more than are shown.
    const claimed = host(world, "claimed");
    const sharers = Array.from({ length: 13 }, (_, n) =>
      id(world, `sharer${n}`),
    );
    await insert(
      db,
      "user",
      sharers.map((userId, n) => ({
        id: userId,
        name: `Sharer ${n}`,
        email: `${userId}@example.test`,
        handle: `s${n}${member.slice(-10)}`,
        updatedAt: day(1),
      })),
    );
    const link = (
      n: number,
      userId: string,
      more: Record<string, unknown>,
    ) => ({
      id: id(world, `link${n}`),
      userId,
      url: `https://${claimed}/${n}`,
      host: claimed,
      createdAt: day(1 + n),
      ...more,
    });
    await insert(db, "profile_link", [
      link(0, member, {}),
      link(1, member, { verifiedAt: day(3) }),
      link(2, member, { host: host(world, "alone") }),
      link(3, member, { host: null }),
      link(4, other, { verifiedAt: day(9) }),
      link(5, other, {}),
      ...sharers.map((userId, n) =>
        link(10 + n, userId, n % 4 ? {} : { verifiedAt: day(1 + n) }),
      ),
    ]);

    // Communities whose owner is gone: banned for now, deleted, and one who is well.
    const owners = ["was-banned", "was-deleted", "is-well"].map((n) =>
      id(world, n),
    );
    await insert(
      db,
      "user",
      owners.map((userId, n) => ({
        id: userId,
        name: `Owner ${n}`,
        email: `${userId}@example.test`,
        updatedAt: day(1),
        ...(n === 0 ? { bannedUntil: "2099-01-01T00:00:00Z" } : {}),
        ...(n === 1 ? { banReason: "account_deleted" } : {}),
      })),
    );
    await insert(
      db,
      "community",
      owners.flatMap((createdById, n) =>
        [0, 1].map((m) => ({
          id: id(world, `own${n}${m}`),
          slug: `adm-own-${n}${m}-${member.slice(-8).toLowerCase()}`,
          name: `Owned ${n}${m}`,
          createdById,
          createdAt: day(2 - m),
        })),
      ),
    );
    await insert(
      db,
      "community_member",
      [
        [member, "MOD", 3],
        [other, "MOD", 2],
        [boss, "ADMIN", 1],
        [banned, "MOD", 1],
        [owners[2]!, "MEMBER", 1],
      ].flatMap(([userId, role, when]) =>
        [0, 1].map((n) => ({
          id: id(world, `cm${n}-${userId}`.slice(-40)),
          communityId: id(world, `own${n}0`),
          userId,
          role,
          joinedAt: day(Number(when)),
        })),
      ),
    );

    await insert(
      db,
      "mod_macro",
      [1, 2, 3].map((n) => ({
        id: id(world, `macro${n}`),
        createdById: boss,
        title: `Seeded ${n}`,
        body: "Hi {{user}} é",
        createdAt: day(n),
      })),
    );
    await insert(db, "link_domain_rule", [
      {
        domain: host(world, "seeded"),
        kind: "ALLOW",
        note: null,
        addedById: boss,
        createdAt: day(2),
      },
      {
        domain: host(world, "other-seeded"),
        kind: "DENY",
        note: 'x "y"',
        addedById: boss,
        createdAt: day(3),
      },
    ]);

    return { claimed, owners: owners.join(" ") };
  },
  cases: [
    get("GET /api/admin/review-counts", ["/api/admin/review-counts"]),
    get("GET /api/admin/users/$id/owned-communities", (world) =>
      [
        ...world.seeded.owners!.split(" "),
        world.ids.member,
        "nobody-has-this",
      ].map((user) => `/api/admin/users/${user}/owned-communities`),
    ),
    get("GET /api/admin/market", ["/api/admin/market"]),
    get("GET /api/admin/redemptions", ["/api/admin/redemptions"]),
    get("GET /api/admin/emoji-packs", ["/api/admin/emoji-packs"]),
    get("GET /api/admin/reports/claims", ({ ids }) => [
      ...[
        ids.member,
        ids.other,
        ids.admin,
        "nothing",
        "",
        "x".repeat(64),
        "x".repeat(65),
      ].map((user) => `/api/admin/reports/claims?userId=${user}`),
      "/api/admin/reports/claims",
      `/api/admin/reports/claims?userId=nothing&userId=${ids.member}`,
    ]),
    get("GET /api/admin/mod-macros", ["/api/admin/mod-macros"]),
    {
      endpoint: "POST /api/admin/mod-macros",
      paths: ["/api/admin/mod-macros"],
      bodies: [
        { title: "  Case é ", body: " Hello {{user}} 👍 " },
        { title: `Case ${"x".repeat(75)}`, body: "y".repeat(1000) },
        { title: `Case ${"x".repeat(76)}`, body: "y" },
        { title: "Case", body: "y".repeat(1001) },
        { title: "   ", body: "y" },
        { title: "Case a", body: "" },
        { title: "Case a" },
        { title: 1, body: "b" },
        [],
        "not json",
      ],
      before: macro,
      rows: macroRows,
    },
    {
      endpoint: "DELETE /api/admin/mod-macros",
      paths: (world) => [
        `/api/admin/mod-macros?id=${id(world, "gone-macro").slice(0, 40)}`,
        `/api/admin/mod-macros?id=${id(world, "macro1").slice(0, 40)}-no`,
        "/api/admin/mod-macros?id=nothing",
        "/api/admin/mod-macros?id=",
        "/api/admin/mod-macros",
        `/api/admin/mod-macros?id=${"x".repeat(41)}`,
      ],
      before: macro,
      rows: macroRows,
    },
    get("GET /api/admin/link-rules", ["/api/admin/link-rules"]),
    {
      endpoint: "POST /api/admin/link-rules",
      paths: ["/api/admin/link-rules"],
      bodies: (world) => [
        {
          domain: `  WWW.${host(world, "new").toUpperCase()}. `,
          kind: "DENY",
          note: "  why é  ",
        },
        { domain: host(world, "new"), kind: "ALLOW", note: "   " },
        { domain: host(world, "gone"), kind: "ALLOW" },
        { domain: "[::1]", kind: "DENY" },
        { domain: "nodot", kind: "DENY" },
        { domain: "a b.example", kind: "DENY" },
        { domain: "-a.example", kind: "DENY" },
        { domain: "ü.example", kind: "DENY" },
        { domain: "ab", kind: "DENY" },
        { domain: host(world, "new"), kind: "deny" },
        { domain: host(world, "new"), kind: "DENY", note: "x".repeat(201) },
        { domain: host(world, "new"), kind: "DENY", note: null },
        { kind: "DENY" },
        "",
      ],
      before: async (world) => {
        await rule(world);
        await world.db.query(
          "delete from link_domain_rule where domain = '[::1]'",
        );
      },
      rows: ruleRows,
    },
    {
      endpoint: "DELETE /api/admin/link-rules",
      paths: (world) => [
        `/api/admin/link-rules?domain=${host(world, "gone")}`,
        `/api/admin/link-rules?domain=${host(world, "gone").toUpperCase()}`,
        `/api/admin/link-rules?domain=${host(world, "nothing")}`,
        "/api/admin/link-rules?domain=ab",
        "/api/admin/link-rules",
        `/api/admin/link-rules?domain=${"x".repeat(256)}`,
      ],
      before: rule,
      rows: ruleRows,
    },
    {
      endpoint: "POST /api/admin/qotd",
      paths: ["/api/admin/qotd"],
      bodies: [
        { text: "  Case prompt new é  " },
        { text: "Case prompt new", dayKey: "2031-04-05" },
        { text: "Case prompt new", dayKey: "2031-03-01" },
        { text: "Case prompt new", dayKey: "2031-02-29" },
        { text: "Case prompt new", dayKey: "2032-02-29" },
        { text: "Case prompt new", dayKey: "2031-13-01" },
        { text: "Case prompt new", dayKey: "2020-01-01" },
        { text: "Case prompt new", dayKey: "2031-4-5" },
        { text: "Case prompt new", dayKey: null },
        { text: "short" },
        { text: `Case prompt ${"x".repeat(269)}` },
        {},
      ],
      before: prompts,
      rows: promptRows,
    },
    {
      endpoint: "DELETE /api/admin/qotd/$id",
      paths: (world) =>
        ["past", "future", "queued", "nothing"].map(
          (name) => `/api/admin/qotd/${id(world, `prompt-${name}`)}`,
        ),
      before: prompts,
      rows: promptRows,
    },
  ],
};
