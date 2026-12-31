/**
 * Med Schools: one school's page (detail, facts, secondaries, flows, release times) and what a member reads about their
 * own applications (chances, cohort, rolling, overlap). The rows sit on either side of each floor: a figure of three
 * people or contributors and one of two, a group of five similar members and one of four.
 */
import type { Case, World } from "./cases";
import { insert } from "./insert";

export interface Names {
  at: (name: string) => string;
  cycle: number;
}

/** A school with pages of its own in `data/medschools`, where its links come from. */
const REAL = "alabama";
const BASE = "/api/medschools";
const DAY = 86_400_000;
const daysAgo = (n: number) =>
  new Date(Date.now() - n * DAY).toISOString().slice(0, 10);

export async function seedReads({ db, ids }: World, { at, cycle }: Names) {
  const stamp = new Date().toISOString();
  const day = (month: number, date: number, year = cycle - 1) =>
    `${year}-${String(month).padStart(2, "0")}-${String(date).padStart(2, "0")}`;

  const school = (name: string, title: string, more = {}) => ({
    id: at(name),
    slug: at(name),
    name: title,
    shortName: title.slice(0, 8),
    degree: "MD",
    city: "Durham",
    state: "NC",
    updatedAt: stamp,
    ...more,
  });
  // An earlier seed's: the slug is one.
  await db.query("delete from med_school where slug = $1", [REAL]);
  await insert(db, "med_school", [
    school("d", `Delta ${at("")} School`, {
      state: "TX",
      city: " El Paso ",
      website: "https://delta.example/",
      interviewFormat: "MMI",
      interviewType: "open file",
    }),
    school("e", `éta ${at("")} School`, { state: "AZ" }),
    school("real", `Real ${at("")}`, { slug: REAL, state: "AL" }),
  ]);

  // The school's page.
  const alias = (name: string, source: string, sourceKey: string) => ({
    id: at(name),
    schoolId: at("a"),
    source,
    sourceKey,
  });
  await insert(db, "med_school_alias", [
    alias("al1", "CYCLETRACK", `Zeta A&M (${at("")}) é`),
    alias("al2", "ADMIT", at("admit bad")),
    alias("al3", "ADMIT", at("admit-key")),
    alias("al4", "SDN", `summary:12/${at("zeta")}`),
    alias("al5", "SDN", at("forum-name")),
    alias("al6", "SDN", `summary:a b/${at("zeta2")}`),
    alias("al7", "RMH", at("ours")),
  ]);
  const thread = (threadId: number, cycleYear: number, archive: boolean) => ({
    threadId,
    slug: at(`thread-${threadId}`),
    schoolId: at("a"),
    cycleYear,
    degree: "MD",
    archive,
    updatedAt: stamp,
  });
  const base = Math.floor(Math.random() * 1_000_000) * 10;
  await insert(db, "med_sdn_thread", [
    thread(base + 1, cycle - 1, false),
    thread(base + 2, cycle, true),
    thread(base + 3, cycle, false),
  ]);
  let n = 0;
  const stat = (more: Record<string, unknown>) => ({
    id: at(`st${(n += 1)}`),
    schoolId: at("a"),
    source: "CYCLETRACK",
    residence: "GLOBAL",
    program: "REG",
    cycleYear: cycle,
    gpaMedian: 3.7,
    mcatMedian: 511,
    ...more,
  });
  await insert(db, "med_school_stats", [
    stat({ gpaLow: 3, gpaHigh: 4, interviewToAcceptancePct: 33.333 }),
    stat({ cycleYear: cycle - 1, mcatMedian: 500 }),
    stat({ residence: "IN_STATE", contributors: 2 }),
    stat({ residence: "OUT_OF_STATE", contributors: 3, researchHours: 0.1 }),
    stat({ program: "PHD", residence: "IN_STATE", contributors: null }),
    stat({ source: "RMH", contributors: 2 }),
    stat({ source: "RMH", program: "PHD", contributors: 3 }),
    stat({ source: "ADMIT", cycleYear: cycle - 2, mcatMedian: 501 }),
    stat({ source: "ADMIT", cycleYear: cycle - 1, mcatMedian: 502 }),
    stat({ source: "ADMIT", cycleYear: cycle - 1, program: null }),
    stat({ source: "ADMIT", residence: "IN_STATE", contributors: 1 }),
  ]);
  const feedback = Array.from({ length: 12 }, (_, i) => `Said "${i}" é`);
  const profile = (
    name: string,
    source: string,
    inStateCount: number | null,
    outOfStateCount: number | null,
  ) => ({
    id: at(name),
    schoolId: at("a"),
    source,
    format: "MMI",
    avgDifficulty: 3.5,
    avgStress: 2,
    interviewCount: 41,
    inStateCount,
    outOfStateCount,
    feedbackPositive: feedback,
    feedbackNegative: [],
    feedbackBefore: null,
    fetchedAt: stamp,
  });
  await insert(db, "med_interview_profile", [
    profile("p1", "SDN", 3, 2),
    profile("p2", "ADMIT", 3, 3),
    profile("p3", "CYCLETRACK", null, 50),
  ]);
  const question = (name: string, votes: number | null, updatedAt: string) => ({
    id: at(name),
    schoolId: at("a"),
    text: `Why here? ${name}`,
    source: "SDN",
    votes,
    cycleYear: votes === null ? null : cycle,
    dedupeHash: at(name),
    updatedAt,
  });
  await insert(db, "med_interview_question", [
    question("que1", null, day(9, 3)),
    question("que2", 5, day(9, 1)),
    question("que3", 5, day(9, 2)),
    question("que4", 9, day(9, 1)),
    question("que5", null, day(9, 4)),
  ]);

  // The facts.
  let f = 0;
  const fact = (more: Record<string, unknown>) => ({
    id: at(`f${(f += 1)}`),
    schoolId: at("a"),
    program: "REG",
    cycleYear: cycle,
    source: "AAMC_MSAR_REPORT",
    sourceUrl: "https://example.org/report",
    sourceLabel: "Report",
    checkedOn: day(9, 5),
    reportId: 6996,
    ...more,
  });
  const figure = (
    kind: string,
    year: number,
    json: Record<string, unknown>,
    more: Record<string, unknown> = {},
  ) =>
    fact({
      kind,
      cycleYear: year,
      source: "SCHOOL_PROFILE",
      reportId: null,
      valueJson: {
        text: "517",
        label: `Class of ${year}`,
        evidence: "It says 517",
        ...json,
      },
      ...more,
    });
  const phd = (
    kind: string,
    source: string,
    valueText: string,
    more: Record<string, unknown> = {},
  ) =>
    fact({
      kind,
      source,
      valueText,
      program: "PHD",
      cycleYear: 0,
      reportId: null,
      ...more,
    });
  await insert(db, "med_school_fact", [
    fact({ kind: "DEBT_AVERAGE", reportId: 7061, valueNum: 200000.5 }),
    fact({ kind: "ACCEPTS_CANADIAN", valueText: "NO", page: 3, note: "é" }),
    fact({ kind: "ACCEPTS_DACA", valueText: "YES", valueJson: { text: "Y" } }),
    fact({ kind: "ACCEPTS_INTERNATIONAL", valueJson: { text: 4 } }),
    fact({ kind: "ACCEPTS_OUT_OF_STATE", reportId: null }),
    fact({ kind: "NO_SUCH_KIND" }),
    fact({ kind: "HOME_HOSPITALS", valueText: "stray" }),
    fact({ kind: "AOA_CHAPTER", source: "ADMIT", reportId: null }),
    fact({ kind: "DACA_DETAILS", source: "ADMIT" }),
    fact({ kind: "MCAT_LATEST", reportId: 1, valueText: `${cycle}-09` }),
    phd("MDPHD_PROGRAM", "SCHOOL_PAGE", "YES", {
      valueJson: { name: "Medical Scientist" },
    }),
    phd("MDPHD_TIMELINE", "SCHOOL_PAGE", "2-4-2", {
      valueNum: 8,
      note: "Two, four, two",
      valueJson: {
        phases: [
          { phase: "preclinical", years: 2, label: "Basics" },
          { phase: "research", years: "4", label: "Lab" },
          { phase: "nonsense", years: 1, label: "No" },
          { phase: "clinical", years: 1.5 },
          { phase: "other", label: "Month" },
        ],
      },
    }),
    phd("MSTP_T32", "NIH_REPORTER", "LISTED", {
      valueNum: 2025,
      valueJson: { grant: "T32GM000000" },
    }),
    phd("MDPHD_PROGRAM", "SCHOOL_PAGE", "NO", { schoolId: at("b") }),
    phd("MSTP_T32", "NIH_REPORTER", "LISTED", { schoolId: at("b") }),
    phd("MSTP_T32", "NIH_REPORTER", "NOT_LISTED", { schoolId: at("c") }),
    figure("PROFILE_MCAT_MEDIAN", 2025, { order: 2 }, { valueNum: 517 }),
    figure("PROFILE_GPA_MEDIAN", 2025, { order: 1, text: "3.89" }),
    figure("PROFILE_OTHER", 2025, { qualifier: "incl. MD/PhD" }),
    figure("PROFILE_OTHER#2", 2025, { order: 2 }, { program: "PHD" }),
    figure("PROFILE_OTHER#1", 2025, {}),
    figure("PROFILE_NOTHING", 2025, {}),
    figure("PROFILE_APPLICANTS", 2025, { evidence: "" }),
    figure("PROFILE_APPLICANTS", 2024, { text: "" }, { valueText: "7,412" }),
    figure("PROFILE_APPLICANTS", 0, { label: "Current class", order: 1 }),
    figure("PROFILE_INTERVIEWED", 2025, {}, { checkedOn: day(10, 1) }),
  ]);

  // The secondary prompts.
  const prompt = (
    name: string,
    owner: string,
    text: string,
    themes: string[] | null,
    program = "REG",
  ) => ({
    id: at(name),
    schoolId: at(owner),
    program,
    key: at(name),
    text,
    themes,
    themesVersion: 1,
    updatedAt: stamp,
  });
  await insert(db, "med_secondary_prompt", [
    prompt("s1", "a", "Why do you want to attend our school?", ["why-school"]),
    prompt(
      "s2",
      "a",
      "Describe a challenging situation you faced and what you learned.",
      ["growth", "challenge", "no-such"],
    ),
    prompt(
      "s3",
      "a",
      "Describe a challenge you have faced, and what you learned from it.",
      ["challenge"],
    ),
    prompt("s4", "a", "Éloge of service in underserved communities", [
      "service",
    ]),
    prompt("s5", "a", "eta: tell us about research you have done", null),
    prompt("s6", "a", "Is there anything else we should know?", []),
    prompt("s7", "a", "Zeal for leadership and team work", ["leadership"]),
    prompt("s8", "a", "An older question nobody sees", ["other"]),
    prompt("s9", "a", "Why MD-PhD training for a career?", ["research"], "PHD"),
    prompt("s10", "b", "Why are you applying to this program?", ["why-school"]),
    prompt("s11", "b", "What did you do in your gap year?", ["gap-year"]),
    prompt("s12", "d", "éclair research question", ["research"]),
    prompt("s13", "d", "Eclair research question", ["research"]),
    prompt("s14", "closed", "A closed school asks", ["service"]),
  ]);
  let o = 0;
  const seen = (
    name: string,
    year: number,
    source = "ADMIT",
    more: Record<string, unknown> = {},
  ) => ({
    id: at(`ob${(o += 1)}`),
    promptId: at(name),
    cycleYear: year,
    source,
    lastCheckedAt: `${day(9, (o % 25) + 1)}T01:02:03.456`,
    ...more,
  });
  await insert(db, "med_secondary_observation", [
    seen("s1", cycle, "SDN", { limitKind: "CHARS", limitValue: 900 }),
    seen("s1", cycle, "SCHOOL", {
      limitKind: "WORDS",
      limitValue: 250,
      sourceRef: "https://school.example/essays",
    }),
    seen("s1", cycle - 1, "ADMIT", { optional: true }),
    seen("s2", cycle - 1, "ADMIT"),
    seen("s3", cycle, "ADMIT", { limitKind: "WORDS", limitValue: 500 }),
    seen("s4", cycle, "ADMIT", { optional: true }),
    seen("s5", cycle, "SDN", {
      sourceRef: "https://forums.studentdoctor.net/threads/x.1/",
    }),
    seen("s6", cycle - 1, "SDN"),
    seen("s7", cycle - 1, "SCHOOL", {
      sourceRef: "https://school.example/old",
    }),
    seen("s8", cycle - 2, "ADMIT"),
    seen("s8", cycle + 1, "ADMIT"),
    seen("s9", cycle, "ADMIT", { limitKind: "WORDS", limitValue: 100 }),
    seen("s10", cycle - 1, "ADMIT", { limitKind: "WORDS", limitValue: 300 }),
    seen("s11", cycle - 2, "ADMIT"),
    seen("s12", cycle, "ADMIT"),
    seen("s13", cycle, "ADMIT", { limitKind: "WORDS", limitValue: 150 }),
    seen("s14", cycle, "ADMIT"),
  ]);
  const check = (name: string, source: string, status: string, year = 0) => ({
    id: at(`ch-${name}-${source}`),
    schoolId: at(name),
    source,
    checkedAt: `${day(9, 7, cycle - 1 - year)}T00:00:00`,
    status,
    promptCount: 3,
  });
  await insert(db, "med_secondary_check", [
    check("a", "ADMIT", "OK"),
    check("a", "SDN", "UNAVAILABLE"),
    check("b", "ADMIT", "OK", 1),
  ]);
  const policy = (name: string, program: string, rolling: boolean) => ({
    id: at(`pol-${name}-${program}`),
    schoolId: at(name),
    program,
    rolling,
    evidence: `We ${rolling ? "do" : "do not"} admit "rolling"`,
    url: "https://school.example/admissions",
    checkedOn: day(8, 2),
  });
  await insert(db, "med_school_admissions_policy", [
    policy("a", "PHD", false),
    policy("a", "REG", true),
    policy("b", "PHD", true),
    policy("c", "REG", false),
    policy("closed", "REG", true),
  ]);
  await insert(
    db,
    "med_secondary_turnaround",
    ["PHD", "REG"].map((program) => ({
      id: at(`turn-${program}`),
      schoolId: at("a"),
      program,
      asOf: day(9, 9),
      members: 23,
      p25Days: 4,
      medianDays: 9,
      p75Days: 21,
    })),
  );

  // The members' flows. Of school a: 23 (shown as 20), 22 of whom also went to b, three to c, two to d (hidden).
  // School b has many, c exactly three, e two (nothing). Weeks and outcomes of two people stay hidden.
  const events: Record<string, unknown>[] = [];
  const person = (i: number) => at(`h${String(i).padStart(2, "0")}`);
  const did = (
    i: number,
    name: string,
    eventType: string,
    occurredAt: string,
    program: string | null = "REG",
    year = cycle,
  ) =>
    events.push({
      id: at(`ev${events.length}`),
      personHash: person(i),
      schoolId: at(name),
      cycleYear: year,
      program,
      eventType,
      occurredAt,
    });
  for (let i = 0; i < 23; i += 1) {
    const week = i < 12 ? 7 : i < 21 ? 14 : 28;
    did(i, "a", "INTERVIEW", `${day(9, week + (i % 3))}T23:59:59`);
    if (i < 22) did(i, "b", "INTERVIEW", `${day(9, 10 + (i % 9))}T00:00:00`);
    if (i < 3) did(i, "c", "INTERVIEW", `${day(10, 2 + i)}T12:00:00`);
    if (i < 2) did(i, "d", "INTERVIEW", `${day(10, 2)}T12:00:00`);
    if (i < 4) did(i, "closed", "INTERVIEW", `${day(10, 2)}T12:00:00`);
    if (i < 9) did(i, "a", "ACCEPTANCE", `${day(11, 2)}T12:00:00`);
    if (i < 5) did(i, "a", "WAITLIST", `${day(11, 2)}T12:00:00`);
    if (i >= 9 && i < 11) did(i, "a", "REJECTION", `${day(11, 3)}T12:00:00`);
    if (i >= 11 && i < 16) did(i, "a", "WITHDRAWN", `${day(11, 3)}T12:00:00`);
    if (i >= 16 && i < 20) {
      did(i, "a", "REJECTION", `${day(11, 3)}T12:00:00`);
      did(i, "a", "WAITLIST", `${day(12, 3)}T12:00:00`);
    }
  }
  // Exactly five close to the reader at d, beside the two above; at e four close and two who are not.
  for (let i = 30; i < 33; i += 1)
    did(i, "d", "INTERVIEW", `${day(9, 20)}T12:00:00`, "PHD");
  for (let i = 40; i < 46; i += 1)
    did(i, "e", "INTERVIEW", `${day(9, 20)}T12:00:00`, null);
  // Forty who score alike, so that thirty of them are picked by the pseudonym.
  for (let i = 50; i < 90; i += 1) {
    did(i, "real", "INTERVIEW", `${day(9, 1 + (i % 4) * 7)}T12:00:00`);
    if (i % 2) did(i, "c", "INTERVIEW", `${day(9, 25)}T12:00:00`);
  }
  for (let i = 90; i < 93; i += 1)
    did(
      i,
      "a",
      "INTERVIEW",
      `${day(9, 2, cycle - 2)}T12:00:00`,
      "REG",
      cycle - 1,
    );
  await insert(db, "med_admit_person_event", events);
  const figures = (i: number, gpa: number | null, mcat: number | null) => ({
    personHash: person(i),
    program: i % 2 ? "REG" : null,
    cycleYear: cycle,
    gpa,
    mcat,
    profile: {},
  });
  await insert(db, "med_admit_person_profile", [
    ...Array.from({ length: 23 }, (_, i) =>
      figures(i, 3 + (i % 10) / 10, 500 + (i % 15)),
    ),
    ...[30, 31, 32].map((i) => figures(i, 3.8, 512)),
    ...[40, 41].map((i) => figures(i, 3.8, 512)),
    ...[44, 45].map((i) => figures(i, 2, 480)),
  ]);

  // The reader's applications, further on, and the admin's.
  const step = (app: string, type: string, date: string) => ({
    id: at(`step-${app}-${type}`),
    applicationId: at(app),
    type,
    date,
    updatedAt: stamp,
  });
  await insert(db, "med_tracker_cycle", [
    {
      id: at("tc-admin"),
      userId: ids.admin,
      cycleYear: cycle,
      updatedAt: stamp,
    },
  ]);
  await insert(
    db,
    "med_tracker_application",
    ["a", "b", "c", "d", "e", "real"].map((name, i) => ({
      id: at(`adm-${name}`),
      cycleId: at("tc-admin"),
      schoolId: at(name),
      program: name === "d" ? "PHD" : "REG",
      createdAt: `${day(7, 9 - i)}T00:00:00`,
    })),
  );
  await insert(db, "med_tracker_milestone", [
    step("app-b", "SECONDARY_SUBMITTED", daysAgo(40)),
    step("app-c", "COMPLETE", daysAgo(-5)),
    step("adm-a", "COMPLETE", daysAgo(20)),
    step("adm-b", "COMPLETE", daysAgo(9)),
    step("adm-c", "COMPLETE", daysAgo(30)),
    step("adm-d", "COMPLETE", daysAgo(100)),
    step("adm-e", "COMPLETE", daysAgo(3)),
    step("adm-e", "REJECTION", daysAgo(1)),
    step("adm-real", "INTERVIEW", day(9, 15)),
  ]);
  const curve = (
    name: string,
    program: string,
    members: number,
    maxDay: number,
    value: unknown,
  ) => ({
    id: at(`cv-${name}-${program}`),
    schoolId: at(name),
    program,
    asOf: day(9, 30),
    members,
    invited: 12,
    maxDay,
    curve: value,
  });
  const steps = {
    t: [7, 21, 35, 49, 70, 98, 140],
    s: [0.95, 0.83, 0.71, 0.52, 0.4, 0.21, 0.013],
    n: [40, 38, 31, 27, 20, 14, 11],
  };
  await insert(db, "med_wait_curve", [
    curve("a", "REG", 37, 154, steps),
    curve("b", "REG", 20, 182, { t: steps.t, s: steps.s }),
    curve("c", "REG", 25, 70, { t: [7], s: "broken" }),
    curve("d", "PHD", 101, 98, steps),
  ]);

  // Results arriving: habits, a spread and too few, over three cycles.
  let seed = 7;
  const random = (below: number) => {
    seed = (seed * 48271) % 2147483647;
    return seed % below;
  };
  const arrivals: Record<string, unknown>[] = [];
  const arrive = (
    name: string,
    eventType: string,
    minuteUtc: number,
    year = cycle,
    source = "ADMIT",
  ) => {
    const when = new Date(
      Date.UTC(year - 1, 8, 1 + random(25), 0, 0, 13) + minuteUtc * 60_000,
    );
    arrivals.push({
      id: at(`ar${arrivals.length}`),
      schoolId: at(name),
      cycleYear: year,
      program: random(5) === 0 ? null : random(4) === 0 ? "PHD" : "REG",
      eventType,
      occurredAt: when.toISOString(),
      source,
      dedupeHash: at(`ar${arrivals.length}`),
    });
  };
  for (const name of ["d", "e", "real"]) {
    for (let i = 0; i < 60; i += 1)
      arrive(name, "SECONDARY", 14 * 60 + random(50), cycle - (i % 3));
    for (let i = 0; i < 25; i += 1)
      arrive(name, "ACCEPTANCE", 21 * 60 + random(20), cycle, "SDN");
    for (let i = 0; i < 25; i += 1)
      arrive(name, "ACCEPTANCE", 16 * 60 + random(90), cycle - 1);
    for (let i = 0; i < 40; i += 1) arrive(name, "WAITLIST", random(1440));
    for (let i = 0; i < 9; i += 1) arrive(name, "HOLD", 900 + random(3));
    for (let i = 0; i < 31; i += 1)
      arrive(name, "REJECTION", 7 * 60 - 15 + random(30));
    for (let i = 0; i < 14; i += 1) arrive(name, "INTERVIEW", random(200) * 7);
  }
  await insert(db, "med_cycle_event", arrivals);
}

