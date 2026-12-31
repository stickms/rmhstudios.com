/**
 * Writes `cases.json`: what `lib/elections/{calendar,summary,alerts}.ts` answer, for the Rust tests beside it.
 *
 *   pnpm exec tsx web-rs/crates/ui/src/calc/elections/cases.ts
 */
import { writeFileSync } from "node:fs";
import {
  countdownTo,
  currentCycle,
  cycleOptions,
  parseDay,
  phaseOf,
} from "@/lib/elections/calendar";
import { shouldAlert, type AlertPrefs } from "@/lib/elections/alerts";
import { buildFacts, headline } from "@/lib/elections/summary";
import { watchByClosing } from "@/lib/elections/watch";
import { minutesOfET } from "@/components/elections/site/MareyChart";
import type { ElectionEvent } from "@/lib/elections/events";
import type { ElectionSnapshot } from "@/lib/elections/types";

const moments = [
  "2024-03-10T06:59:59Z",
  "2024-11-05T04:59:59Z",
  "2024-11-05T05:00:00Z",
  "2024-11-06T05:00:00Z",
  "2024-11-27T04:59:59Z",
  "2024-11-27T05:00:00Z",
  "2026-01-01T00:00:00Z",
  "2026-11-03T12:00:00Z",
  "2026-12-31T23:59:59Z",
  "2027-06-15T12:00:00Z",
  "2028-11-07T23:00:00Z",
  "2032-11-02T03:00:00Z",
];
const raws = [
  "2026",
  "2028",
  "2027",
  "2018",
  "2100",
  "2102",
  "2026-11-03",
  "2026-11-04",
  "2028-11-07",
  "2026-02-31",
  "2026-03-08",
  "2026-03-09",
  "2026-11-01",
  "2026-11-02",
  "2006-04-02",
  "2006-10-29",
  "2006-10-30",
  "1999-01-01",
  "2024-02-29",
  "2025-02-29",
  "abc",
  "",
  "2026-1-3",
  "20261103",
];
const dates = [
  "2024-11-05",
  "2026-03-08",
  "2026-03-09",
  "2026-11-01",
  "2026-11-02",
  "2028-11-07",
  "2032-11-02",
  "2006-10-29",
  "2006-04-03",
];

const calendar = {
  parse: raws.map((raw) => {
    const c = parseDay(raw);
    return {
      raw,
      cycle: c
        ? {
            year: c.year,
            kind: c.kind,
            date: c.date,
            title: c.title,
            shortTitle: c.shortTitle,
          }
        : null,
    };
  }),
  now: moments.map((at) => ({
    at: Date.parse(at),
    current: currentCycle(new Date(at)).date,
    options: cycleOptions(new Date(at)).map((c) => c.date),
    phases: dates.map((d) => [
      d,
      phaseOf(d, new Date(at)),
      countdownTo(d, new Date(at)).days,
    ]),
  })),
};

const race = (status: string, flipped = false) => ({
  status,
  flipped,
  candidates: [],
  office: "senate",
  label: "x",
});
const chamber = (
  office: string,
  seatsUp: number,
  dem: number,
  gop: number,
) => ({
  office,
  seatsUp,
  seats: { DEM: dem, GOP: gop, OTH: 0 },
});
const chambers = {
  senate: chamber("senate", 33, 45, 40),
  governor: chamber("governor", 11, 20, 25),
  house: chamber("house", 435, 100, 101),
  president: chamber("president", 538, 0, 0),
};
const many = [...Array(15)].map(() => race("called", true));
const snapshots = [
  { live: false, races: [], chambers: {} },
  { live: false, races: [race("upcoming")], chambers },
  { live: false, races: [race("upcoming"), race("upcoming")], chambers: {} },
  { live: true, races: [race("called"), race("counting"), ...many], chambers },
  {
    live: true,
    races: [race("counting")],
    chambers: { governor: chambers.governor },
  },
];
const summary = snapshots.map((snapshot) => {
  const f = buildFacts(snapshot as unknown as ElectionSnapshot);
  return {
    snapshot,
    total: f.racesTotal,
    called: f.racesCalled,
    counting: f.racesCounting,
    flips: f.flips.length,
    headline: headline(snapshot as unknown as ElectionSnapshot),
  };
});

const prefs: AlertPrefs[] = [
  { major: true, calls: false, states: [], sound: false },
  { major: false, calls: true, states: [], sound: false },
  { major: false, calls: false, states: ["PA"], sound: false },
  { major: false, calls: false, states: [], sound: true },
];
const events = (
  ["call", "flip", "lead-change", "polls-closed", "clinch", "news"] as const
).flatMap((kind) =>
  [1, 3].flatMap((importance) =>
    [undefined, "PA", "GA"].map((state) => ({
      id: "x",
      kind,
      importance,
      state,
      text: "",
    })),
  ),
);
const alerts = prefs.map((p) => ({
  prefs: p,
  events: events.map((e) => ({
    event: e,
    alert: shouldAlert(e as unknown as ElectionEvent, p),
  })),
}));

const closings = {
  PA: { iso: "2026-11-04T01:00:00.000Z", displayET: "8 p.m." },
  OH: { iso: "2026-11-04T00:30:00.000Z", displayET: "7:30 p.m." },
  NH: { iso: "2026-11-04T01:00:00.000Z", displayET: "8 p.m." },
};
const contests = ["tossup", "lean-dem", "lean-rep", "solid-dem", null].flatMap(
  (rating, i) =>
    ["president", "senate", "house", "governor"].flatMap((office, j) =>
      ["PA", "OH", "NH", "TX"].map((state, k) => ({
        id: `${i}-${j}-${k}`,
        office,
        state,
        rating,
        candidates: [],
        status: (i + j + k) % 5 === 0 ? "called" : "counting",
        label: `${office} · ${state}-${(i * 7 + k) % 12}`,
      })),
    ),
);
const watch = {
  closings,
  races: contests,
  groups: watchByClosing(
    { races: contests, pollClosings: closings } as unknown as ElectionSnapshot,
    new Date(0),
  ).map((g) => ({
    iso: g.iso,
    display: g.displayET,
    races: g.races.map((r) => r.id),
  })),
};
const clocks = [
  "7 p.m.",
  "7:30 p.m.",
  "12 a.m.",
  "12 p.m.",
  "1 a.m.",
  "11 P.M.",
  "8pm",
  "midnight",
  "at 9 p.m. sharp",
  "",
].map((raw) => [raw, minutesOfET(raw)]);

writeFileSync(
  new URL("./cases.json", import.meta.url),
  JSON.stringify({ calendar, summary, alerts, watch, clocks }) + "\n",
);
