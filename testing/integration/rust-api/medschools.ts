/** Med Schools: the public reads, and what a member keeps of their own (web-rs/crates/api/src/endpoints/med*.rs). */
import type { Domain, World } from "./cases";
import { insert } from "./insert";
import { readCases, seedReads } from "./medschools-reads";

/** Slugs take no capitals, and a database may be seeded twice. */
const tag = Math.random().toString(36).slice(2, 8);
const at = (name: string) => `med-${tag}-${name}`;
const now = () => new Date().toISOString();
/** One moment for every time the rows are put back. */
const YESTERDAY = new Date(Date.now() - 86_400_000).toISOString();
/** The entry year the site is in: it turns on the 1st of June. */
const CYCLE =
  new Date().getUTCFullYear() + (new Date().getUTCMonth() >= 5 ? 1 : 0);
const autumn = (day: number) =>
  `${CYCLE - 1}-09-${String(day).padStart(2, "0")}`;
const slug = (name: string) => at(name);

const WHO = ["member", "other", "admin", "banned"] as const;
const members = (world: World) => WHO.map((name) => world.ids[name]);

/** Every list, preference, stat and request of the readers, as the seed made them. */
async function reset(world: World) {
  const { db, ids } = world;
  const all = members(world);
  for (const table of [
    "med_school_list",
    "med_user_prefs",
    "med_applicant_profile",
    "med_qa_limit_request",
  ])
    await db.query(`delete from ${table} where "userId" = any($1)`, [all]);
  const list = (
    userId: string,
    id: string,
    name: string,
    position: number,
  ) => ({
    id,
    userId,
    name,
    position,
    createdAt: "2025-01-01T00:00:00",
    updatedAt: "2025-01-01T00:00:00",
  });
  await insert(db, "med_school_list", [
    list(ids.member, at("l1"), "My schools", 0),
    list(ids.member, at("l2"), 'Reach "é" 🎓', 1),
    list(ids.member, at("l3"), "Empty", 2),
    list(ids.other, at("o1"), "Theirs", 0),
  ]);
  const item = (
    id: string,
    listId: string,
    school: string,
    position: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(id),
    listId,
    schoolId: at(school),
    program: "ANY",
    position,
    ...more,
  });
  await insert(db, "med_school_list_item", [
    item("i1", at("l1"), "a", 0, { note: "Call them\nsoon" }),
    item("i2", at("l1"), "b", 1, { program: "PHD" }),
    item("i3", at("l1"), "closed", 2, { program: "REG" }),
    item("i4", at("l1"), "a", 3, { program: "REG" }),
    item("i5", at("o1"), "a", 0),
  ]);
  await insert(db, "med_user_prefs", [
    {
      userId: ids.member,
      programFilter: "REG",
      degree: "MD",
      homeState: "NC",
      chartCategories: ["REJECTION", "INTERVIEW"],
      programs: [],
      updatedAt: now(),
    },
    {
      userId: ids.other,
      programFilter: "ALL",
      degree: null,
      homeState: null,
      chartCategories: [],
      programs: ["do", "md"],
      updatedAt: now(),
    },
  ]);
  await insert(db, "med_applicant_profile", [
    {
      userId: ids.member,
      gpaCumulative: 3.85,
      gpaScience: 4,
      gpaPostbacc: null,
      postbaccType: "FORMAL",
      gpaGraduate: 0.1,
      graduateType: "nonsense",
      missions: ["rural", "no-such", "research"],
      publications: 2,
      presentations: null,
      onboardedAt: "2025-02-03T04:05:06",
      updatedAt: now(),
    },
    { userId: ids.admin, missions: [], updatedAt: now() },
  ]);
  await insert(db, "med_mcat_attempt", [
    {
      id: at("m2"),
      profileId: ids.member,
      year: 2024,
      month: 5,
      total: 512,
      position: 1,
    },
    {
      id: at("m1"),
      profileId: ids.member,
      year: 2023,
      month: 1,
      day: 31,
      cpbs: 128,
      cars: 127,
      bbls: 126,
      psbb: 125,
      total: 506,
      position: 0,
    },
  ]);
  await insert(db, "med_applicant_hours", [
    {
      id: at("h1"),
      profileId: ids.member,
      category: "RESEARCH",
      hours: 400,
      note: "bench",
    },
    {
      id: at("h2"),
      profileId: ids.member,
      category: "CLINICAL",
      hours: null,
      note: "é",
    },
  ]);
  await insert(db, "med_applicant_activity", [
    {
      id: at("a2"),
      profileId: ids.member,
      category: "TEACHING",
      title: "Tutor",
      hours: 3,
      position: 1,
    },
    {
      id: at("a1"),
      profileId: ids.member,
      category: "RESEARCH",
      title: 'Lab "x"',
      note: "n",
      position: 0,
    },
  ]);
  const request = (
    id: string,
    userId: string,
    more: Record<string, unknown>,
  ) => ({ id: at(id), userId, note: "please", ...more });
  await insert(db, "med_qa_limit_request", [
    request("q1", ids.member, {
      status: "DECLINED",
      adminNote: "Not yet",
      createdAt: "2020-01-01T00:00:00",
      decidedAt: "2020-01-02T00:00:00",
    }),
    request("q2", ids.other, { status: "PENDING" }),
    request("q3", ids.banned, {
      status: "REVOKED",
      createdAt: "2026-01-01T00:00:00",
      decidedAt: "2026-01-02T00:00:00",
      revokedAt: YESTERDAY,
      revokeNote: "Back to free",
    }),
  ]);
}

