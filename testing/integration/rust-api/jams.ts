import type { Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const id = ({ ids }: World, name: string) =>
  `${ids.member.slice(0, 20)}-jm-${name}`;
const slug = ({ ids }: World, name: string) =>
  `jm-${ids.member
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "")
    .slice(0, 20)}-${name}`;

/** A vote that is open, one not open yet, one that closed, one that is settled, and a jam with none. */
const names = ["open", "before", "closed", "settled", "plain"];

async function reset(world: World) {
  const { db, ids } = world;
  await db.query('delete from game_jam_theme_vote where "jamId" = $1', [
    id(world, "open"),
  ]);
  await put(db, "game_jam_theme_vote", [
    {
      jamId: id(world, "open"),
      candidateId: id(world, "open-c0"),
      userId: ids.other,
    },
    {
      jamId: id(world, "open"),
      candidateId: id(world, "open-c1"),
      userId: ids.other,
    },
  ]);
}

const rows = (world: World) => [
  {
    text: 'select "userId", "candidateId" from game_jam_theme_vote where "jamId" = $1 order by 1, 2',
    values: [id(world, "open")],
  },
];

const paths = (world: World) =>
  [...names, "nothing"].map(
    (name) => `/api/jams/${slug(world, name)}/theme-vote`,
  );

/** A jam that has started, with an entry of the member (`e1`) and one of somebody else (`e2`). */
const live = (world: World) => slug(world, "live");
const voters = (world: World) => ["a", "b"].map((name) => id(world, name));

async function entries(world: World) {
  const { db, ids } = world;
  const jam = id(world, "live");
  await db.query('delete from game_jam_entry where "jamId" = $1', [jam]);
  await db.query(
    `delete from notification where "userId" = any($1) and "entityType" like 'jam%'`,
    [[ids.member, ids.other, ...voters(world)]],
  );
  await put(db, "game_jam_entry", [
    {
      id: id(world, "e1"),
      jamId: jam,
      userId: ids.member,
      buildId: id(world, "b-m1"),
    },
    {
      id: id(world, "e2"),
      jamId: jam,
      userId: ids.other,
      buildId: id(world, "b-o1"),
    },
  ]);
  await put(db, "game_jam_team_member", [
    {
      entryId: id(world, "e1"),
      userId: id(world, "a"),
      jamId: jam,
      status: "accepted",
      invitedAt: ago(3, "hour"),
    },
    {
      entryId: id(world, "e2"),
      userId: ids.member.slice(0),
      jamId: jam,
      status: "invited",
      invitedAt: ago(2, "hour"),
    },
    {
      entryId: id(world, "e2"),
      userId: id(world, "b"),
      jamId: jam,
      status: "invited",
      invitedAt: ago(1, "hour"),
    },
  ]);
  await put(db, "game_jam_rating", [
    {
      id: id(world, "r1"),
      entryId: id(world, "e1"),
      raterId: id(world, "b"),
      fun: 1,
      creativity: 2,
      theme: 3,
      polish: 4,
    },
  ]);
  await put(db, "game_jam_feedback", [
    {
      id: id(world, "f1"),
      ratingId: id(world, "r1"),
      entryId: id(world, "e1"),
      authorId: id(world, "b"),
      body: 'Twenty words of "praise" é 🎉 and more',
      anonymous: true,
      createdAt: ago(1, "hour"),
      updatedAt: ago(1, "hour"),
    },
  ]);
}

async function suggested(world: World) {
  const { db, ids } = world;
  await db.query('delete from game_jam_theme_suggestion where "jamId" = $1', [
    id(world, "before"),
  ]);
  await put(db, "game_jam_theme_suggestion", [
    {
      id: id(world, "s1"),
      jamId: id(world, "before"),
      userId: ids.member,
      text: "A first idea",
      createdAt: ago(3, "hour"),
    },
    {
      id: id(world, "s2"),
      jamId: id(world, "before"),
      userId: ids.other,
      text: "a FIRST idea",
      createdAt: ago(2, "hour"),
    },
    {
      id: id(world, "s3"),
      jamId: id(world, "before"),
      userId: ids.other,
      text: "before theme 1",
      createdAt: ago(1, "hour"),
    },
  ]);
}

async function doomed(world: World) {
  const { db, ids } = world;
  await put(db, "game_jam", [
    {
      id: id(world, "doomed"),
      slug: slug(world, "doomed"),
      title: "Doomed",
      description: "x",
      theme: "x",
      startsAt: ago(-30, "day"),
      submitEndsAt: ago(-31, "day"),
      ratingEndsAt: ago(-32, "day"),
      createdById: ids.admin,
    },
  ]);
}

const told = (world: World) => ({
  text: `select "userId", "actorId", type, "entityType", preview, link from notification where "userId" = any($1) and "entityType" like 'jam%' order by 1, 4, 5`,
  values: [[world.ids.member, world.ids.other, ...voters(world)]],
});
const ofLive = (world: World, text: string) => ({
  text,
  values: [id(world, "live")],
});
const members = (world: World) =>
  ofLive(
    world,
    'select "entryId", "userId", status, "respondedAt" is not null as answered from game_jam_team_member where "jamId" = $1 order by 1, 2',
  );
const teamPaths = (world: World) => [
  ...["e1", "e2", "nothing"].map(
    (entry) => `/api/jams/${live(world)}/entries/${id(world, entry)}/team`,
  ),
  `/api/jams/${slug(world, "open")}/entries/${id(world, "e1")}/team`,
];

const more: Domain["cases"] = [
  {
    endpoint: "GET /api/jams/$slug/entries/$entryId/team",
    paths: teamPaths,
    before: entries,
  },
  {
    endpoint: "POST /api/jams/$slug/entries/$entryId/team",
    paths: teamPaths,
    bodies: (world) => [
      { userId: id(world, "b") },
      { userId: id(world, "a") },
      { userId: world.ids.member },
      { userId: world.ids.other },
      { userId: world.ids.banned },
      { userId: "nothing" },
      { userId: "" },
      {},
    ],
    before: entries,
    atOnce: true,
    rows: (world) => [members(world), told(world)],
  },
  {
    endpoint: "DELETE /api/jams/$slug/entries/$entryId/team",
    paths: (world) =>
      teamPaths(world).flatMap((path) => [
        `${path}?userId=${world.ids.member}`,
        `${path}?userId=${id(world, "a")}`,
        path,
      ]),
    before: entries,
    rows: (world) => [members(world)],
  },
  {
    endpoint: "POST /api/jams/$slug/entries/$entryId/team/respond",
    paths: teamPaths,
    bodies: [{ accept: true }, { accept: false }, { accept: "yes" }, {}],
    before: entries,
    atOnce: true,
    rows: (world) => [members(world), told(world)],
  },
  {
    endpoint: "GET /api/jams/$slug/entries/$entryId/feedback",
    paths: (world) =>
      teamPaths(world).map((path) => path.replace(/team$/, "feedback")),
    before: entries,
  },
  ...(["POST", "DELETE"] as const).map((method) => ({
    endpoint: `${method} /api/jams/$slug/feedback/$id/helpful`,
    paths: (world: World) => [
      `/api/jams/${live(world)}/feedback/${id(world, "f1")}/helpful`,
      `/api/jams/${slug(world, "open")}/feedback/${id(world, "f1")}/helpful`,
      `/api/jams/${live(world)}/feedback/nothing/helpful`,
    ],
    before: entries,
    rows: (world: World) => [
      ofLive(
        world,
        'select f."helpfulAt" is not null as helpful from game_jam_feedback f join game_jam_entry e on e.id = f."entryId" where e."jamId" = $1',
      ),
    ],
  })),
  {
    endpoint: "POST /api/jams/$slug/rate",
    paths: (world) => [
      `/api/jams/${live(world)}/rate`,
      `/api/jams/${slug(world, "open")}/rate`,
    ],
    bodies: (world) => {
      const scores = { fun: 5, creativity: 4, theme: 3, polish: 2 };
      const rate = (entry: string, more: object = {}) => ({
        entryId: id(world, entry),
        ...scores,
        ...more,
      });
      return [
        rate("e1", { feedback: "  These are more than twenty letters  " }),
        rate("e1", { feedback: "short" }),
        rate("e1", { feedback: "", anonymous: true }),
        rate("e1", { anonymous: true }),
        rate("e1"),
        rate("e2"),
        rate("nothing"),
        rate("e1", { fun: 6 }),
        rate("e1", { feedback: null }),
        {},
      ];
    },
    before: entries,
    atOnce: true,
    rows: (world) => [
      ofLive(
        world,
        'select r."raterId", r.fun, r.creativity, r.theme, r.polish, f.body, f.anonymous from game_jam_rating r join game_jam_entry e on e.id = r."entryId" left join game_jam_feedback f on f."ratingId" = r.id where e."jamId" = $1 order by 1, 2',
      ),
      told(world),
    ],
  },
  {
    endpoint: "POST /api/jams/$slug/entry",
    paths: (world) => [
      `/api/jams/${live(world)}/entry`,
      `/api/jams/${slug(world, "open")}/entry`,
      "/api/jams/nothing/entry",
    ],
    bodies: (world) => [
      { buildId: id(world, "b-m2") },
      { buildId: id(world, "b-o2") },
      { buildId: id(world, "b-o1") },
      { buildId: id(world, "b-old") },
      { buildId: id(world, "b-hidden") },
      { buildId: "nothing" },
      {},
    ],
    before: entries,
    atOnce: true,
    rows: (world) => [
      ofLive(
        world,
        'select "userId", "buildId" from game_jam_entry where "jamId" = $1 order by 1',
      ),
      members(world),
    ],
  },
  {
    endpoint: "GET /api/jams/$slug/suggestions",
    paths: (world) =>
      [...names, "nothing"].map(
        (name) => `/api/jams/${slug(world, name)}/suggestions`,
      ),
    before: suggested,
  },
  {
    endpoint: "POST /api/jams/$slug/suggestions",
    paths: (world) =>
      ["before", "open", "nothing"].map(
        (name) => `/api/jams/${slug(world, name)}/suggestions`,
      ),
    bodies: [
      { text: "  A  new\u0007 idea " },
      { text: "a first IDEA" },
      { text: "no" },
      { text: "x".repeat(121) },
      {},
    ],
    before: suggested,
    atOnce: true,
    rows: (world) => [
      {
        text: 'select "userId", text from game_jam_theme_suggestion where "jamId" = $1 order by 1, 2',
        values: [id(world, "before")],
      },
    ],
  },
  {
    endpoint: "DELETE /api/jams/$slug/suggestions/$id",
    paths: (world) => [
      `/api/jams/${slug(world, "before")}/suggestions/${id(world, "s1")}`,
      `/api/jams/${slug(world, "open")}/suggestions/${id(world, "s1")}`,
      `/api/jams/${slug(world, "before")}/suggestions/nothing`,
    ],
    before: suggested,
    rows: (world) => [
      {
        text: 'select id from game_jam_theme_suggestion where "jamId" = $1 order by 1',
        values: [id(world, "before")],
      },
    ],
  },
  {
    endpoint: "PUT /api/jams/$slug/theme-candidates",
    paths: (world) =>
      [...names, "nothing"].map(
        (name) => `/api/jams/${slug(world, name)}/theme-candidates`,
      ),
    bodies: [
      { candidates: [" One ", "Two", "Three"] },
      { candidates: ["One", "Two"] },
      { candidates: ["One", "one", "Three"] },
      { candidates: ["One", " ", "Three"] },
      { candidates: ["One", "Two", "x".repeat(121)] },
      {},
    ],
    before: async (world) => {
      await reset(world);
      await world.db.query(
        'delete from game_jam_theme_candidate where "jamId" = $1',
        [id(world, "before")],
      );
    },
    rows: (world) => [
      {
        text: 'select text, position from game_jam_theme_candidate where "jamId" = $1 order by position',
        values: [id(world, "before")],
      },
      {
        text: "select theme from game_jam where id = $1",
        values: [id(world, "before")],
      },
    ],
  },
  {
    endpoint: "DELETE /api/jams/$slug",
    paths: (world) =>
      ["doomed", "live", "settled", "nothing"].map(
        (name) => `/api/jams/${slug(world, name)}`,
      ),
    before: doomed,
    atOnce: true,
    rows: (world) => [
      {
        text: "select id from game_jam where id = $1",
        values: [id(world, "doomed")],
      },
    ],
  },
];

export const jams: Domain = {
  name: "jams",
  async seed(world) {
    const { db, ids } = world;
    const voters = ["a", "b"].map((name) => id(world, name));
    await people(
      db,
      voters.map((voter) => ({ id: voter, name: "Voter" })),
    );
    const jam = (
      name: string,
      starts: number,
      more: Record<string, unknown> = {},
    ) => ({
      id: id(world, name),
      slug: slug(world, name),
      title: `Jam "${name}" é`,
      description: "A jam 🎉",
      theme: "Stored theme",
      startsAt: ago(-starts, "day"),
      submitEndsAt: ago(-starts - 3, "day"),
      ratingEndsAt: ago(-starts - 6, "day"),
      createdById: ids.admin,
      themeVoting: true,
      ...more,
    });
    await put(db, "game_jam", [
      jam("open", 10),
      jam("before", 20, { themeVoteOpensAt: ago(-5, "day") }),
      jam("closed", -1),
      jam("settled", -5, {
        theme: "settled theme 0",
        themeResolvedAt: ago(5, "day"),
      }),
      jam("plain", -20, { themeVoting: false }),
    ]);
    for (const name of names.slice(0, 4))
      await put(
        db,
        "game_jam_theme_candidate",
        [0, 1, 2, 3].map((position) => ({
          id: id(world, `${name}-c${position}`),
          jamId: id(world, name),
          text: `${name} theme ${position}`,
          position,
        })),
      );
    await put(
      db,
      "game_jam_theme_vote",
      ["closed", "settled"].flatMap((name) =>
        voters.map((userId) => ({
          jamId: id(world, name),
          candidateId: id(world, `${name}-c2`),
          userId,
        })),
      ),
    );
    await reset(world);
    await put(db, "game_jam", [jam("live", -1, { themeVoting: false })]);
    await put(
      db,
      "user_build",
      [
        ["b-m1", ids.member],
        ["b-m2", ids.member],
        ["b-o1", ids.other],
        ["b-o2", ids.other],
        ["b-old", ids.other, { createdAt: ago(9, "day") }],
        ["b-hidden", ids.other, { visibility: "PRIVATE" }],
      ].map(([name, userId, more]) => ({
        id: id(world, name as string),
        userId,
        slug: id(world, name as string),
        title: `Build "${name as string}" é`,
        description: "A build",
        updatedAt: new Date(),
        ...(more as object | undefined),
      })),
    );
    await entries(world);
    return {};
  },
  cases: [
    { endpoint: "GET /api/jams", paths: ["/api/jams"], before: reset },
    {
      endpoint: "GET /api/jams/$slug/theme-vote",
      paths,
      before: reset,
      // Node reads the viewer's marks in no order.
      anyOrder: ["mine"],
    },
    {
      endpoint: "PUT /api/jams/$slug/theme-vote",
      atOnce: true,
      paths,
      bodies: (world) => {
        const c = (n: number) => id(world, `open-c${n}`);
        return [
          { candidateIds: [c(2), c(1), c(2)] },
          { candidateIds: [] },
          { candidateIds: [c(0), c(1), c(2), c(3)] },
          { candidateIds: [id(world, "closed-c0")] },
          { candidateIds: ["nothing"] },
          { candidateIds: [""] },
          { candidateIds: Array.from({ length: 8 }, () => c(0)) },
          {},
        ];
      },
      before: reset,
      rows,
    },
    ...more,
  ],
};
