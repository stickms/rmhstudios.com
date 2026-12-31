import type { Case, Domain, World } from "./cases";
import { insertAll as insert } from "./batch";
import { people } from "./rows";

const DAY = 86_400_000;
/** Noon of the day the rows were made, which all moments are counted from. */
const base = (world: World) => Number(world.seeded.ladderBase);
const at = (world: World, days: number, ms = 0) => new Date(base(world) + days * DAY + ms).toISOString();
const dayOf = (world: World, days: number) => at(world, days).slice(0, 10);

const id = (world: World, name: string) => `${world.ids.member.slice(0, 32)}-ld-${name}`;
/** A member who is no reader: a referral from them, a request by them. */
const stranger = (world: World) => id(world, "stranger");
const owners = (world: World) => [...Object.values(world.ids), stranger(world)];

const CATALOGUE = ["acme", "globex", "initech"];
const JOBS: [string, string, Record<string, unknown>][] = [
  ["a", "acme", { title: "Summer Analyst, 2027", city: "New York", state: "NY", payMinAnnual: 90000, payMaxAnnual: 110000, payCurrency: "USD", applicationDeadline: 20 }],
  ["b", "globex", { title: '=SUM("x", 1); \\ new\nline', city: "Boston", programType: "new_grad", sourcePlatform: "lever" }],
  ["c", "initech", { title: "Engineer", state: "CA", payMinAnnual: 0, payMaxAnnual: 5 }],
  ...Array.from({ length: 8 }, (_, n): [string, string, Record<string, unknown>] => [
    `m${n}`,
    CATALOGUE[n % 3]!,
    { title: `Role ${n}` },
  ]),
];

/** The member's applications: the job, the status, days ago applied, and its moves. */
const APPLICATIONS: [string, string, number | null, [string, string, number][], Record<string, unknown>?][] = [
  ["a", "applied", 60, [["not_applied", "applied", -60]], { referralName: " Kim ", followUpDate: 5, notes: '=1+1, "quoted"\nline' }],
  ["b", "interviewing", 40, [["not_applied", "applied", -40], ["applied", "interviewing", -20]], { interviewDates: [3, 4] }],
  ["c", "offer", 80, [["applied", "final_round", -30], ["final_round", "offer", -10]]],
  ["m0", "rejected", 70, [["applied", "rejected", -68]]],
  ["m1", "applied", 100, []],
  ["m2", "offer", 30, [["applied", "offer", -2]]],
  ["m3", "withdrawn", null, []],
  ["m4", "planning", null, []],
  ["m5", "applied", null, [["planning", "applied", -35]], { referralName: "  " }],
  ["m6", "offer", 10, []],
  ["own1", "applied", 22, [], { resumeVersion: "typed.pdf" }],
];

/**
 * An admin who has the most jobs and offers anybody keeps, and one application more. Every write of theirs on these is
 * refused, so they are written once.
 */
async function fill(world: World) {
  const { db, ids } = world;
  await insert(db, "ladder_company", [
    { id: id(world, "full-co"), name: "Full", normalizedName: `own:${ids.admin}:full`, ownerId: ids.admin, industry: "Other", firmType: "other", enabled: false, createdAt: at(world, -90) },
  ]);
  await insert(
    db,
    "ladder_job",
    Array.from({ length: 300 }, (_, n) => ({
      id: id(world, `full${n}`),
      companyId: id(world, "full-co"),
      ownerId: ids.admin,
      title: `full${n}`,
      normalizedTitle: `full${n}`,
      sourcePlatform: "manual",
      sourceUrl: "",
      originalPostingUrl: "",
      dedupeHash: id(world, `full${n}`),
      status: "active",
      discoveredAt: at(world, -90),
    })),
  );
  await insert(
    db,
    "ladder_application",
    Array.from({ length: 51 }, (_, n) => ({
      id: id(world, `full-app${n}`),
      userId: ids.admin,
      jobId: id(world, `full${n}`),
      status: "applied",
      createdAt: at(world, -100, n),
      updatedAt: at(world, -2, n),
    })),
  );
  await insert(
    db,
    "ladder_offer",
    Array.from({ length: 50 }, (_, n) => ({
      id: id(world, `full-offer${n}`),
      userId: ids.admin,
      applicationId: id(world, `full-app${n}`),
      currency: "USD",
      basePay: 1,
      payPeriod: "year",
      createdAt: at(world, -30, n),
      updatedAt: at(world, -5),
    })),
  );
}