const listRows = (world: World) => [
  {
    text: `select "userId", name, position, "updatedAt" > '2025-06-01' as touched from med_school_list
      where "userId" = any($1) order by "userId", position, name`,
    values: [members(world)],
  },
  {
    text: `select l."userId", l.name as list, s.slug, i.program::text, i.position, i.note
      from med_school_list_item i join med_school_list l on l.id = i."listId" join med_school s on s.id = i."schoolId"
      where l."userId" = any($1) order by l."userId", l.position, l.name, i.position, s.slug, i.program`,
    values: [members(world)],
  },
];

const prefsRows = (world: World) => [
  {
    text: `select "userId", "programFilter"::text, degree::text, "homeState", "chartCategories"::text[], programs
      from med_user_prefs where "userId" = any($1) order by "userId"`,
    values: [members(world)],
  },
];

const statsRows = (world: World) => [
  ...prefsRows(world),
  {
    text: `select "userId", "gpaCumulative", "gpaScience", "gpaPostbacc", "postbaccType", "gpaGraduate",
      "graduateType", missions, publications, presentations, "onboardedAt" is null as fresh,
      "onboardedAt" < '2026-01-01' as old from med_applicant_profile where "userId" = any($1) order by "userId"`,
    values: [members(world)],
  },
  {
    text: `select "profileId", year, month, day, total, cpbs, cars, bbls, psbb, position from med_mcat_attempt
      where "profileId" = any($1) order by "profileId", position`,
    values: [members(world)],
  },
  {
    text: `select "profileId", category, hours, note from med_applicant_hours
      where "profileId" = any($1) order by "profileId", category`,
    values: [members(world)],
  },
  {
    text: `select "profileId", category, title, hours, note, position from med_applicant_activity
      where "profileId" = any($1) order by "profileId", position`,
    values: [members(world)],
  },
];

