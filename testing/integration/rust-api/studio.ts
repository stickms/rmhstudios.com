import type { Domain, World } from "./cases";
import { insert } from "./insert";

const clip = {
  trackId: "t1",
  startBeat: 0,
  durationBeats: 4,
  color: "#fff",
};
/** A project with one of every part, more than the schema keeps, and text that JSON escapes. */
const project = (id: string, more: Record<string, unknown> = {}) => ({
  id,
  name: '  Sóng "1" 👍  ',
  bpm: 120.5,
  timeSignature: [4, 4],
  extra: true,
  tracks: [
    {
      id: "t1",
      name: "vocals.wav",
      type: "audio",
      color: "red",
      volume: 1,
      pan: -0.25,
      muted: false,
      soloed: false,
      armed: true,
      clipIds: ["a", "m"],
      height: 80,
      pluginChain: [
        {
          id: "p",
          pluginId: "eq",
          type: "effect",
          params: { gain: 1e-7, "2": 3 },
          preset: null,
          bypassed: false,
          hidden: 1,
        },
      ],
      sends: [{ busId: "b", level: 0.5 }],
    },
    {
      id: "t2",
      name: "Keys\n",
      type: "midi",
      color: "blue",
      volume: 0,
      pan: 0,
      muted: true,
      soloed: true,
      armed: false,
      clipIds: [],
      pluginChain: [],
      sends: [],
      height: 20,
    },
  ],
  clips: {
    a: {
      ...clip,
      id: "a",
      name: "take.wav",
      type: "audio",
      bufferId: "buffer-1",
      sampleOffset: 0,
      fadeInBeats: 0,
      fadeOutBeats: 1,
      notes: [],
    },
    m: {
      ...clip,
      id: "m",
      name: "notes",
      type: "midi",
      notes: [
        { id: "n", pitch: 60, startBeat: -1, durationBeats: 1, velocity: 99.5 },
      ],
    },
    u: {
      ...clip,
      id: "u",
      name: "",
      type: "automation",
      automationParam: "gain",
      breakpoints: [{ beat: 0, value: 1, curve: "step" }],
    },
    p: { ...clip, id: "p", name: "", type: "pattern", patternId: "x" },
  },
  patterns: [
    {
      id: "x",
      name: "beat",
      lengthBeats: 4,
      stepsPerBeat: 4,
      tracks: [
        {
          instrumentId: "kick",
          steps: [
            { active: true, velocity: 100 },
            { active: false, velocity: 0, pitch: 3 },
          ],
        },
      ],
    },
  ],
  masterVolume: 0.8,
  createdAt: 1_700_000_000_000,
  updatedAt: 1_700_000_000_000,
  ...more,
});

const day = (n: number, minutes = 0) =>
  new Date(Date.UTC(2026, 0, 1 + n, 0, minutes)).toISOString();

const own = ({ ids }: World) => {
  const at = (name: string) => `${ids.member.slice(0, 40)}-st-${name}`;
  const token = (n: number) =>
    `${ids.member.replace(/[^A-Za-z0-9]/g, "").slice(-18)}000${n}`.padStart(
      22,
      "x",
    );
  return { at, token };
};