async function reset(world: World) {
  const { db, ids } = world;
  const all = owners(world);
  const changed = all.filter((user) => user !== ids.admin);
  await db.query(`delete from ladder_job where "ownerId" = any($1)`, [changed]);
  await db.query(`delete from ladder_company where "ownerId" = any($1)`, [changed]);
  for (const table of [
    "ladder_application",
    "ladder_saved_search",
    "ladder_answer_bank",
    "ladder_referral_offer",
    "ladder_referral_request",
    "ladder_interview_report",
    "ladder_user_prefs",
    "ladder_job_action",
    "ladder_application_event",
  ]) {
    const column = table === "ladder_referral_request" ? "applicantId" : "userId";
    const whose = table === "ladder_application" ? changed : all;
    await db.query(`delete from "${table}" where "${column}" = any($1)`, [whose]);
  }

  await insert(
    db,
    "ladder_company",
    [
      { id: id(world, "own-co"), name: "Zed Partners", normalizedName: `own:${ids.member}:zed`, ownerId: ids.member },
      { id: id(world, "other-co"), name: "Theirs", normalizedName: `own:${ids.other}:theirs`, ownerId: ids.other },
    ].map((row) => ({ ...row, industry: "Other", firmType: "other", enabled: false, createdAt: at(world, -90) })),
  );
  const job = (name: string, company: string, more: Record<string, unknown>) => {
    const { applicationDeadline, ...rest } = more;
    return {
      id: id(world, name),
      companyId: id(world, company),
      title: name,
      normalizedTitle: name,
      sourcePlatform: "greenhouse",
      sourceUrl: "https://example.test/src",
      originalPostingUrl: "https://example.test/job,1;x",
      dedupeHash: id(world, name),
      status: "active",
      discoveredAt: at(world, -90),
      ...(typeof applicationDeadline === "number" ? { applicationDeadline: at(world, applicationDeadline) } : {}),
      ...rest,
    };
  };
  const own = { sourcePlatform: "manual", originalPostingUrl: "", sourceUrl: "" };
  await insert(db, "ladder_job", JOBS.map(([name, company, more]) => job(name, company, more)));
  await insert(db, "ladder_job", [
    job("own1", "own-co", { ...own, ownerId: ids.member, title: "Own one", payPeriod: "hour", compensationMin: 20 }),
    job("own2", "acme", { ...own, ownerId: ids.member, title: "Own two" }),
    job("theirs", "other-co", { ...own, ownerId: ids.other }),
  ]);

  const application = (name: string, userId: string, jobName: string, status: string, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    userId,
    jobId: id(world, jobName),
    status,
    createdAt: at(world, -110),
    // No two at one moment: the export is in the order of this.
    updatedAt: at(world, -1, [...name].reduce((sum, c) => sum * 31 + c.charCodeAt(0), 0) % 1_000_000),
    ...more,
  });
  await insert(
    db,
    "ladder_application",
    APPLICATIONS.map(([jobName, status, applied, , more = {}], n) => {
      const { followUpDate, interviewDates, ...rest } = more as { followUpDate?: number; interviewDates?: number[] };
      return application(`app-${jobName}`, ids.member, jobName, status, {
        appliedDate: applied === null ? null : at(world, -applied, -12 * 3_600_000),
        createdAt: at(world, -110 + n),
        updatedAt: at(world, -20 + n),
        ...(followUpDate ? { followUpDate: at(world, followUpDate) } : {}),
        ...(interviewDates ? { interviewDates: interviewDates.map((days) => at(world, days)) } : {}),
        ...rest,
      });
    }),
  );
  await insert(db, "ladder_application", [
    // Six of one kind, so that the other's groups are compared; and more than the funnel needs.
    ...Array.from({ length: 6 }, (_, n) =>
      application(`o-${n}`, ids.other, `m${n}`, ["applied", "interviewing", "rejected"][n % 3]!, {
        appliedDate: at(world, -50 - n),
        referralName: n === 0 ? "Sam" : null,
      }),
    ),
    application("o-a", ids.other, "a", "applied", { appliedDate: at(world, -40) }),
    application("o-theirs", ids.other, "theirs", "offer"),
  ]);
  let event = 0;
  await insert(
    db,
    "ladder_application_event",
    APPLICATIONS.flatMap(([jobName, , , moves]) =>
      moves.map(([fromStatus, toStatus, days]) => ({
        id: id(world, `ev${(event += 1)}`),
        applicationId: id(world, `app-${jobName}`),
        userId: ids.member,
        type: "status_changed",
        fromStatus,
        toStatus,
        createdAt: at(world, days, event),
      })),
    ),
  );

  const offer = (name: string, userId: string, app: string, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    userId,
    applicationId: id(world, app),
    currency: "USD",
    basePay: 12000000,
    payPeriod: "year",
    createdAt: at(world, -5),
    updatedAt: at(world, -5),
    ...more,
  });
  await insert(db, "ladder_offer", [
    offer("offer-open", ids.member, "app-c", {
      bonusPercent: 15,
      signOn: 500000,
      equityGrant: 10000000,
      equityYears: 3,
      deadline: dayOf(world, 9),
      startDate: dayOf(world, 90),
      notes: '+cmd, "x"',
      location: "Remote",
      remote: "remote",
      ptoDays: 20,
      revisions: [],
    }),
    offer("offer-done", ids.member, "app-m2", { state: "accepted", currency: "JPY", payPeriod: "hour", hoursPerWeek: 40, basePay: 3000, bonusAmount: 7, createdAt: at(world, -4) }),
    offer("offer-theirs", ids.other, "o-theirs", { currency: "KWD", payPeriod: "month", basePay: 1234567 }),
  ]);

  await insert(db, "ladder_job_action", [
    ...["a", "b", "own1", "theirs"].map((jobName, n) => ({
      id: id(world, `saved${n}`),
      userId: ids.member,
      jobId: id(world, jobName),
      action: "saved",
      createdAt: at(world, -9 + n),
    })),
    { id: id(world, "ignored"), userId: ids.member, jobId: id(world, "c"), action: "ignored", createdAt: at(world, -1) },
  ]);
  await insert(db, "ladder_user_prefs", [
    { id: id(world, "prefs"), userId: ids.member, timezone: "Asia/Kolkata" },
    { id: id(world, "prefs-admin"), userId: ids.admin, timezone: "europe/london" },
  ]);
  await insert(db, "ladder_saved_search", [
    ...[1, 2].map((n) => ({
      id: id(world, `search${n}`),
      userId: ids.member,
      name: `Search "${n}" 👍`,
      filters: { q: "bank", cities: ["NYC"], sort: "posted" },
      alertsOn: n === 1,
      createdAt: at(world, -9),
      updatedAt: at(world, -n),
    })),
    { id: id(world, "search-theirs"), userId: ids.other, name: "Theirs", filters: {}, updatedAt: at(world, -1) },
  ]);
  await insert(db, "ladder_answer_bank", [
    {
      userId: ids.member,
      workAuthorization: "Citizen",
      needsSponsorship: false,
      linkedinUrl: "https://example.test/in/x",
      // One bad essay costs that essay, not the rest.
      essays: [{ question: " Why? ", answer: "Because", extra: 1 }, { question: "", answer: "x" }, "junk"],
      stories: [{ title: "Launch", result: " done " }, { title: "No", situation: null }],
      updatedAt: at(world, -1),
    },
    { userId: ids.other, essays: {}, stories: [], updatedAt: at(world, -1) },
  ]);

  const referral = (name: string, userId: string, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    userId,
    companyName: "Acme & Co.",
    normalizedCompany: "acme",
    roles: "Analyst",
    capacity: 3,
    createdAt: at(world, -8),
    ...more,
  });
  await insert(db, "ladder_referral_offer", [
    referral("ref-other", ids.other, { note: 'Say "hi"', capacity: 1 }),
    referral("ref-stranger", stranger(world), { companyName: "Globex", normalizedCompany: "globex", createdAt: at(world, -7) }),
    referral("ref-closed", ids.other, { status: "closed", createdAt: at(world, -6) }),
    referral("ref-mine", ids.member, { createdAt: at(world, -5) }),
    referral("ref-mine-closed", ids.member, { status: "closed", createdAt: at(world, -4) }),
    // The most open at once.
    ...[1, 2, 3].map((n) => referral(`ref-admin${n}`, ids.admin, { createdAt: at(world, -30, n) })),
  ]);
  const request = (name: string, offerName: string, applicantId: string, status: string, minute: number) => ({
    id: id(world, name),
    offerId: id(world, offerName),
    applicantId,
    pitch: `Please refer me, ${name}, it would help a lot.`,
    status,
    createdAt: at(world, -3, minute * 60_000),
  });
  await insert(db, "ladder_referral_request", [
    request("req1", "ref-other", ids.member, "pending", 1),
    request("req2", "ref-other", stranger(world), "accepted", 2),
    request("req3", "ref-mine", ids.other, "accepted", 3),
    request("req4", "ref-mine", stranger(world), "pending", 4),
    request("req5", "ref-mine", ids.banned, "withdrawn", 5),
    request("req6", "ref-closed", ids.member, "passed", 6),
  ]);
  const report = (name: string, userId: string, companyId: string, difficulty: number, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    userId,
    companyId,
    roleTitle: "Analyst",
    rounds: 2,
    questionTypes: ["fit", "case"],
    outcome: "offer",
    difficulty,
    createdAt: at(world, -difficulty, name.length),
    ...more,
  });
  await insert(db, "ladder_interview_report", [
    report("rep1", ids.other, id(world, "acme"), 5, { body: 'Hard "one"' }),
    report("rep2", ids.other, id(world, "acme"), 4),
    report("rep3", ids.other, id(world, "acme"), 4, { createdAt: at(world, -1) }),
    report("rep-hidden", ids.other, id(world, "acme"), 1, { status: "hidden" }),
    report("rep-own", ids.member, id(world, "own-co"), 1),
    ...[1, 2, 3].map((n) => report(`rep-full${n}`, ids.member, id(world, "globex"), n)),
  ]);
}

