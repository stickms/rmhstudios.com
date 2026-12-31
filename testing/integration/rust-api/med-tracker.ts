/** Writing a tracker, and the anonymous events shared from it (web-rs/crates/api/src/endpoints/med_tracker.rs). */
import { createHmac } from "node:crypto";
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const tag = Math.random().toString(36).slice(2, 8);
const at = (name: string) => `trk-${tag}-${name}`;
/** The entry year the site is in: it turns on the 1st of June. */
const CYCLE =
  new Date().getUTCFullYear() + (new Date().getUTCMonth() >= 5 ? 1 : 0);
// Two years that are over, so that no date of them is in the future. Only the import's cases use them too, and put
// their own rows back before each request. The newer years hold what the other Med Schools cases read.
const YEAR = CYCLE - 2;
const FULL = CYCLE - 3;
const autumn = (day: number, year = YEAR) =>
  `${year - 1}-09-${String(day).padStart(2, "0")}`;
const FILLERS = Array.from({ length: 60 }, (_, i) => `f${i}`);
/** What both servers were started with (scripts/web-rs/machine.sh). Without it they refuse to share, alike. */
const SECRET = process.env.MEDSCHOOLS_DEDUPE_SECRET;

const WHO = ["member", "other", "admin", "banned"] as const;
const members = (world: World) => WHO.map((name) => world.ids[name]);
const schools = () => ["a", "b", "c", "closed", ...FILLERS].map(at);
const hash = (milestone: string) =>
  createHmac("sha256", SECRET!)
    .update(`RMH:milestone:${milestone}`)
    .digest("hex");

