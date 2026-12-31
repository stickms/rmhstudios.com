import type { Domain, World } from "./cases";
import { ago, put } from "./rows";

/** An id the site itself would give (`z.string().cuid()`). */
const cuid = ({ ids }: World, name: string) =>
  `c${ids.member.toLowerCase().replace(/[^0-9a-z]/g, "")}${name}`;

/**
 * `wide` is open to all and has every kind of page. `shut` is private: `member` runs it, `other` has asked to be let in,
 * `admin` was refused, `banned` was removed. In `split`, private too, `other` is timed out and `banned` is banned.
 */
export const communities: Domain = {
  name: "communities",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin, banned } = ids;
    const at = (name: string) => cuid(world, name);
    const community = (name: string, more: Record<string, unknown> = {}) => ({
      id: at(name),
      slug: `${at(name)}-s`,
      name: `Zebras 100% ${name}`,
      createdById: other,
      memberCount: 1_000_000,
      postCount: 12,
      ...more,
    });
    await put(db, "community", [
      community("wide", {
        description: 'Stripes & "more" <b> 👍',
        icon: "🦓",
        color: "#fff",
        gameId: "altair",
        starThreshold: 9,
        verificationLevel: "age",
        verificationValue: 3,
        flairRequired: true,
        memberCount: 2_000_000,
      }),
      community("shut", {
        isPrivate: true,
        description: "Members only",
        gameId: "altair",
        starThreshold: 7,
        verificationLevel: "age",
        verificationValue: 2,
        flairRequired: true,
      }),
      community("split", { isPrivate: true, gameId: "no-such-game" }),
      community("plain", { gameId: "no-such-game" }),
      community("delisted", {
        delistedAt: new Date(0),
        memberCount: 3_000_000,
      }),
    ]);
    const joins = (name: string, who: string, role: string, days: number) => ({
      id: at(`${name}-${who}`),
      communityId: at(name),
      userId: who,
      role,
      joinedAt: ago(days, "day"),
    });
    await put(db, "community_member", [
      joins("wide", member, "MEMBER", 40),
      joins("wide", other, "MEMBER", 40),
      joins("wide", banned, "MEMBER", 3),
      joins("shut", member, "ADMIN", 1),
      joins("split", member, "MEMBER", 29),
      joins("split", other, "MOD", 29),
      joins("split", banned, "MEMBER", 29),
      joins("plain", other, "MOD", 1),
      joins("delisted", member, "MEMBER", 1),
    ]);
    await put(
      db,
      "community_join_request",
      (
        [
          ["shut", other, "PENDING"],
          ["shut", admin, "DENIED"],
          ["shut", banned, "REMOVED"],
          ["split", admin, "APPROVED"],
          // Still there after they were let in.
          ["shut", member, "PENDING"],
          ["wide", admin, "PENDING"],
        ] as const
      ).map(([name, userId, status]) => ({
        communityId: at(name),
        userId,
        status,
      })),
    );
    const sanction = (
      name: string,
      who: string,
      kind: string,
      more: Record<string, unknown>,
    ) => ({
      id: at(`${name}-${who}-${kind}-${more.n}`),
      communityId: at(name),
      userId: who,
      kind,
      ...Object.fromEntries(
        Object.entries(more).filter(([key]) => key !== "n"),
      ),
    });
    await put(db, "community_ban", [
      sanction("split", banned, "ban", { n: 1 }),
      sanction("split", other, "timeout", {
        n: 1,
        endsAt: new Date("2099-01-01"),
      }),
      // Over, lifted, and an older one under a newer.
      sanction("split", member, "ban", { n: 1, endsAt: new Date(0) }),
      sanction("split", member, "ban", { n: 2, liftedAt: new Date(0) }),
      sanction("plain", other, "ban", { n: 1, createdAt: ago(3, "day") }),
      sanction("plain", other, "timeout", { n: 2, createdAt: ago(2, "day") }),
      sanction("plain", member, "ban", {
        n: 1,
        endsAt: new Date("2098-02-03T04:05:06.007Z"),
      }),
      sanction("shut", admin, "ban", { n: 1 }),
    ]);
    await put(db, "user_strike", [
      {
        id: at("strike-1"),
        userId: member,
        adminId: admin,
        reason: "over",
        expiresAt: new Date(0),
      },
      { id: at("strike-2"), userId: other, adminId: admin, reason: "for good" },
    ]);
    for (const name of ["wide", "shut", "split", "plain"]) {
      await put(
        db,
        "community_announcement",
        [0, 1, 1, 2, 3, 4, 5].map((day, i) => ({
          id: at(`${name}-a${i}`),
          communityId: at(name),
          authorId: i % 2 ? other : member,
          body: `Secret of ${name} ${i} "\u2028`,
          createdAt: ago(day * 86_400_000 + 999),
        })),
      );
      await put(
        db,
        "community_page",
        ["mods", "members", "trusted", "nonsense"].flatMap((editPolicy, i) =>
          [false, true].map((pinned) => ({
            id: at(`${name}-${editPolicy}-${pinned}`),
            communityId: at(name),
            slug: `${editPolicy}${pinned ? "-pinned" : ""}`,
            title: `Page ${editPolicy}`,
            body: `# Rules of ${name}\n<script>`,
            editPolicy,
            pinned,
            updatedAt: new Date(Date.UTC(2026, 0, 1 + (i >> 1))),
          })),
        ),
      );
    }
    await put(db, "community_page_revision", [
      ...["wide", "shut", "split", "plain"].flatMap((name, n) =>
        [0, 1, 2].map((i) => ({
          id: 900_000 + Math.floor(Math.random() * 1e8) * 10 + n * 3 + i,
          pageId: at(`${name}-mods-false`),
          editorId: i % 2 ? other : member,
          body: `Earlier ${name} ${i} <b>`,
          summary: i ? `why ${i}` : null,
          createdAt: ago(i + 1, "day"),
        })),
      ),
    ]);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/communities",
      paths: [
        "/api/communities",
        "/api/communities?q=zebras",
        "/api/communities?q=%20ZEBRAS%20100%25%20sHut%20",
        "/api/communities?q=100%25%25",
        "/api/communities?q=Zebras_100&q=nothing",
        "/api/communities?q=",
        "/api/communities?q=%20",
        "/api/communities?q=%5C",
        "/api/communities?q=nothing-of-the-kind",
      ],
    },
    {
      endpoint: "GET /api/communities/$slug",
      paths: (world) => [
        ...["wide", "shut", "split", "plain", "delisted", "none"].map(
          (name) => `/api/communities/${cuid(world, name)}-s`,
        ),
        `/api/communities/${cuid(world, "wide")}`,
      ],
    },
    {
      endpoint: "GET /api/community-pages/$id/revisions",
      paths: (world) =>
        ["wide", "shut", "split", "plain", "none"]
          .flatMap((name) => [`${name}-mods-false`, `${name}-members-false`])
          .map((page) => `/api/community-pages/${cuid(world, page)}/revisions`),
    },
    {
      endpoint: "GET /api/community-pages",
      paths: (world) => {
        const all = ["wide", "shut", "split", "plain", "delisted", "none"];
        const slug = (name: string) =>
          `/api/community-pages?communitySlug=${cuid(world, name)}-s`;
        return [
          ...all.map(slug),
          ...all.map(
            (name) => `/api/community-pages?communityId=${cuid(world, name)}`,
          ),
          ...all.flatMap((name) =>
            ["mods", "members", "trusted", "nonsense", "none"].map(
              (page) => `${slug(name)}&slug=${page}`,
            ),
          ),
          `/api/community-pages?communityId=${cuid(world, "wide")}&communitySlug=${cuid(world, "shut")}-s&slug=mods`,
          `/api/community-pages?communityId=${cuid(world, "shut")}&communitySlug=${cuid(world, "wide")}-s&slug=mods`,
          `${slug("wide")}&slug=%20mods%20`,
          `${slug("wide")}&slug=`,
          `${slug("wide")}&slug=${"x".repeat(61)}`,
          `${slug("wide")}&communityId=`,
          `${slug("wide")}&communityId=not-a-cuid`,
          `${slug("wide")}&communityId=cABCDEFGH`,
          "/api/community-pages",
          "/api/community-pages?communitySlug=",
          `/api/community-pages?communitySlug=${"x".repeat(61)}`,
        ];
      },
    },
  ],
};