/** A job id made as the request came is nobody's to guess. */
const jobId = (column: string) => `case when ${column} ~ '^[0-9a-f]{8}-' then '<job>' else ${column} end`;

const rows = (world: World) => {
  const values = [owners(world)];
  const of = (text: string) => ({ text, values });
  return [
    of(`select ${jobId("id")} as id, "companyId", "ownerId", title, "normalizedTitle", "programType", "locationRaw",
        "remoteStatus", "employmentType", "applicationDeadline", "sourcePlatform", "sourceUrl", "originalPostingUrl",
        "compensationMin", "compensationMax", "compensationCurrency", "compensationInterval", "payMinAnnual",
        "payMaxAnnual", "payCurrency", "payPeriod", status, "dedupeHash" = 'own:' || id as hashed, "discoveredAt"
      from ladder_job where "ownerId" = any($1) and title not like 'full%' order by "ownerId", title, "discoveredAt"`),
    of(`select count(*) from ladder_job where "ownerId" = any($1)`),
    of(`select * from ladder_company where "ownerId" = any($1) order by "normalizedName"`),
    of(`select id, "userId", ${jobId(`"jobId"`)} as job, status, outcome, "appliedDate", "followUpDate", notes,
        "createdAt", "updatedAt" from ladder_application where "userId" = any($1) order by "userId", "createdAt", id`),
    of(`select * from ladder_offer where "userId" = any($1) order by "userId", "applicationId"`),
    of(`select "applicationId", "userId", type, "fromStatus", "toStatus", data, "createdAt" from ladder_application_event
      where "userId" = any($1) order by "userId", type, "applicationId", "toStatus", "createdAt"`),
    of(`select * from ladder_user_prefs where "userId" = any($1) order by "userId"`),
    of(`select * from ladder_saved_search where "userId" = any($1) order by "userId", name`),
    of(`select * from ladder_answer_bank where "userId" = any($1) order by "userId"`),
    of(`select * from ladder_referral_offer where "userId" = any($1) order by "userId", "companyName", "createdAt"`),
    of(`select * from ladder_referral_request where "applicantId" = any($1) order by "offerId", "applicantId"`),
    of(`select * from ladder_interview_report where "userId" = any($1) order by "userId", "companyId", "createdAt", "roleTitle"`),
  ];
};