async function seed({ db, ids }: World) {
  const school = (
    name: string,
    title: string,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(name),
    slug: slug(name),
    name: title,
    shortName: title.slice(0, 8),
    degree: "MD",
    city: "Durham",
    state: "NC",
    updatedAt: now(),
    ...more,
  });
  await insert(db, "med_school", [
    school("a", `Zeta ${tag} School`),
    school("b", `alpha ${tag} College`, {
      degree: "DO",
      state: "CA",
      city: "Pomona",
    }),
    school("c", `Émile ${tag} "Q" School`, { state: "NY" }),
    school("closed", `Closed ${tag}`, { active: false }),
  ]);
  await insert(db, "med_cycle", [
    { cycleYear: CYCLE, dayZeroOn: `${CYCLE - 1}-06-01`, dateEstimated: false },
  ]);
  let n = 0;
  const count = (
    school: string,
    date: string,
    count: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(`n${(n += 1)}`),
    schoolId: at(school),
    program: "REG",
    cycleYear: CYCLE,
    date,
    eventType: "INTERVIEW",
    source: "ADMIT",
    count,
    ...more,
  });
  const rmh = (published: number | null, contributors: number | null) => ({
    source: "RMH",
    publishedCount: published,
    publishedContributors: contributors,
  });
  const today = now().slice(0, 10);
  await insert(db, "med_cycle_count", [
    ...[1, 2, 3, 4, 5, 6, 7, 8, 9].map((d) => count("a", autumn(d), 1)),
    count("a", autumn(12), 9),
    count("a", autumn(12), 2, { program: "PHD" }),
    count("a", autumn(12), 40, { source: "CYCLETRACK" }),
    count("a", autumn(3), 50, rmh(4, 4)),
    count("a", autumn(4), 50, rmh(2, 2)),
    count("a", autumn(5), 50, rmh(null, null)),
    count("a", today, 50, rmh(8, 8)),
    count("a", autumn(2), 3, { eventType: "WITHDRAWN" }),
    count("a", autumn(2), 1, { eventType: "HOLD", source: "SDN" }),
    count("a", autumn(2), 6, { eventType: "ACCEPTANCE", source: "SDN" }),
    count("b", autumn(12), 7),
    count("b", autumn(12), 3, rmh(3, 3)),
    count("c", autumn(10), 0),
    count("c", autumn(12), 7, { source: "SDN", program: "PHD" }),
    count("a", `${CYCLE - 2}-10-01`, 5, { cycleYear: CYCLE - 1 }),
    count("a", `${CYCLE - 2}-10-09`, 2, { cycleYear: CYCLE - 1 }),
    count("closed", autumn(12), 90),
  ]);
  const event = (
    name: string,
    school: string,
    occurredAt: string,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(name),
    schoolId: at(school),
    cycleYear: CYCLE,
    program: "REG",
    eventType: "INTERVIEW",
    occurredAt,
    source: "ADMIT",
    dedupeHash: at(name),
    ...more,
  });
  await insert(db, "med_cycle_event", [
    ...Array.from({ length: 14 }, (_, i) =>
      event(
        `e${String(i).padStart(2, "0")}`,
        "a",
        `${autumn(12)}T${String(10 + (i % 6)).padStart(2, "0")}:${String(i * 3).padStart(2, "0")}:42.123`,
        {
          source: i % 2 ? "SDN" : "ADMIT",
          program: i === 3 ? null : i === 4 ? "PHD" : "REG",
        },
      ),
    ),
    event("same-1", "b", `${autumn(12)}T12:00:00`),
    event("same-2", "b", `${autumn(12)}T12:00:00`, { eventType: "SECONDARY" }),
    event("day", "c", `${autumn(12)}T00:00:00`, {
      source: "SDN",
      program: null,
    }),
    event("rmh", "c", `${autumn(12)}T13:00:00`, { source: "RMH" }),
    event("gone", "closed", `${autumn(12)}T14:00:00`),
    event("recent-1", "a", new Date(Date.now() - 3_600_000).toISOString()),
    event("recent-2", "b", new Date(Date.now() - 7_200_000).toISOString(), {
      eventType: "ACCEPTANCE",
      program: null,
    }),
    event("recent-3", "c", new Date(Date.now() - 9_000_000).toISOString(), {
      source: "SDN",
    }),
  ]);
  await insert(db, "med_admit_cycle_total", [
    {
      id: at("t1"),
      schoolId: at("a"),
      cycleYear: CYCLE,
      interviews: 3,
      updatedAt: now(),
    },
    {
      id: at("t2"),
      schoolId: at("b"),
      cycleYear: CYCLE,
      interviews: 300,
      updatedAt: now(),
    },
    {
      id: at("t3"),
      schoolId: at("c"),
      cycleYear: CYCLE,
      interviews: 0,
      updatedAt: now(),
    },
  ]);
  const forecast = (
    name: string,
    school: string,
    more: Record<string, unknown>,
  ) => ({
    id: at(name),
    schoolId: at(school),
    program: "REG",
    cycleYear: CYCLE,
    eventType: "INTERVIEW",
    modelVersion: 1,
    mode: "FULL",
    source: "ADMIT",
    asOf: autumn(9),
    curve: {
      days: [100, 110],
      p10: [8, 10.5],
      p50: [12, 20],
      p90: [20, 30],
    },
    summary: {
      dayZeroOn: `${CYCLE - 1}-06-01`,
      total: { p10: 20, p50: 30.5, p90: 44 },
      halfDay: { p10: 100, p50: 120, p90: 140 },
      basis: [{ cycleYear: CYCLE - 1, source: "ADMIT", weight: 1 }],
    },
    ...more,
  });
  await insert(db, "med_forecast", [
    forecast("f1", "a", {}),
    forecast("f2", "a", { source: "CYCLETRACK", mode: "EARLY" }),
    forecast("f3", "a", { eventType: "ACCEPTANCE", mode: "NONE" }),
    forecast("f4", "b", {
      curve: { days: "broken" },
      summary: { total: null },
    }),
  ]);
  const tracked = {
    id: at("tc"),
    userId: ids.member,
    cycleYear: CYCLE,
    homeState: "NC",
    updatedAt: now(),
  };
  await insert(db, "med_tracker_cycle", [
    tracked,
    {
      ...tracked,
      id: at("tc-old"),
      cycleYear: CYCLE - 1,
      shareAnonymously: true,
    },
  ]);
  await insert(
    db,
    "med_tracker_application",
    ["a", "b", "c", "closed"].map((name) => ({
      id: at(`app-${name}`),
      cycleId: at("tc"),
      schoolId: at(name),
      program: "REG",
      notes: name === "a" ? 'Said "hello"' : null,
    })),
  );
  await insert(
    db,
    "med_tracker_milestone",
    (
      [
        ["1", "INTERVIEW", autumn(20)],
        ["2", "SECONDARY", autumn(2)],
        ["3", "COMPLETE", autumn(20)],
      ] as const
    ).map(([name, type, date]) => ({
      id: at(`ms-${name}`),
      applicationId: at("app-a"),
      type,
      date,
      updatedAt: now(),
    })),
  );
  await reset({ db, ids } as World);
  await seedReads({ db, ids } as World, { at, cycle: CYCLE });
  return {};
}