/** What the writes change, put back as it was. */
const putBack = async (world: World) => {
  const { db, ids } = world;
  const { at, token } = own(world);
  const people = [ids.member, ids.other, ids.admin, ids.banned];
  for (const table of [
    "studio_project_share",
    "studio_project_share_open",
    "studio_project_revision",
    "studio_project",
  ])
    await db.query(`delete from ${table} where "userId" = any($1)`, [people]);
  await db.query(`delete from creator_tier where "creatorId" = any($1)`, [
    people,
  ]);
  const saved = (name: string, userId: string, n: number) => ({
    id: at(name),
    userId,
    name,
    data: project(at(name), { name }),
    sizeBytes: 100 + n,
    revision: 3,
    createdAt: day(0),
    updatedAt: day(n),
  });
  await insert(db, "studio_project", [
    saved("one", ids.member, 1),
    saved("two", ids.member, 2),
    saved("theirs", ids.other, 3),
  ]);
  await insert(
    db,
    "studio_project_revision",
    Array.from({ length: 20 }, (_, n) => ({
      id: at(`v${n}`),
      projectId: at("one"),
      userId: ids.member,
      revision: n - 30,
      name: `version ${n}`,
      data: project(at("one")),
      sizeBytes: n === 0 ? 20 * 1024 * 1024 : 10,
      trackCount: 2,
      savedAt: day(-30 + n),
    })),
  );
  const shared = (n: number, userId: string, more = {}) => ({
    id: at(`share${n}`),
    token: token(n),
    userId,
    projectId: at("one"),
    name: `shared ${n}`,
    data: project("shared"),
    sizeBytes: 100,
    trackCount: 2,
    missingSamples: 1,
    createdAt: day(n),
    ...more,
  });
  await insert(db, "studio_project_share", [
    shared(1, ids.member),
    shared(2, ids.member, { revokedAt: day(3), data: null }),
    shared(3, ids.other),
    shared(4, ids.banned),
    shared(5, ids.member, { data: { broken: true } }),
  ]);
  await insert(db, "creator_tier", [
    {
      id: at("gold"),
      creatorId: ids.member,
      name: "Gold",
      priceCoins: 500,
      perks: ["chat", "nothing", "badge", "chat"],
      sortOrder: 2,
    },
    {
      id: at("base"),
      creatorId: ids.member,
      name: "Base",
      priceCoins: 100,
      perks: {},
      sortOrder: 1,
    },
    {
      id: at("old"),
      creatorId: ids.member,
      name: "Old",
      priceCoins: 100,
      sortOrder: 0,
      active: false,
    },
  ]);
  await insert(db, "creator_membership", [
    {
      id: at("sup"),
      creatorId: ids.member,
      supporterId: ids.other,
      tierId: at("gold"),
      priceCoins: 500,
      startedAt: day(0),
      expiresAt: day(30),
    },
  ]);
};

const projectIds = (world: World) => {
  const { at } = own(world);
  return [at("one"), at("theirs"), at("none"), "no.such", "x".repeat(65)];
};
const tokens = (world: World) => {
  const { token } = own(world);
  return [...[1, 2, 3, 4, 5, 9].map(token), "short"];
};

const projectRows = ({ ids }: World) => [
  {
    text: `select id, "userId", name, data, "sizeBytes", revision, "createdAt", "updatedAt" from studio_project
      where "userId" = any($1) order by id`,
    values: [[ids.member, ids.other, ids.admin]],
  },
  {
    // A version's id is new with each run.
    text: `select "projectId", "userId", revision, name, data, "sizeBytes", "trackCount", "savedAt"
      from studio_project_revision where "userId" = any($1) order by "projectId", revision`,
    values: [[ids.member, ids.other, ids.admin]],
  },
];