const one = (more: Omit<Case, "before" | "rows">): Case => ({ before: reset, rows, ...more });
const read = (more: Case): Case => more;
/** A write: every reader with the first of `bodies`, and every body by the two it is meant for. */
function write(more: Omit<Case, "before" | "rows">): Case[] {
  const { bodies, ...rest } = more;
  if (!bodies) return [one(more)];
  const first = (world: World) => (typeof bodies === "function" ? bodies(world) : bodies).slice(0, 1);
  return [one({ ...rest, bodies: first }), one({ ...rest, bodies, readers: ["member", "other"] })];
}

const offerPaths = (suffix: string) => (world: World) =>
  ["offer-open", "offer-done", "offer-theirs", "nothing"].map(
    (name) => `/api/rmhladder/offers/${id(world, name)}${suffix}`,
  );
const jobPaths = (world: World) =>
  ["own1", "own2", "theirs", "a", "nothing"].map((name) => `/api/rmhladder/own-jobs/${id(world, name)}`);

const OFFER = {
  currency: "EUR",
  basePay: "5000000",
  payPeriod: "year",
  hoursPerWeek: null,
  bonusAmount: null,
  bonusPercent: 10,
  signOn: null,
  equityGrant: null,
  equityYears: null,
  equityNote: null,
  location: "Berlin",
  remote: "hybrid",
  ptoDays: 30,
  startDate: null,
  deadline: null,
  notes: null,
};
const offerBodies = (world: World) => {
  const of = (app: string, more: object = {}) => ({ applicationId: id(world, app), ...OFFER, ...more });
  return [
    of("app-m6"),
    of("app-m6", { deadline: dayOf(world, 10) }),
    of("app-m6", { deadline: dayOf(world, -10), startDate: "2030-02-28" }),
    of("app-a", { deadline: dayOf(world, 30) }),
    of("full-app50"),
    of("app-c"),
    of("o-a"),
    of("app-m6", { payPeriod: "hour" }),
    of("app-m6", { bonusAmount: "5" }),
    of("app-m6", { equityGrant: "5" }),
    of("app-m6", { basePay: "1000000000001" }),
    of("app-m6", { basePay: "007" }),
    of("app-m6", { basePay: "1.5" }),
    of("app-m6", { currency: "XXX" }),
    of("app-m6", { deadline: "2030-02-29" }),
    of("app-m6", { notes: "x".repeat(2001) }),
    of("app-m6", { notes: undefined }),
    { applicationId: "" },
  ];
};

