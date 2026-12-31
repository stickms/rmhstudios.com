import type { Domain, World } from "./cases";
import { club, clubId, clubSlug } from "./club";
import { insert } from "./insert";
import { ago } from "./rows";

/** A challenge taking entries, one being voted on and one that is over. One that is due stays Node's. */
const STAGES = ["submit", "vote", "over", "due"] as const;
const NAMES = STAGES.map((stage) => `ch${stage}`);
const at = (world: World, stage: string) => clubId(world, `ch${stage}-c`);
const entry = (world: World, stage: string, who: string) =>
  clubId(world, `ch${stage}-e-${who}`);
const base = (world: World, stage: string) =>
  `/api/communities/${clubSlug(world, `ch${stage}`)}/challenge`;
const soon = (days: number) => ago(-days, "day").toISOString();

async function reset(world: World) {
  const { db, ids } = world;
  const clubs = NAMES.map((name) => clubId(world, name));
  await db.query(
    `delete from community_challenge where "communityId" = any($1)`,
    [clubs],
  );
  await db.query(
    `delete from community_mod_action where "communityId" = any($1)`,
    [clubs],
  );
  const times = {
    submit: [soon(2), soon(4)],
    vote: [ago(1, "day").toISOString(), soon(4)],
    over: ["2026-01-02T00:00:00", "2026-01-03T00:00:00"],
    due: ["2026-01-02T00:00:00", "2026-01-03T00:00:00"],
  };
  await insert(
    db,
    "community_challenge",
    STAGES.map((stage) => ({
      id: at(world, stage),
      communityId: clubId(world, `ch${stage}`),
      title: `Challenge ${stage}`,
      prompt: "Draw",
      submitEndsAt: times[stage][0],
      voteEndsAt: times[stage][1],
      createdById: ids.member,
      finalizedAt: stage === "over" ? "2026-01-04T00:00:00" : null,
      winnerEntryId: stage === "over" ? entry(world, "over", "other") : null,
    })),
  );
  // One entry each, with a picture, a warning, a long text and a deleted post.
  const posts = [
    ["member", ids.member, { content: "x".repeat(279) + "👍 and more" }],
    [
      "other",
      ids.other,
      {
        content: "hidden",
        contentWarning: " Spoilers ",
        isSensitive: true,
        imageUrls: ["/a.png"],
        imageAlts: [""],
      },
    ],
    [
      "admin",
      ids.admin,
      { content: "plain", imageUrls: ["/b.png"], gifUrl: "/g.gif" },
    ],
    ["banned", ids.banned, { content: "gone", deletedAt: "2026-01-01" }],
  ] as const;
  for (const stage of ["submit", "vote", "over"] as const) {
    await insert(
      db,
      "rmheet",
      posts.map(([who, userId, more]) => ({
        id: entry(world, stage, `post-${who}`),
        userId,
        updatedAt: "2026-01-01",
        ...more,
      })),
    );
    await insert(
      db,
      "community_challenge_entry",
      posts.map(([who, userId], i) => ({
        id: entry(world, stage, who),
        challengeId: at(world, stage),
        postId: entry(world, stage, `post-${who}`),
        userId,
        voteCount: [1, 3, 1, 9][i],
        createdAt: `2026-01-01T00:0${i}:00`,
      })),
    );
  }
}

const rows = (world: World) => {
  const clubs = NAMES.map((name) => clubId(world, name));
  return [
    {
      text: `select "communityId", title, prompt, "createdById" from community_challenge
        where "communityId" = any($1) order by 1, 2`,
      values: [clubs],
    },
    {
      text: `select id, "voteCount" from community_challenge_entry where "challengeId" = any($1) order by id`,
      values: [STAGES.map((stage) => at(world, stage))],
    },
    {
      text: `select "challengeId", "entryId", "userId" from community_challenge_vote
        where "challengeId" = any($1) order by 1, 3`,
      values: [STAGES.map((stage) => at(world, stage))],
    },
    {
      text: `select "actorId", action, "targetType", "targetId", detail from community_mod_action
        where "communityId" = any($1) order by id`,
      values: [clubs],
    },
  ];
};

export const challenge: Domain = {
  name: "challenge",
  async seed(world) {
    for (const name of [...NAMES, "chnone"]) await club(world, name);
    await reset(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/communities/$slug/challenge",
      paths: (world) =>
        ["submit", "vote", "over", "none", "noneshut", "-nobody"].map((stage) =>
          base(world, stage),
        ),
      nodes: () => [],
    },
    {
      endpoint: "POST /api/communities/$slug/challenge",
      paths: (world) =>
        ["submit", "over", "-nobody"].map((stage) => base(world, stage)),
      bodies: () => {
        const good = {
          title: " T ",
          prompt: "P",
          submitEndsAt: soon(2),
          voteEndsAt: soon(3),
        };
        return [
          good,
          { ...good, submitEndsAt: soon(0) },
          { ...good, voteEndsAt: good.submitEndsAt },
          { ...good, voteEndsAt: soon(61) },
          { ...good, title: "" },
          { ...good, prompt: 1 },
          { ...good, submitEndsAt: "2026-02-30T00:00:00Z" },
          {},
          "[",
        ];
      },
      before: reset,
      rows,
    },
    {
      endpoint: "DELETE /api/communities/$slug/challenge/$id",
      paths: (world) =>
        ["submit", "over", "none"].map(
          (stage) => `${base(world, stage)}/${at(world, stage)}`,
        ),
      before: reset,
      rows,
    },
    {
      endpoint: "POST /api/communities/$slug/challenge/vote",
      paths: (world) =>
        ["vote", "submit", "over", "none", "-nobody"].map(
          (stage) => `${base(world, stage)}/vote`,
        ),
      bodies: (world) => [
        { entryId: entry(world, "vote", "member") },
        { entryId: entry(world, "vote", "other") },
        { entryId: entry(world, "over", "admin") },
        { entryId: "x".repeat(65) },
        {},
      ],
      before: reset,
      rows,
      atOnce: true,
    },
  ],
};