export const studio: Domain = {
  name: "studio",
  async seed(world) {
    const { db, ids } = world;
    const { at } = own(world);
    await putBack(world);
    const challenge = (name: string, from: number) => ({
      id: at(name),
      title: name,
      brief: "Flip it",
      sampleKey: `studio-challenge/${name} é.wav`,
      sampleName: "sample.wav",
      startsAt: new Date(Date.now() + from * 86_400_000).toISOString(),
      endsAt: new Date(Date.now() + (from + 10) * 86_400_000).toISOString(),
      votingEndsAt: new Date(
        Date.now() + (from + 20) * 86_400_000,
      ).toISOString(),
      createdById: ids.admin,
    });
    await insert(db, "studio_challenge", [
      challenge("coming", 5),
      challenge("open", -5),
      challenge("voting", -15),
      { ...challenge("over", -40), finalizedAt: day(0), winnerId: at("e1") },
    ]);
    const entry = (
      id: string,
      challengeId: string,
      userId: string,
      n: number,
    ) => ({
      id: at(id),
      challengeId: at(challengeId),
      userId,
      title: `entry ${id}`,
      linkUrl: "https://example.com/a",
      audioKey: n % 2 ? `studio-challenge/${userId}-1.mp3` : null,
      voteCount: n,
      createdAt: day(n),
    });
    await insert(db, "studio_challenge_entry", [
      entry("e1", "over", ids.other, 2),
      entry("e2", "over", ids.member, 5),
      entry("v1", "voting", ids.other, 3),
      entry("v2", "voting", ids.member, 1),
    ]);
    return {};
  },
  cases: [
    { endpoint: "GET /api/studio/overview", paths: ["/api/studio/overview"] },
    {
      endpoint: "GET /api/studio/tiers",
      before: putBack,
      paths: ["/api/studio/tiers"],
    },
    {
      endpoint: "PUT /api/studio/tiers",
      paths: ["/api/studio/tiers"],
      before: putBack,
      rows: ({ ids }) => [
        {
          // A new tier's id is new with each run.
          text: `select "creatorId", name, "priceCoins", perks, "sortOrder", active from creator_tier
            where "creatorId" = any($1) order by "creatorId", "sortOrder", name`,
          values: [[ids.member, ids.other, ids.admin]],
        },
      ],
      bodies: (world) => {
        const { at } = own(world);
        const tier = {
          name: " New é ",
          priceCoins: 100,
          perks: ["posts", "x", "posts"],
          sortOrder: 5,
        };
        return [
          { tiers: [tier] },
          {
            tiers: [
              { ...tier, id: at("base") },
              { ...tier, sortOrder: 0 },
            ],
          },
          { tiers: [{ ...tier, id: at("old"), perks: undefined }] },
          { tiers: [{ ...tier, priceCoins: 99 }] },
          { tiers: [{ ...tier, name: " " }] },
          { tiers: [tier, tier, tier, tier] },
          { tiers: [] },
          {},
          "",
        ];
      },
    },
    {
      endpoint: "GET /api/studio/projects",
      before: putBack,
      paths: ["/api/studio/projects"],
    },
    {
      endpoint: "GET /api/studio/projects/$id",
      before: putBack,
      paths: (world) =>
        projectIds(world).map((id) => `/api/studio/projects/${id}`),
    },
    {
      endpoint: "GET /api/studio/projects/$id/versions",
      before: putBack,
      paths: (world) =>
        projectIds(world).map((id) => `/api/studio/projects/${id}/versions`),
    },
    {
      endpoint: "GET /api/studio/projects/$id/versions/$versionId",
      before: putBack,
      paths: (world) => {
        const { at } = own(world);
        return projectIds(world).flatMap((id) =>
          [at("v1"), "none", "x".repeat(65)].map(
            (version) => `/api/studio/projects/${id}/versions/${version}`,
          ),
        );
      },
    },
    {
      endpoint: "POST /api/studio/projects",
      paths: ["/api/studio/projects"],
      before: putBack,
      rows: projectRows,
      bodies: (world) => {
        const { at } = own(world);
        const body = (id: string, data: unknown = project(id)) => ({
          id,
          name: " New ",
          data,
        });
        return [
          body(at("new")),
          body(at("one")),
          body(at("theirs")),
          body(at("new"), project(at("other"))),
          body(at("new"), project(at("new"), { bpm: 19 })),
          body(at("new"), project(at("new"), { timeSignature: [4] })),
          body(at("new"), project(at("new"), { clips: [] })),
          body(at("new"), project(at("new"), { tracks: [{}] })),
          body("no.such"),
          {},
        ];
      },
    },
    {
      endpoint: "PUT /api/studio/projects/$id",
      paths: (world) =>
        projectIds(world).map((id) => `/api/studio/projects/${id}`),
      before: putBack,
      rows: projectRows,
      bodies: (world) => {
        const { at } = own(world);
        const data = project(at("one"), { masterVolume: 1 });
        return [
          { name: "Saved", data, baseRevision: 3 },
          { name: "Saved", data, baseRevision: 2 },
          { name: "Saved", data, baseRevision: 0 },
          { name: "Saved", data },
        ];
      },
    },
    {
      endpoint: "DELETE /api/studio/projects/$id",
      paths: (world) =>
        projectIds(world).map((id) => `/api/studio/projects/${id}`),
      before: putBack,
      rows: projectRows,
      bodies: [""],
    },
    {
      endpoint: "POST /api/studio/projects/$id/versions/$versionId/restore",
      paths: (world) => {
        const { at } = own(world);
        return [at("one"), at("theirs"), "no.such"].flatMap((id) =>
          [at("v0"), at("v1"), "none"].map(
            (version) =>
              `/api/studio/projects/${id}/versions/${version}/restore`,
          ),
        );
      },
      before: putBack,
      rows: projectRows,
      bodies: [{ baseRevision: 3 }, { baseRevision: 1 }, {}],
    },
    {
      endpoint: "GET /api/studio/shares",
      before: putBack,
      paths: ["/api/studio/shares"],
    },
    {
      endpoint: "POST /api/studio/shares",
      paths: ["/api/studio/shares"],
      before: putBack,
      rows: ({ ids }) => [
        {
          // The token and the id are new with each run.
          text: `select "userId", "projectId", name, data, "sizeBytes", "trackCount", "missingSamples", "openCount",
            "revokedAt" from studio_project_share where "userId" = any($1) order by "userId", name`,
          values: [[ids.member, ids.other, ids.admin]],
        },
      ],
      // Only the token of the answer differs between two calls.
      unstable: ["token"],
      bodies: (world) => {
        const { at } = own(world);
        return [
          { projectId: at("one") },
          { projectId: at("theirs") },
          { projectId: at("none") },
          { projectId: "no.such" },
          {},
        ];
      },
    },
    {
      endpoint: "GET /api/studio/shares/$token",
      before: putBack,
      paths: (world) =>
        tokens(world).map((token) => `/api/studio/shares/${token}`),
    },
    {
      endpoint: "DELETE /api/studio/shares/$token",
      paths: (world) =>
        tokens(world).map((token) => `/api/studio/shares/${token}`),
      before: putBack,
      rows: ({ ids }) => [
        {
          text: `select id, data, "revokedAt" from studio_project_share where "userId" = any($1) order by id`,
          values: [[ids.member, ids.other, ids.banned]],
        },
      ],
      bodies: [""],
    },
    {
      endpoint: "GET /api/studio/challenges",
      paths: ["/api/studio/challenges"],
    },
    {
      endpoint: "GET /api/studio/challenges/$id",
      paths: (world) =>
        ["coming", "open", "voting", "over", "none"].map(
          (name) => `/api/studio/challenges/${own(world).at(name)}`,
        ),
    },
    {
      endpoint: "POST /api/studio/challenges/$id/vote",
      paths: (world) =>
        ["open", "voting", "none"].map(
          (name) => `/api/studio/challenges/${own(world).at(name)}/vote`,
        ),
      before: async (world) => {
        const { at } = own(world);
        await world.db.query(
          `delete from studio_challenge_vote where "challengeId" = $1`,
          [at("voting")],
        );
        await world.db.query(
          `update studio_challenge_entry set "voteCount" = 3 where id = $1`,
          [at("v1")],
        );
        await insert(world.db, "studio_challenge_vote", [
          {
            challengeId: at("voting"),
            voterId: world.ids.admin,
            entryId: at("v2"),
          },
        ]);
      },
      rows: (world) => [
        {
          text: `select "voterId", "entryId" from studio_challenge_vote where "challengeId" = $1 order by "voterId"`,
          values: [own(world).at("voting")],
        },
        {
          text: `select id, "voteCount" from studio_challenge_entry where "challengeId" = $1 order by id`,
          values: [own(world).at("voting")],
        },
      ],
      bodies: (world) => {
        const { at } = own(world);
        return [
          { entryId: at("v1") },
          { entryId: at("v2") },
          { entryId: at("e1") },
          { entryId: "none" },
          { entryId: "" },
          {},
        ];
      },
    },
  ],
};