const JOB = { title: "Trader [NYC] (R-123) R12345", company: "Zed, Inc." };
const JOB_BODIES = [
  JOB,
  { title: "  Two \n spaces ", company: "Acme & Co. LLC", link: " HTTPS://Example.test/a b?q=é#x ", location: " Far  away ", remoteStatus: "remote_us", employmentType: "full_time", deadline: "2030-01-31", payMin: 40, payMax: 50, payPeriod: "hour", payCurrency: "eur" },
  { title: "t", company: "株式会社", link: "", location: "", payMax: 100000 },
  { title: "t", company: "c", link: null, location: null, deadline: null, payMin: null, payMax: null },
  { title: "t", company: "c", link: "   " },
  { title: "t", company: "c", link: "ftp://example.test/x" },
  { title: "t", company: "c", link: "https://user:pw@example.test/" },
  { title: "t", company: "c", deadline: "1999-12-31" },
  { title: "t", company: "c", deadline: "2030-02-30" },
  { title: "t", company: "c", payMin: 2, payMax: 1 },
  { title: "t", company: "c", payMin: 1_000_000, payPeriod: "hour" },
  { title: "t", company: "c", payMin: 1.5 },
  { title: "t", company: "c", payCurrency: "EURO" },
  { title: "t", company: "c", remoteStatus: null },
  { title: "", company: "c" },
  { title: "x".repeat(161), company: "c" },
  { title: "t" },
];

