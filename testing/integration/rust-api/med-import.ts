/** Saving a tracker import (web-rs/crates/api/src/endpoints/med_import.rs). */
import type { Domain, World } from "./cases";
import { insert } from "./insert";

const tag = Math.random().toString(36).slice(2, 8);
const at = (name: string) => `imp-${tag}-${name}`;
/** The entry year the site is in: it turns on the 1st of June. */
const CYCLE =
  new Date().getUTCFullYear() + (new Date().getUTCMonth() >= 5 ? 1 : 0);
// Two years no other seed of these readers touches, both over, so that no date of them is in the future.
const YEAR = CYCLE - 2;
const FULL = CYCLE - 3;
const autumn = (day: number, year = YEAR) =>
  `${year - 1}-09-${String(day).padStart(2, "0")}`;
/** Inactive schools that fill a cycle to one short of its cap. */
const FILLERS = Array.from({ length: 59 }, (_, i) => `f${i}`);

const WHO = ["member", "other", "admin", "banned"] as const;
const members = (world: World) => WHO.map((name) => world.ids[name]);
const schools = () => ["a", "b", "c", "closed", ...FILLERS].map(at);

async function reset(world: World) {
  const { db, ids } = world;
  await db.query(
    'delete from med_tracker_cycle where "userId" = any($1) and "cycleYear" = any($2)',
    [members(world), [YEAR, FULL]],
  );
  for (const table of ["med_cycle_event", "med_cycle_count"])
    await db.query(`delete from ${table} where "schoolId" = any($1)`, [
      schools(),
    ]);
  const then = "2025-01-01T00:00:00";
  const cycle = (
    name: string,
    userId: string,
    cycleYear: number,
    shareAnonymously = false,
  ) => ({
    id: at(name),
    userId,
    cycleYear,
    homeState: null,
    shareAnonymously,
    everShared: shareAnonymously,
    updatedAt: then,
  });
  await insert(db, "med_tracker_cycle", [
    cycle("mine", ids.member, YEAR),
    cycle("full", ids.member, FULL),
    cycle("shared", ids.other, YEAR, true),
  ]);
  const app = (name: string, cycleName: string, school: string) => ({
    id: at(name),
    cycleId: at(cycleName),
    schoolId: at(school),
    program: "REG",
  });
  await insert(db, "med_tracker_application", [
    app("app-a", "mine", "a"),
    app("app-s", "shared", "a"),
    ...FILLERS.map((name) => app(`app-${name}`, "full", name)),
  ]);
  await insert(db, "med_tracker_milestone", [
    {
      id: at("m1"),
      applicationId: at("app-a"),
      type: "INTERVIEW",
      date: autumn(20),
      updatedAt: then,
    },
    {
      id: at("m2"),
      applicationId: at("app-s"),
      type: "INTERVIEW",
      date: autumn(20),
      updatedAt: then,
    },
  ]);
}

