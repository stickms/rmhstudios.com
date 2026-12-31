import type { Domain, World } from "./cases";
import { club, clubId, clubSlug } from "./club";
import { insert } from "./insert";

const questions = [
  {
    id: "q1",
    prompt: 'One "of" two 👍',
    kind: "single",
    options: [
      { id: "q1o1", label: "A" },
      { id: "q1o2", label: "B" },
    ],
  },
  {
    id: "q2",
    prompt: "Any",
    kind: "multi",
    options: [
      { id: "q2o1", label: "C" },
      { id: "q2o2", label: "D" },
    ],
  },
];

/** The clubs `census` (one census open), `censusfull` (closed, with five) and `censusfew` (closed, with four). */
const NAMES = ["census", "censusfull", "censusfew"];
const at = (world: World, name: string) => clubId(world, `${name}-c`);
const base = (world: World, name: string) =>
  `/api/communities/${clubSlug(world, name)}/census`;

async function reset(world: World) {
  const { db, ids } = world;
  await db.query(`delete from community_census where "communityId" = any($1)`, [
    NAMES.flatMap((n) => [clubId(world, n), clubId(world, `${n}shut`)]),
  ]);
  await db.query(
    `delete from community_census_participant where "censusId" = any($1)`,
    [NAMES.map((n) => at(world, n))],
  );
  await db.query(
    `delete from community_census_tally where "censusId" = any($1)`,
    [NAMES.map((n) => at(world, n))],
  );
  await db.query(`delete from community_mod_action where "communityId" = $1`, [
    clubId(world, "census"),
  ]);
  await insert(
    db,
    "community_census",
    NAMES.map((name, i) => ({
      id: at(world, name),
      communityId: clubId(world, name),
      title: `Census ${name}`,
      description: i ? null : "Who & why",
      questions,
      closedAt: i ? "2026-01-02T00:00:00" : null,
      responseCount: [1, 7, 4][i],
      createdById: ids.member,
    })),
  );
  await insert(db, "community_census_participant", [
    { censusId: at(world, "census"), userId: ids.admin },
  ]);
  await insert(
    db,
    "community_census_tally",
    [
      ["q1", "q1o1", 2],
      ["q1", "q1o2", 5],
      ["q2", "q2o2", 3],
    ].map(([questionId, optionId, count]) => ({
      censusId: at(world, "censusfull"),
      questionId,
      optionId,
      count,
    })),
  );
}

const rows = (world: World) => [
  {
    text: `select title, description, questions, "closesAt", "closedAt" is null as open, "responseCount", "createdById"
      from community_census where "communityId" = $1 order by title, "createdById"`,
    values: [clubId(world, "census")],
  },
  {
    text: `select "userId" from community_census_participant where "censusId" = $1 order by 1`,
    values: [at(world, "census")],
  },
  {
    text: `select "questionId", "optionId", count from community_census_tally where "censusId" = $1 order by 1, 2`,
    values: [at(world, "census")],
  },
  {
    text: `select "actorId", action, "targetType", "targetId", detail from community_mod_action
      where "communityId" = $1 order by id`,
    values: [clubId(world, "census")],
  },
];

const all = (q1: string[], q2: string[]) => ({
  answers: [
    { questionId: "q1", optionIds: q1 },
    { questionId: "q2", optionIds: q2 },
  ],
});

export const census: Domain = {
  name: "census",
  async seed(world) {
    for (const name of NAMES) await club(world, name);
    await reset(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/communities/$slug/census",
      paths: (world) =>
        [...NAMES, "censusshut", "none"].map((name) => base(world, name)),
    },
    {
      endpoint: "POST /api/communities/$slug/census",
      // The first club has a census open (409), the second none that is.
      paths: (world) =>
        ["censusfull", "census", "none"].map((name) => base(world, name)),
      bodies: [
        {
          title: " New ",
          description: "",
          questions: [
            { prompt: "p", kind: "multi", options: [" x ", "y"], more: 1 },
          ],
        },
        {
          title: "Later",
          questions: [{ prompt: "p", kind: "single", options: ["x", "y"] }],
          closesAt: "2099-01-02T03:04:05.678Z",
        },
        {
          title: "Past",
          questions: [{ prompt: "p", kind: "single", options: ["x", "y"] }],
          closesAt: "2020-01-02T03:04:05Z",
        },
        {},
        "{",
        { title: "" },
        { title: "t", questions: [] },
        { title: "t", questions: [{ prompt: "p", kind: "no", options: [] }] },
        {
          title: "t",
          questions: [{ prompt: "p", kind: "multi", options: ["x"] }],
        },
        { title: "t", description: 4 },
      ],
      before: reset,
      rows: (world) => [
        ...rows(world),
        {
          text: `select title, description, questions from community_census where "communityId" = $1 order by title`,
          values: [clubId(world, "censusfull")],
        },
      ],
    },
    {
      endpoint: "POST /api/communities/$slug/census/$id/answer",
      paths: (world) =>
        [...NAMES, "none"].map(
          (name) => `${base(world, name)}/${at(world, name)}/answer`,
        ),
      bodies: [
        all(["q1o1"], ["q2o1", "q2o2", "q2o1"]),
        all(["q1o1", "q1o2"], ["q2o1"]),
        all(["nope"], ["q2o1"]),
        { answers: [{ questionId: "q1", optionIds: ["q1o1"] }] },
        { answers: [] },
        { answers: [{ questionId: "x".repeat(25), optionIds: ["a"] }] },
        {},
      ],
      before: reset,
      rows,
      atOnce: true,
    },
    {
      endpoint: "POST /api/communities/$slug/census/$id/close",
      paths: (world) =>
        [...NAMES, "none"].map(
          (name) => `${base(world, name)}/${at(world, name)}/close`,
        ),
      before: reset,
      rows,
    },
  ],
};