async function reset(world: World) {
  const { db, ids } = world;
  // `member` is old enough to share and `other` is not.
  await db.query(
    `update "user" set "createdAt" = now() - interval '30 days' where id = $1`,
    [ids.member],
  );
  await db.query(`update "user" set "createdAt" = now() where id = $1`, [
    ids.other,
  ]);
  await db.query(
    'delete from med_tracker_cycle where "userId" = any($1) and "cycleYear" = any($2)',
    [members(world), [YEAR, FULL]],
  );
  await db.query(
    'delete from med_tracker_application where "schoolId" = any($1)',
    [schools()],
  );
  for (const table of ["med_cycle_event", "med_cycle_count"])
    await db.query(`delete from ${table} where "schoolId" = any($1)`, [
      schools(),
    ]);
  await db.query("delete from med_school_list where id = any($1)", [
    ["l1", "full", "empty", "theirs"].map(at),
  ]);

  const then = "2025-01-01T00:00:00";
  const cycle = (
    name: string,
    userId: string,
    cycleYear: number,
    shares: boolean,
  ) => ({
    id: at(name),
    userId,
    cycleYear,
    homeState: "NC",
    shareAnonymously: shares,
    everShared: shares,
    updatedAt: then,
  });
  await insert(db, "med_tracker_cycle", [
    cycle("mine", ids.member, YEAR, true),
    cycle("full", ids.member, FULL, false),
    cycle("theirs", ids.other, YEAR, true),
  ]);
  const app = (
    name: string,
    cycleName: string,
    school: string,
    program = "REG",
  ) => ({
    id: at(name),
    cycleId: at(cycleName),
    schoolId: at(school),
    program,
    notes: name === "app-a" ? 'Said "hello"' : null,
  });
  await insert(db, "med_tracker_application", [
    app("app-a", "mine", "a"),
    app("app-b", "mine", "b", "PHD"),
    app("app-s", "theirs", "a"),
    ...FILLERS.map((name) => app(`app-${name}`, "full", name)),
  ]);
  const milestone = (
    id: string,
    application: string,
    type: string,
    date: string,
  ) => ({
    id: at(id),
    applicationId: at(application),
    type,
    date,
    updatedAt: then,
  });
  await insert(db, "med_tracker_milestone", [
    milestone("m1", "app-a", "INTERVIEW", autumn(20)),
    milestone("m2", "app-a", "COMPLETE", autumn(4)),
    // Shared and with no event yet, which the next writing makes.
    milestone("m3", "app-a", "SECONDARY", autumn(2)),
    milestone("m4", "app-b", "ACCEPTANCE", autumn(20)),
    milestone("m5", "app-s", "INTERVIEW", autumn(20)),
    milestone("m6", "app-f0", "INTERVIEW", autumn(20, FULL)),
  ]);

  if (SECRET) {
    const event = (
      milestoneId: string,
      school: string,
      eventType: string,
      program = "REG",
    ) => ({
      id: at(`e-${milestoneId}`),
      schoolId: at(school),
      cycleYear: YEAR,
      program,
      eventType,
      occurredAt: `${autumn(20)}T00:00:00`,
      ingestedAt: `${autumn(20)}T00:00:00`,
      source: "RMH",
      dedupeHash: hash(at(milestoneId)),
    });
    await insert(db, "med_cycle_event", [
      event("m1", "a", "INTERVIEW"),
      event("m4", "b", "ACCEPTANCE", "PHD"),
      event("m5", "a", "INTERVIEW"),
    ]);
    const count = (
      id: string,
      school: string,
      eventType: string,
      n: number,
      program = "REG",
    ) => ({
      id: at(id),
      schoolId: at(school),
      program,
      cycleYear: YEAR,
      date: autumn(20),
      eventType,
      source: "RMH",
      count: n,
      contributors: n,
      publishedCount: 1,
      publishedContributors: 1,
    });
    await insert(db, "med_cycle_count", [
      count("n1", "a", "INTERVIEW", 2),
      count("n2", "b", "ACCEPTANCE", 1, "PHD"),
    ]);
  }

  const list = (name: string, userId: string, position: number) => ({
    id: at(name),
    userId,
    name,
    position,
    createdAt: then,
    updatedAt: then,
  });
  await insert(db, "med_school_list", [
    list("l1", ids.member, 10),
    list("full", ids.member, 11),
    list("empty", ids.member, 12),
    list("theirs", ids.other, 10),
  ]);
  const item = (
    id: string,
    listName: string,
    school: string,
    position: number,
    program = "ANY",
  ) => ({
    id: at(id),
    listId: at(listName),
    schoolId: at(school),
    program,
    position,
  });
  await insert(db, "med_school_list_item", [
    item("i1", "l1", "a", 0),
    item("i2", "l1", "a", 1, "PHD"),
    item("i3", "l1", "a", 2, "REG"),
    item("i4", "l1", "c", 3, "REG"),
    item("i5", "l1", "closed", 4),
    item("i6", "full", "a", 0),
    item("i7", "full", "f0", 1),
    item("i8", "theirs", "b", 0),
  ]);
}

async function seed({ db, ids }: World) {
  await insert(
    db,
    "med_school",
    ["a", "b", "c", "closed", ...FILLERS].map((name) => ({
      id: at(name),
      slug: at(name),
      name: `Tracker ${tag} ${name}`,
      shortName: name,
      degree: "MD",
      city: "Durham",
      state: "NC",
      // The fillers are in no list of schools.
      active: ["a", "b", "c"].includes(name),
      updatedAt: new Date().toISOString(),
    })),
  );
  await reset({ db, ids } as World);
  return {};
}