async function seed({ db, ids }: World) {
  await insert(
    db,
    "med_school",
    ["a", "b", "c", "closed", ...FILLERS].map((name) => ({
      id: at(name),
      slug: at(name),
      name: `Import ${tag} ${name}`,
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

const date = (type: string, on: string, overwrite = false) => ({
  type,
  date: on,
  overwrite,
});
const row = (school: string, milestones: unknown[], program = "REG") => ({
  slug: at(school),
  program,
  milestones,
});
const body = (rows: unknown[], cycleYear: unknown = YEAR) => ({
  cycleYear,
  rows,
});
const one = [date("INTERVIEW", autumn(3))];

export const medImport: Domain = {
  name: "med-import",
  seed,
  cases: [
    {
      endpoint: "POST /api/medschools/me/tracker/import/save",
      before: reset,
      paths: ["/api/medschools/me/tracker/import/save"],
      bodies: [
        // Unchanged, a conflict, a new date and a new school.
        body([
          row("a", [
            date("INTERVIEW", autumn(20)),
            date("SECONDARY", autumn(2)),
            date("COMPLETE", autumn(4)),
          ]),
          row("b", one, "PHD"),
        ]),
        body([row("a", [date("INTERVIEW", autumn(21))])]),
        body([row("a", [date("INTERVIEW", autumn(21), true)])]),
        // One school named twice, a date named twice.
        body([
          row("b", one),
          row("b", [
            date("INTERVIEW", autumn(9), true),
            date("ACCEPTANCE", autumn(9)),
          ]),
        ]),
        // Before the window, no day of the calendar, after it, a school that is closed and one that is not there.
        body([
          row("b", [
            date("SUBMITTED", `${YEAR - 1}-04-30`),
            date("COMPLETE", `${YEAR - 1}-09-31`),
            date("HOLD", `${YEAR}-09-01`),
          ]),
          row("closed", one),
          row("nothing", one),
          row("c", [
            date("SECONDARY", `${YEAR - 1}-05-01`),
            date("REJECTION", `${YEAR}-08-31`),
          ]),
        ]),
        body([row("b", [date("HOLD", "2099-01-01")])]),
        // The cap, and an import of a full cycle that would add nothing.
        body(
          [
            row("a", [date("INTERVIEW", autumn(3, FULL))]),
            row("b", [date("HOLD", autumn(3, FULL))]),
          ],
          FULL,
        ),
        body([row("a", [date("INTERVIEW", autumn(3, FULL))])], FULL),
        body(
          [
            row("a", [date("INTERVIEW", "2001-01-01")]),
            row("b", [date("HOLD", "2001-01-01")]),
          ],
          FULL,
        ),
        // Every way to be wrong.
        body([row("a", one)], CYCLE - 4),
        body([row("a", one)], CYCLE + 2),
        body([row("a", one)], YEAR + 0.5),
        body([row("a", one)], String(YEAR)),
        body([]),
        body(Array.from({ length: 61 }, () => row("a", one))),
        body([row("a", [])]),
        body([
          row(
            "a",
            Array.from({ length: 12 }, () => one[0]),
          ),
        ]),
        body([row("a", one, "ANY")]),
        body([row("a", [date("OTHER", autumn(3))])]),
        body([row("a", [date("HOLD", "2026-1-01")])]),
        body([row("a", [{ type: "HOLD", date: autumn(3) }])]),
        body([row("a", [{ ...one[0], extra: 1 }])]),
        body([{ ...row("a", one), cycleId: at("shared") }]),
        body([{ slug: "No Such", program: "REG", milestones: one }]),
        { ...body([row("a", one)]), userId: "x" },
        {},
        [],
        "not json",
        null,
      ],
      rows: (world) => [
        {
          text: `select "userId", "cycleYear", "homeState", "shareAnonymously", "everShared" from med_tracker_cycle
            where "userId" = any($1) and "cycleYear" = any($2) order by 1, 2`,
          values: [members(world), [YEAR, FULL]],
        },
        {
          text: `select c."userId", c."cycleYear", a."schoolId", a.program::text, a.notes, m.type::text,
              m.date::text, m."updatedAt" > '2025-01-02' as touched
            from med_tracker_cycle c join med_tracker_application a on a."cycleId" = c.id
            left join med_tracker_milestone m on m."applicationId" = a.id
            where c."userId" = any($1) and c."cycleYear" = any($2) order by 1, 2, 3, 4, 6`,
          values: [members(world), [YEAR, FULL]],
        },
        // Neither server's ids nor hashes: both are made of what is random.
        {
          text: `select "schoolId", "cycleYear", program::text, "eventType"::text, "occurredAt", "ingestedAt",
              source::text, "inState" from med_cycle_event where "schoolId" = any($1) order by 1, 2, 3, 4, 5`,
          values: [schools()],
        },
        {
          text: `select "schoolId", program::text, "cycleYear", "eventType"::text, date, count, contributors,
              source::text from med_cycle_count where "schoolId" = any($1) order by 1, 2, 3, 4, 5`,
          values: [schools()],
        },
      ],
    },
  ],
};