const BANK = {
  workAuthorization: " Yes ",
  needsSponsorship: true,
  noticePeriod: "",
  salaryExpectation: null,
  locationPreference: "Here",
  linkedinUrl: " https://Example.test/in/é ",
  portfolioUrl: null,
  essays: [{ question: " Q ", answer: "A 👍", more: 1 }],
  stories: [{ title: "T" }, { title: "U", situation: " s ", task: "t", action: "a", result: "r" }],
};

export const rmhladder: Domain = {
  name: "rmhladder",
  async seed(world) {
    const { db } = world;
    const ladderBase = String(Math.floor(Date.now() / DAY) * DAY + DAY / 2);
    world.seeded.ladderBase = ladderBase;
    const past = stranger(world);
    await people(db, [{ id: past, name: "Stran Ger", email: `${past}@example.test` }]);
    // An own job that names Acme must find this run's company of that name, not an earlier one's.
    const old = `(select id from ladder_company where "normalizedName" = 'acme')`;
    await db.query(`delete from ladder_job where "companyId" in ${old}`);
    await db.query(`delete from ladder_company where id in ${old}`);
    await insert(
      db,
      "ladder_company",
      [
        ["acme", "Acme Capital", "acme"],
        ["globex", "Globex", "globex"],
        ["initech", "initech", "initech"],
      ].map(([name, shown, normalized]) => ({
        id: id(world, name!),
        name: shown,
        // Only this run's, so that an own job can match it and no other's.
        normalizedName: name === "acme" ? "acme" : `${normalized} ${world.ids.member}`,
        industry: "Finance",
        firmType: "bank",
        createdAt: "2026-01-01",
      })),
    );
    await reset(world);
    await fill(world);
    return { ladderBase };
  },
  cases: [
    read({ endpoint: "GET /api/rmhladder/answers", paths: ["/api/rmhladder/answers"] }),
    ...write({
      endpoint: "PUT /api/rmhladder/answers",
      paths: ["/api/rmhladder/answers"],
      bodies: [
        BANK,
        { ...BANK, essays: [], stories: [], linkedinUrl: "", needsSponsorship: null },
        { ...BANK, linkedinUrl: "javascript:alert(1)" },
        { ...BANK, linkedinUrl: "example.test" },
        { ...BANK, portfolioUrl: `https://example.test/${"a".repeat(300)}` },
        { ...BANK, needsSponsorship: undefined },
        { ...BANK, noticePeriod: undefined },
        { ...BANK, noticePeriod: "x".repeat(61) },
        { ...BANK, essays: [{ question: "q", answer: "" }] },
        { ...BANK, essays: Array(21).fill({ question: "q", answer: "a" }) },
        { ...BANK, stories: [{ title: "t", task: null }] },
      ],
    }),
    one({ endpoint: "DELETE /api/rmhladder/answers", paths: ["/api/rmhladder/answers"] }),
    read({ endpoint: "GET /api/rmhladder/searches", paths: ["/api/rmhladder/searches"] }),
    ...write({
      endpoint: "POST /api/rmhladder/searches",
      paths: ["/api/rmhladder/searches"],
      bodies: (world) => [
        { name: " New ", filters: { preset: "tech", q: "a", cities: ["x"], programTypes: ["mba"], sort: "deadline", junk: 1 } },
        { name: "Bare", filters: {}, alertsOn: false },
        { id: id(world, "search1"), name: "Renamed", filters: {} },
        { id: id(world, "search-theirs"), name: "Mine now", filters: {} },
        { id: "nothing", name: "n", filters: {} },
        { id: "", name: "n", filters: {} },
        { name: "", filters: {} },
        { name: "n" },
        { name: "n", filters: { preset: "x" } },
        { name: "n", filters: { cities: Array(51).fill("x") } },
      ],
      // The order of the keys of a `jsonb` value is the database's in both.
    }),
    one({
      endpoint: "DELETE /api/rmhladder/searches",
      paths: (world) => [
        `/api/rmhladder/searches?id=${id(world, "search1")}`,
        `/api/rmhladder/searches?id=${id(world, "search-theirs")}`,
        "/api/rmhladder/searches?id=nothing",
        "/api/rmhladder/searches?id=",
        "/api/rmhladder/searches",
      ],
    }),
    read({
      endpoint: "GET /api/rmhladder/interview-reports",
      paths: (world) => [
        `/api/rmhladder/interview-reports?companyId=${id(world, "acme")}`,
        `/api/rmhladder/interview-reports?companyId=${id(world, "own-co")}`,
        `/api/rmhladder/interview-reports?companyId=${id(world, "initech")}`,
        "/api/rmhladder/interview-reports?companyId=nothing",
        "/api/rmhladder/interview-reports?companyId=",
        `/api/rmhladder/interview-reports?companyId=${"x".repeat(65)}`,
        "/api/rmhladder/interview-reports",
      ],
    }),
    ...write({
      endpoint: "POST /api/rmhladder/interview-reports",
      paths: ["/api/rmhladder/interview-reports"],
      bodies: (world) => {
        const report = { companyId: id(world, "acme"), roleTitle: " Analyst ", rounds: 3, questionTypes: ["fit", "fit"], outcome: "pending", difficulty: 2 };
        return [
          report,
          { ...report, body: " Kind people " },
          { ...report, body: "  " },
          { ...report, companyId: id(world, "globex") },
          { ...report, companyId: id(world, "own-co") },
          { ...report, companyId: "nothing" },
          { ...report, questionTypes: [] },
          { ...report, questionTypes: ["guess"] },
          { ...report, difficulty: 6 },
          { ...report, rounds: 0 },
          { ...report, roleTitle: "a" },
        ];
      },
    }),
    read({
      endpoint: "GET /api/rmhladder/referrals",
      paths: [
        "/api/rmhladder/referrals",
        "/api/rmhladder/referrals?q=Acme%20Inc",
        "/api/rmhladder/referrals?q=glob",
        "/api/rmhladder/referrals?q=%25",
        "/api/rmhladder/referrals?q=nothing",
        "/api/rmhladder/referrals?q=%20",
        `/api/rmhladder/referrals?q=${"x".repeat(121)}`,
      ],
    }),
    ...write({
      endpoint: "POST /api/rmhladder/referrals",
      paths: ["/api/rmhladder/referrals"],
      bodies: [
        { companyName: " Goldman Sachs & Co. LLC ", roles: "Analyst", capacity: 2 },
        { companyName: "RBC Capital Markets", roles: "Any", note: " hi ", capacity: 10 },
        { companyName: "Partners Group", roles: "Any", note: "", capacity: 1 },
        { companyName: "a", roles: "Any", capacity: 1 },
        { companyName: "Acme", roles: "Any", capacity: 11 },
        { companyName: "Acme", roles: "Any", note: "x".repeat(501), capacity: 1 },
        { companyName: "Acme", roles: "Any" },
      ],
    }),
    one({
      endpoint: "DELETE /api/rmhladder/referrals/$id",
      paths: (world) =>
        ["ref-mine", "ref-mine-closed", "ref-other", "nothing"].map((name) => `/api/rmhladder/referrals/${id(world, name)}`),
    }),
    read({ endpoint: "GET /api/rmhladder/offers", paths: ["/api/rmhladder/offers"] }),
    ...write({ endpoint: "POST /api/rmhladder/offers", paths: ["/api/rmhladder/offers"], bodies: offerBodies }),
    ...write({
      endpoint: "PATCH /api/rmhladder/offers/$id",
      paths: offerPaths(""),
      bodies: (world) => [
        { basePay: "13000000" },
        { basePay: "12000000" },
        { basePay: "012000000" },
        { notes: "new", location: null, deadline: dayOf(world, 3), startDate: null },
        { bonusPercent: null, bonusAmount: "100000" },
        { bonusAmount: "1" },
        { payPeriod: "hour" },
        { equityYears: null },
        { currency: "JPY", hoursPerWeek: 10, signOn: null, remote: null, ptoDays: null },
        {},
        { currency: null },
        { hoursPerWeek: 169 },
        [],
      ],
    }),
    one({ endpoint: "DELETE /api/rmhladder/offers/$id", paths: offerPaths("") }),
    ...write({
      endpoint: "POST /api/rmhladder/offers/$id/decide",
      paths: offerPaths("/decide"),
      bodies: (world) => [
        { decision: "accept", withdrawApplicationIds: [] },
        {
          decision: "accept",
          withdrawApplicationIds: ["app-a", "app-a", "app-b", "app-c", "app-m0", "app-m3", "o-a", "nothing"].map(
            (name) => id(world, name),
          ),
        },
        { decision: "decline", withdrawApplicationIds: [id(world, "app-a")] },
        { decision: "maybe", withdrawApplicationIds: [] },
        { decision: "accept" },
        { decision: "accept", withdrawApplicationIds: [""] },
      ],
    }),
    ...write({
      endpoint: "POST /api/rmhladder/own-jobs",
      paths: ["/api/rmhladder/own-jobs"],
      bodies: JOB_BODIES,
      // A new job's id is random.
      unstable: ["id"],
    }),
    one({ endpoint: "PATCH /api/rmhladder/own-jobs/$id", paths: jobPaths, bodies: [JOB] }),
    // Every body against their own job and another's.
    one({
      endpoint: "PATCH /api/rmhladder/own-jobs/$id",
      paths: (world) => jobPaths(world).filter((path) => /-(own1|theirs)$/.test(path)),
      bodies: JOB_BODIES,
      readers: ["member", "other"],
    }),
    one({ endpoint: "DELETE /api/rmhladder/own-jobs/$id", paths: jobPaths }),
    read({ endpoint: "GET /api/rmhladder/calendar", paths: ["/api/rmhladder/calendar"] }),
    read({
      endpoint: "GET /api/rmhladder/export",
      paths: ["", "?kind=applications", "?kind=saved", "?kind=offers", "?kind=all", "?kind="].map(
        (query) => `/api/rmhladder/export${query}`,
      ),
    }),
    read({
      endpoint: "GET /api/rmhladder/insights",
      paths: [
        "",
        "?range=90d",
        "?range=1y&quietDays=14",
        "?range=all&quietDays=30",
        "?range=week",
        "?quietDays=15",
        "?quietDays=",
      ].map((query) => `/api/rmhladder/insights${query}`),
    }),
  ],
};