export function readCases(
  { at, cycle }: Names,
  reset: (world: World) => Promise<void>,
): Case[] {
  const page = (name: string, part = "") =>
    `${BASE}/schools/${name === "real" ? REAL : at(name)}${part}`;
  const every = (part: string, queries: string[] = [""]) => [
    ...queries.map((query) => `${page("a", part)}${query}`),
    ...["b", "c", "d", "e", "real", "closed"].map((name) => page(name, part)),
    `${BASE}/schools/no-such${part}`,
    `${BASE}/schools/No${part}`,
  ];
  const me = (path: string, queries: string[]) =>
    queries.map((query) => `${BASE}/me/${path}${query}`);
  const own = () =>
    me("secondaries/overlap", [
      "?source=tracker",
      `?source=list&list=${at("l1")}`,
      `?source=list&list=${at("l3")}`,
      `?source=list&list=${at("o1")}`,
      "?source=list&list=none",
      "?source=list",
      "?source=list&list=",
      `?source=list&list=${"x".repeat(65)}`,
      `?source=tracker&list=${at("l1")}`,
      "?source=other",
      "?source=tracker&userId=x",
      "",
    ]);
  return [
    {
      endpoint: "GET /api/medschools/schools/$slug",
      paths: every(""),
    },
    {
      endpoint: "GET /api/medschools/schools/$slug/facts",
      paths: every("/facts"),
    },
    {
      endpoint: "GET /api/medschools/schools/$slug/secondaries",
      paths: every("/secondaries", [
        "",
        "?program=REG",
        "?program=PHD",
        "?program=ALL&x=1",
        "?program=MD",
      ]),
    },
    {
      endpoint: "GET /api/medschools/schools/$slug/flows",
      paths: every("/flows", [
        "",
        `?cycle=${cycle - 1}`,
        "?cycle=2001",
        "?cycle=1999",
        "?cycle=x",
      ]),
    },
    {
      endpoint: "GET /api/medschools/schools/$slug/release-times",
      paths: every("/release-times", [
        "",
        "?program=REG",
        "?program=PHD",
        "?program=x",
      ]),
    },
    {
      endpoint: "GET /api/medschools/me/chances",
      paths: me("chances", [
        "",
        `?school=${at("a")}`,
        `?school=${at("b")}`,
        "?school=no-such",
        "?school=A",
        `?cycle=${cycle}`,
        `?cycle=${cycle - 1}`,
        `?cycle=${cycle - 3}`,
        `?cycle=${cycle - 4}`,
        `?cycle=${cycle + 1}`,
        `?cycle=${cycle + 2}`,
        "?cycle=",
        "?userId=x",
      ]),
    },
    {
      endpoint: "GET /api/medschools/me/cohort",
      // The reader's own figures count: put them back as the seed made them.
      before: reset,
      paths: me("cohort", [
        ...["a", "b", "c", "d", "e", "closed"].map(
          (name) => `?school=${at(name)}`,
        ),
        `?school=${REAL}`,
        `?school=${at("a")}&cycle=${cycle - 1}`,
        `?school=${at("a")}&cycle=1999`,
        "?school=no-such",
        "?school=A",
        "",
        `?school=${at("a")}&userId=x`,
      ]),
    },
    {
      endpoint: "GET /api/medschools/me/rolling",
      before: reset,
      paths: [
        ...own().map((path) => path.replace("secondaries/overlap", "rolling")),
      ],
    },
    {
      endpoint: "GET /api/medschools/me/secondaries/overlap",
      before: reset,
      paths: own(),
    },
  ];
}