/** Every row a write may touch. No new id is shown: an event is told by whose milestone its hash is of. */
function rows(world: World) {
  const key = Buffer.alloc(64);
  key.write(SECRET ?? "");
  const pad = (byte: number) => Buffer.from(key.map((k) => k ^ byte));
  return [
    {
      text: `select "userId", "cycleYear", "homeState", "shareAnonymously", "everShared",
          "updatedAt" > '2025-01-02' as touched from med_tracker_cycle
        where "userId" = any($1) and "cycleYear" = any($2) order by 1, 2`,
      values: [members(world), [YEAR, FULL]],
    },
    {
      text: `select c."userId", c."cycleYear", a."schoolId", a.program::text, a.notes, m.type::text, m.date::text,
          m."updatedAt" > '2025-01-02' as touched
        from med_tracker_cycle c join med_tracker_application a on a."cycleId" = c.id
        left join med_tracker_milestone m on m."applicationId" = a.id
        where c."userId" = any($1) and a."schoolId" = any($2) order by 1, 2, 3, 4, 6`,
      values: [members(world), schools()],
    },
    {
      // The HMAC-SHA256 of `RMH:milestone:<id>`, by the database.
      text: `select e."schoolId", e."cycleYear", e.program::text, e."eventType"::text, e."occurredAt", e."ingestedAt",
          e.source::text, e."inState", w."userId", w.type, w.day
        from med_cycle_event e left join lateral (
          select c."userId", m.type::text as type, m.date::text as day
          from med_tracker_milestone m join med_tracker_application a on a.id = m."applicationId"
          join med_tracker_cycle c on c.id = a."cycleId"
          where a."schoolId" = e."schoolId" and e."dedupeHash" =
            encode(sha256($3::bytea || sha256($2::bytea || convert_to('RMH:milestone:' || m.id, 'UTF8'))), 'hex')
        ) w on true
        where e."schoolId" = any($1) order by 1, 2, 3, 4, 5, 9, 10`,
      values: [schools(), pad(0x36), pad(0x5c)],
    },
    {
      text: `select "schoolId", program::text, "cycleYear", "eventType"::text, date::text, count, contributors,
          "publishedCount", "publishedContributors", source::text
        from med_cycle_count where "schoolId" = any($1) order by 1, 2, 3, 4, 5`,
      values: [schools()],
    },
  ];
}

const BASE = "/api/medschools/me";
const application = (name: string) =>
  `${BASE}/tracker/applications/${at(name)}`;
const milestone = (name: string, type: string) =>
  `${application(name)}/milestones/${type}`;
const wrong = [{}, [], "not json", null];
const write = { before: reset, rows };