const BASE = "/api/medschools";
const school = (name: string, part: string) =>
  `${BASE}/schools/${slug(name)}/${part}`;
const wrong = [{}, [], "not json", null, { name: "x", extra: 1 }];
const write = (world: World) => reset(world);
const lists = { before: write, rows: listRows };
const stats = { before: write, rows: statsRows };

export const medschools: Domain = {
  name: "medschools",
  seed,
  cases: [
    {
      endpoint: "GET /api/medschools/me/lists",
      before: write,
      paths: [`${BASE}/me/lists`],
    },
    {
      endpoint: "POST /api/medschools/me/lists",
      ...lists,
      paths: [`${BASE}/me/lists`],
      bodies: [
        { name: "Second choice" },
        { name: "  é\r\n\u0007x  " },
        { name: "   " },
        { name: "x".repeat(61) },
        { name: "🎓".repeat(60) },
        { name: 4 },
        ...wrong,
      ],
    },
    {
      endpoint: "PATCH /api/medschools/me/lists/$id",
      ...lists,
      paths: [
        `${BASE}/me/lists/${at("l1")}`,
        `${BASE}/me/lists/${at("o1")}`,
        `${BASE}/me/lists/none`,
      ],
      bodies: [{ name: "Renamed" }, { name: "\u0000" }, ...wrong],
    },
    {
      endpoint: "DELETE /api/medschools/me/lists/$id",
      ...lists,
      paths: [
        `${BASE}/me/lists/${at("l1")}`,
        `${BASE}/me/lists/${at("l2")}`,
        `${BASE}/me/lists/${at("o1")}`,
        `${BASE}/me/lists/none`,
      ],
    },
    {
      endpoint: "PUT /api/medschools/me/list-order",
      ...lists,
      paths: [`${BASE}/me/list-order`],
      bodies: [
        { ids: [at("l3"), at("l1"), at("l2")] },
        { ids: [at("l3"), at("l1")] },
        { ids: [at("l3"), at("l1"), at("l1")] },
        { ids: [at("l3"), at("l1"), at("o1")] },
        { ids: [] },
        { ids: [""] },
        ...wrong,
      ],
    },
    {
      endpoint: "POST /api/medschools/me/list-items",
      ...lists,
      paths: [`${BASE}/me/list-items`],
      bodies: [
        { schoolSlug: slug("c") },
        { schoolSlug: slug("a") },
        { schoolSlug: slug("a"), program: "PHD" },
        { schoolSlug: slug("c"), listId: at("l2") },
        { schoolSlug: slug("c"), listId: at("o1") },
        { schoolSlug: slug("c"), newListName: "Empty" },
        { schoolSlug: slug("c"), newListName: " Fresh " },
        { schoolSlug: slug("c"), newListName: " " },
        { schoolSlug: slug("c"), newListName: "x", listId: at("l1") },
        { schoolSlug: slug("closed") },
        { schoolSlug: "no-such" },
        { schoolSlug: "Bad Slug" },
        { schoolSlug: slug("c"), program: "MD" },
        ...wrong,
      ],
    },
    {
      endpoint: "PATCH /api/medschools/me/lists/$id/items/$itemId",
      ...lists,
      paths: [
        `${BASE}/me/lists/${at("l1")}/items/${at("i1")}`,
        `${BASE}/me/lists/${at("l1")}/items/${at("i4")}`,
        `${BASE}/me/lists/${at("l1")}/items/${at("i5")}`,
        `${BASE}/me/lists/${at("o1")}/items/${at("i5")}`,
        `${BASE}/me/lists/${at("l2")}/items/${at("i1")}`,
      ],
      bodies: [
        { note: "New\r\nnote" },
        { note: null },
        { note: "   " },
        { note: "x".repeat(501) },
        { program: "REG" },
        { program: "PHD", note: "both" },
        { program: "ANY" },
        {},
        { note: 3 },
        ...wrong,
      ],
    },
    {
      endpoint: "DELETE /api/medschools/me/lists/$id/items/$itemId",
      ...lists,
      paths: [
        `${BASE}/me/lists/${at("l1")}/items/${at("i2")}`,
        `${BASE}/me/lists/${at("l1")}/items/${at("i5")}`,
        `${BASE}/me/lists/${at("o1")}/items/${at("i5")}`,
        `${BASE}/me/lists/none/items/none`,
      ],
    },
    {
      endpoint: "PUT /api/medschools/me/lists/$id/item-order",
      ...lists,
      paths: [
        `${BASE}/me/lists/${at("l1")}/item-order`,
        `${BASE}/me/lists/${at("o1")}/item-order`,
      ],
      bodies: [
        { ids: [at("i4"), at("i3"), at("i2"), at("i1")] },
        { ids: [at("i4"), at("i3"), at("i2")] },
        { ids: [at("i5")] },
        ...wrong,
      ],
    },
    {
      endpoint: "POST /api/medschools/me/lists/import/save",
      ...lists,
      paths: [`${BASE}/me/lists/import/save`],
      bodies: [
        {
          target: { listId: at("l1") },
          items: [
            { slug: slug("a"), program: "ANY" },
            { slug: slug("c"), program: "REG" },
            { slug: slug("c"), program: "REG" },
            { slug: slug("closed"), program: "PHD" },
            { slug: "no-such", program: "ANY" },
          ],
        },
        {
          target: { newList: " Imported " },
          items: [{ slug: slug("b"), program: "ANY" }],
        },
        {
          target: { listId: at("o1") },
          items: [{ slug: slug("b"), program: "ANY" }],
        },
        {
          target: { newList: "  " },
          items: [{ slug: slug("b"), program: "ANY" }],
        },
        {
          target: { listId: at("l1"), newList: "Both" },
          items: [{ slug: slug("b"), program: "ANY" }],
        },
        { target: { newList: "None" }, items: [] },
        { target: { newList: "No program" }, items: [{ slug: slug("b") }] },
        ...wrong,
      ],
    },
    {
      endpoint: "POST /api/medschools/me/list-builder/save",
      ...lists,
      paths: [`${BASE}/me/list-builder/save`],
      bodies: [
        {
          name: " Built ",
          items: [
            { slug: slug("b") },
            { slug: slug("a"), program: "PHD" },
            { slug: slug("b"), program: "ANY" },
            { slug: slug("closed") },
          ],
        },
        { name: "Nothing", items: [{ slug: "no-such" }] },
        { name: "bad\u0007", items: [{ slug: slug("b") }] },
        { name: "Empty", items: [] },
        ...wrong,
      ],
    },
    {
      endpoint: "GET /api/medschools/me/prefs",
      before: write,
      paths: [`${BASE}/me/prefs`],
    },
    {
      endpoint: "PUT /api/medschools/me/prefs",
      before: write,
      rows: prefsRows,
      paths: [`${BASE}/me/prefs`],
      bodies: [
        {
          programs: ["do", "md", "md"],
          homeState: " ca ",
          chartCategories: [],
        },
        {
          programs: ["md", "md-phd", "do", "do-phd"],
          homeState: null,
          chartCategories: ["WAITLIST", "SECONDARY", "WAITLIST"],
        },
        {
          programFilter: "PHD",
          degree: "DO",
          homeState: "",
          chartCategories: [],
        },
        { degree: null, homeState: null, chartCategories: [] },
        { homeState: "ZZ", chartCategories: [] },
        { chartCategories: [] },
        { homeState: null, chartCategories: ["HOLD"] },
        { programs: [], homeState: null, chartCategories: [] },
        { homeState: null, chartCategories: [], userId: "x" },
        ...wrong,
      ],
    },
    {
      endpoint: "GET /api/medschools/me/stats",
      before: write,
      paths: [`${BASE}/me/stats`],
    },
    {
      endpoint: "PUT /api/medschools/me/stats",
      ...stats,
      paths: [`${BASE}/me/stats`],
      bodies: [
        {},
        {
          mcat: [
            {
              year: 2024,
              month: 2,
              day: 29,
              cpbs: 128,
              cars: 128,
              bbls: 128,
              psbb: 128,
            },
            { year: 2025, month: 12, total: 520 },
          ],
          gpa: { cumulative: 3.33, science: null, postbaccType: "INFORMAL" },
          hours: [
            {
              category: "TEACHING",
              hours: 10,
              note: "  ",
              activities: [{ title: " T ", note: "x" }],
            },
            { category: "CLINICAL", activities: [{ title: "C", hours: 2 }] },
          ],
          homeState: "wa",
          missions: ["urban", "urban", "rural"],
          publications: 0,
          presentations: 500,
        },
        { homeState: null },
        { mcat: [{ year: 2023, month: 2, day: 29, total: 500 }] },
        { mcat: [{ year: 2023, month: 2 }] },
        {
          mcat: [
            {
              year: 2023,
              month: 2,
              total: 500,
              cpbs: 128,
              cars: 128,
              bbls: 128,
              psbb: 128,
            },
          ],
        },
        { gpa: { cumulative: 3.333 } },
        { gpa: { cumulative: 4.01 } },
        { hours: [{ category: "RESEARCH" }, { category: "RESEARCH" }] },
        { hours: [{ category: "RESEARCH", hours: 1.5 }] },
        { publications: 501 },
        { userId: "x" },
        "not json",
      ],
    },
    {
      endpoint: "DELETE /api/medschools/me/stats",
      ...stats,
      paths: [`${BASE}/me/stats`],
    },
    {
      endpoint: "PUT /api/medschools/me/stats/onboarding",
      ...stats,
      paths: [`${BASE}/me/stats/onboarding`],
      bodies: [{ state: "skipped" }, { state: "done" }, ...wrong],
    },
    {
      endpoint: "GET /api/medschools/me/qa-limit-request",
      before: write,
      paths: [`${BASE}/me/qa-limit-request`],
    },
    {
      endpoint: "POST /api/medschools/me/qa-limit-request",
      before: write,
      rows: (world) => [
        {
          text: `select "userId", status::text, note, "adminNote" from med_qa_limit_request
            where "userId" = any($1) order by "userId", "createdAt"`,
          values: [members(world)],
        },
      ],
      paths: [`${BASE}/me/qa-limit-request`],
      bodies: [
        {},
        { note: "  I study a lot  " },
        { note: "x".repeat(501) },
        { note: "a\u0007b" },
        { note: null },
        [],
        "not json",
      ],
    },
    {
      endpoint: "GET /api/medschools/me/tracker",
      paths: [
        `${BASE}/me/tracker`,
        `${BASE}/me/tracker?cycle=${CYCLE - 1}`,
        `${BASE}/me/tracker?cycle=2001`,
        `${BASE}/me/tracker?cycle=1999`,
        `${BASE}/me/tracker?cycle=x`,
        `${BASE}/me/tracker?userId=x`,
      ],
    },
    {
      endpoint: "GET /api/medschools/schools",
      paths: [
        "",
        "?degree=DO",
        "?program=PHD",
        "?program=REG&degree=MD",
        "?programs=do,md-phd",
        "?programs=md",
        "?state=NC",
        "?state=NY,CA",
        "?source=admit",
        "?source=cycletrack&unknown=1",
        "?state=ZZ",
        "?state=nc",
        "?programs=md,x",
        "?degree=md",
        `?q=${"x".repeat(81)}`,
        "?q=",
      ].map((query) => `${BASE}/schools${query}`),
      // A search by name is Node's, which matches with typos and acronyms.
      nodes: () => [`${BASE}/schools?q=zeta`, `${BASE}/schools?q=%20Emile%20`],
    },
    {
      endpoint: "GET /api/medschools/today",
      paths: [
        "",
        "?program=REG",
        "?program=PHD",
        "?degree=DO",
        "?degree=MD&program=ALL",
        "?program=x",
      ].map((query) => `${BASE}/today${query}`),
    },
    {
      endpoint: "GET /api/medschools/live",
      // The moment of the request, which is also in the body's tag.
      unstable: ["asOf"],
      paths: (world) => {
        const cursor = Buffer.from(
          `${Date.parse(`${autumn(12)}T12:00:00Z`)}.med-${tag}-same-2`,
        ).toString("base64url");
        void world;
        return [
          "",
          "?limit=3",
          `?limit=3&cursor=${cursor}`,
          "?type=ACCEPTANCE",
          "?types=acceptance,SECONDARY",
          "?program=NONE",
          "?program=PHD",
          "?degree=DO",
          `?school=${slug("a")}&limit=5`,
          "?programs=do",
          "?programs=md,md-phd,do,do-phd",
          "?programs=md-phd&degree=DO",
          "?state=CA,NY",
          `?schools=${slug("b")},${slug("a")},no-such`,
          "?limit=0",
          "?limit=101",
          "?cursor=!!",
          "?cursor=eHl6",
          "?type=OTHER",
          "?types=a1",
          "?school=A",
          "?q=%20%20",
        ].map((query) => `${BASE}/live${query}`);
      },
    },
    {
      endpoint: "GET /api/medschools/live/summary",
      // The moment of the request, and a day before it.
      unstable: ["asOf", "since"],
      paths: [
        "",
        "?programs=md",
        "?state=NC",
        `?schools=${slug("b")}`,
        "?programs=x",
      ].map((query) => `${BASE}/live/summary${query}`),
    },
    {
      endpoint: "GET /api/medschools/schools/$slug/activity",
      // Node sums the sources of a total in the order the rows come.
      anyOrder: ["sources"],
      paths: [
        ...[
          "",
          "?program=REG",
          "?program=PHD",
          "?source=admit",
          "?source=cycletrack",
          `?cycle=${CYCLE - 1}`,
          "?cycle=1999",
          "?program=x",
        ].map((query) => `${school("a", "activity")}${query}`),
        school("b", "activity"),
        school("closed", "activity"),
        `${BASE}/schools/no-such/activity`,
        `${BASE}/schools/No/activity`,
      ],
    },
    {
      endpoint: "GET /api/medschools/schools/$slug/history",
      paths: [
        ...[
          "",
          "?program=PHD",
          "?type=ACCEPTANCE",
          "?type=SECONDARY",
          "?type=HOLD",
        ].map((query) => `${school("a", "history")}${query}`),
        school("closed", "history"),
      ],
    },
    {
      endpoint: "GET /api/medschools/schools/$slug/forecast",
      paths: [
        ...[
          "",
          "?source=cycletrack",
          "?source=admit",
          "?type=ACCEPTANCE",
          "?type=WAITLIST",
          "?program=PHD",
        ].map((query) => `${school("a", "forecast")}${query}`),
        school("b", "forecast"),
        school("c", "forecast"),
        school("closed", "forecast"),
      ],
    },
    {
      endpoint: "GET /api/medschools/schools/$slug/arrivals",
      paths: [
        ...["", "?program=REG", "?program=PHD", "?type=SECONDARY"].map(
          (query) => `${school("a", "arrivals")}${query}`,
        ),
        school("b", "arrivals"),
        school("closed", "arrivals"),
      ],
    },
    ...readCases({ at, cycle: CYCLE }, reset),
  ],
};