const cases: Case[] = [
  {
    endpoint: "PUT /api/medschools/me/tracker/cycle",
    ...write,
    paths: [`${BASE}/tracker/cycle`],
    bodies: [
      // Sharing off, which erases; on; with a state; on where it was off.
      { cycleYear: YEAR, shareAnonymously: false },
      { cycleYear: YEAR, shareAnonymously: true },
      { cycleYear: FULL, shareAnonymously: true, homeState: " ca " },
      { cycleYear: CYCLE + 1, shareAnonymously: false, homeState: null },
      { cycleYear: YEAR, shareAnonymously: false, homeState: "" },
      { cycleYear: YEAR, shareAnonymously: true, homeState: "ZZ" },
      { cycleYear: YEAR, shareAnonymously: true, homeState: "x".repeat(9) },
      { cycleYear: CYCLE - 4, shareAnonymously: false },
      { cycleYear: CYCLE + 2, shareAnonymously: false },
      { cycleYear: YEAR + 0.5, shareAnonymously: false },
      { cycleYear: String(YEAR), shareAnonymously: false },
      { cycleYear: YEAR },
      { cycleYear: YEAR, shareAnonymously: "yes" },
      { cycleYear: YEAR, shareAnonymously: false, userId: "x" },
      ...wrong,
    ],
  },
  {
    endpoint: "DELETE /api/medschools/me/tracker/cycle",
    ...write,
    paths: [
      `?cycleYear=${YEAR}`,
      `?cycleYear=${FULL}`,
      "?cycleYear=2001",
      "?cycleYear=1999",
      "?cycleYear=x",
      "?cycleYear=",
      "",
      `?cycleYear=${YEAR}&userId=x`,
    ].map((query) => `${BASE}/tracker/cycle${query}`),
  },
  {
    endpoint: "POST /api/medschools/me/tracker/applications",
    ...write,
    paths: [`${BASE}/tracker/applications`],
    bodies: [
      { cycleYear: YEAR, schoolSlug: at("c"), program: "REG" },
      { cycleYear: YEAR, schoolSlug: at("a"), program: "REG" },
      { cycleYear: FULL, schoolSlug: at("a"), program: "REG" },
      { cycleYear: CYCLE + 1, schoolSlug: at("a"), program: "PHD" },
      { cycleYear: YEAR, schoolSlug: at("closed"), program: "REG" },
      { cycleYear: YEAR, schoolSlug: "no-such", program: "REG" },
      { cycleYear: YEAR, schoolSlug: "Bad Slug", program: "REG" },
      { cycleYear: YEAR, schoolSlug: at("c"), program: "ANY" },
      {
        cycleYear: YEAR,
        schoolSlug: at("c"),
        program: "REG",
        cycleId: at("theirs"),
      },
      ...wrong,
    ],
  },
  {
    endpoint: "PATCH /api/medschools/me/tracker/applications/$id",
    ...write,
    paths: [
      application("app-a"),
      application("app-s"),
      `${BASE}/tracker/applications/none`,
    ],
    bodies: [
      { notes: "  é\r\n\u0007x  " },
      { notes: null },
      { notes: "   " },
      { notes: "🎓".repeat(1000) },
      { notes: "x".repeat(1001) },
      { notes: " ".repeat(4065) },
      { notes: 4 },
      { notes: "x", program: "PHD" },
      ...wrong,
    ],
  },
  {
    endpoint: "DELETE /api/medschools/me/tracker/applications/$id",
    ...write,
    paths: [
      application("app-a"),
      application("app-b"),
      application("app-s"),
      application("app-f0"),
      `${BASE}/tracker/applications/none`,
    ],
  },
  {
    endpoint:
      "PUT /api/medschools/me/tracker/applications/$id/milestones/$type",
    ...write,
    paths: [
      milestone("app-a", "INTERVIEW"),
      milestone("app-a", "WAITLIST"),
      milestone("app-a", "SUBMITTED"),
      milestone("app-s", "INTERVIEW"),
      milestone("app-f1", "HOLD"),
      milestone("app-b", "ACCEPTANCE"),
      `${BASE}/tracker/applications/none/milestones/HOLD`,
      milestone("app-a", "OTHER"),
      milestone("app-a", "interview"),
    ],
    bodies: [
      { date: autumn(3) },
      // Another day, which moves the event from one cell to another.
      { date: autumn(20) },
      { date: `${YEAR - 1}-04-30` },
      { date: `${YEAR - 1}-09-31` },
      { date: `${YEAR - 1}-05-01` },
      { date: `${YEAR}-08-31` },
      { date: `${YEAR}-09-01` },
      { date: "2099-01-01" },
      { date: "2026-1-01" },
      { date: `${autumn(3)}\n` },
      { date: 3 },
      { date: autumn(3), type: "HOLD" },
      ...wrong,
    ],
  },
  {
    endpoint:
      "DELETE /api/medschools/me/tracker/applications/$id/milestones/$type",
    ...write,
    paths: [
      milestone("app-a", "INTERVIEW"),
      milestone("app-a", "COMPLETE"),
      milestone("app-a", "HOLD"),
      milestone("app-b", "ACCEPTANCE"),
      milestone("app-s", "INTERVIEW"),
      `${BASE}/tracker/applications/none/milestones/HOLD`,
      milestone("app-a", "OTHER"),
    ],
  },
  {
    endpoint: "POST /api/medschools/me/lists/$id/add-to-tracker",
    ...write,
    paths: ["l1", "full", "empty", "theirs", "none"].map(
      (name) => `${BASE}/lists/${at(name)}/add-to-tracker`,
    ),
    bodies: [
      { cycleYear: YEAR },
      { cycleYear: FULL },
      {},
      { cycleYear: CYCLE + 1 },
      { cycleYear: CYCLE - 4 },
      { cycleYear: null },
      { cycleYear: YEAR, userId: "x" },
      ...wrong,
    ],
  },
];

export const medTracker: Domain = { name: "med-tracker", seed, cases };
