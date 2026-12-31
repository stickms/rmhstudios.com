/** The outbox, the canvas, the news stories and the feedback inbox. */
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const id = ({ ids }: World, name: string | number) =>
  `${ids.member}-que-${name}`.slice(-38);
const day = (n: number) => new Date(Date.UTC(2026, 0, n)).toISOString();
const ago = (hours: number) =>
  new Date(Date.now() - hours * 3_600_000).toISOString();

/** One moment for both servers, within the last day. */
const RECENT = ago(1);
const LONGER = ago(30);
const OLDEST = ago(40);

const PAYLOAD = {
  b: 1.5,
  a: [1e21, 'é "x" \u2028', null, true, {}, []],
  apiKey: "no",
  nested: { Password: "no", deep: [[[[[[[[["x"]]]]]]]]] },
  10: "ten",
  2: "two",
};

async function outbox(world: World) {
  const { db, ids } = world;
  await db.query("delete from outbox_event");
  await db.query("alter sequence outbox_event_id_seq restart with 1");
  await db.query(
    "delete from admin_audit_log where \"adminId\" = $1 and action like 'outbox.%'",
    [ids.admin],
  );
  const event = (n: number, topic: string, more: Record<string, unknown>) => ({
    id: n,
    topic,
    payload: PAYLOAD,
    createdAt: day(1 + (n % 20)),
    nextAttempt: day(2),
    ...more,
  });
  const dead = { deadAt: day(3), attempts: 9 };
  await insert(db, "outbox_event", [
    event(1, "case.b", {}),
    event(2, "case.b", { nextAttempt: "2099-01-01T00:00:00Z" }),
    event(3, "case.b", { deliveredAt: RECENT }),
    event(4, "case.b", { deliveredAt: LONGER }),
    event(5, "case.c", { ...dead, lastError: "\n  \n  boom é  \r\nmore" }),
    event(6, "case.c", { ...dead, lastError: `${"x".repeat(238)}😀tail` }),
    event(7, "case.a", { ...dead, payload: "x".repeat(9000) }),
    event(8, "case.a", { ...dead, payload: `${"x".repeat(8188)}ééé` }),
    event(9, "case.c", { ...dead, lastError: "" }),
    event(10, "case.d", { deliveredAt: OLDEST }),
    ...Array.from({ length: 51 }, (_, n) => event(100 + n, "case.many", dead)),
  ]);
}

const outboxRows = ({ ids }: World) => [
  {
    text: `select id, "deadAt" is null as alive, attempts from outbox_event order by id`,
  },
  {
    text: `select action, "targetType", "targetId", detail from admin_audit_log
      where "adminId" = $1 and action like 'outbox.%' order by action, detail`,
    values: [ids.admin],
  },
];

async function canvas(world: World) {
  const { db, ids } = world;
  await db.query("delete from canvas_event");
  const event = (name: string, from: string, to: string) => ({
    id: id(world, name),
    title: `Canvas ${name}`,
    width: 64,
    height: 64,
    cooldownSec: 60,
    startsAt: from,
    endsAt: to,
    state: "\\x00",
    createdById: ids.admin,
  });
  await insert(db, "canvas_event", [
    event("ended", day(1), day(2)),
    event("live", day(3), "2090-01-01T00:00:00Z"),
    event("soon", "2095-01-01T00:00:00Z", "2095-02-01T00:00:00Z"),
  ]);
  await insert(db, "canvas_placement", [
    { eventId: id(world, "live"), userId: ids.member, x: 1, y: 1, color: 1 },
    { eventId: id(world, "live"), userId: ids.other, x: 2, y: 1, color: 1 },
  ]);
}

const canvasRows = () => [
  {
    text: `select title, width, height, "cooldownSec", "startsAt", "endsAt", encode(sha256(state), 'hex') as state,
      "createdById" from canvas_event order by title`,
  },
];

async function stories(world: World) {
  const { db } = world;
  await db.query("delete from news_story");
  await db.query("delete from news_article where slug like 'case-%'");
  await insert(
    db,
    "news_article",
    (
      [
        ["b", "2026-02-02", "PUBLISHED", "Beta 100% é"],
        ["a", "2026-01-01", "PUBLISHED", "Alpha_one"],
        ["c", "2026-02-02", "STAGING", "Gamma beta"],
        ["d", "2025-01-01", "PUBLISHED", "Alphaxone"],
      ] as const
    ).map(([name, date, status, title]) => ({
      id: id(world, `art-${name}`),
      slug: `case-${name}`,
      title,
      date,
      status,
      content: "c",
      category: "c",
      description: "d",
      sourceTitle: "s",
      sourceUrl: "https://example.test",
      sourcePublisher: "p",
      updatedAt: day(1),
    })),
  );
  await insert(db, "news_story", [
    {
      id: id(world, "one"),
      slug: "case-story",
      title: "Case story",
      summary: "s é",
      createdAt: day(1),
      updatedAt: day(2),
    },
    {
      id: id(world, "two"),
      slug: "a-b",
      title: "A b",
      createdAt: day(1),
      updatedAt: day(3),
    },
  ]);
  await insert(
    db,
    "news_story_article",
    ["b", "a", "c", "gone"].map((name, n) => ({
      id: id(world, `link-${n}`),
      storyId: id(world, "one"),
      articleSlug: `case-${name}`,
    })),
  );
}

const storyRows = () => [
  {
    text: `select slug, title, summary, "createdById" from news_story order by slug`,
  },
  {
    text: `select "storyId", "articleSlug" from news_story_article order by 2`,
  },
];

async function inbox(world: World) {
  const { db, ids } = world;
  await db.query("delete from feedback");
  const row = (n: number, more: Record<string, unknown> = {}) => ({
    id: `case-feedback-${n}`,
    category: n % 2 ? "bug" : "general",
    message: `\n  Message ${n} 100% _é_ \n second`,
    userId: n % 3 ? ids.member : ids.other,
    createdAt: day(n < 3 ? 5 : 5 + n),
    ...more,
  });
  await insert(db, "feedback", [
    row(1),
    row(2, { status: "closed", outcome: "fixed" }),
    row(3, { status: "in_progress", message: "x".repeat(130) }),
    row(4, {
      context: {
        path: "/a?q=1#x",
        viewport: "10x20",
        locale: "en",
        extra: 1,
        where: "",
      },
      adminNote: "n",
      reply: "r",
      repliedAt: day(9),
      replyNotifiedAt: day(9),
      assistiveTech: "keyboard",
    }),
    row(5, { context: { path: "no-slash" } }),
    row(6, { context: { errors: [], edition: "Day" } }),
    row(7, { context: { errors: ["boom"] } }),
    row(8, { context: "text", message: "   " }),
  ]);
}

const OUTBOX = "/api/admin/outbox";
const CANVAS = "/api/admin/canvas";
const STORIES = "/api/admin/reading/stories";
const FEEDBACK = "/api/admin/feedback";

export const adminQueues: Domain = {
  name: "admin-queues",
  cases: [
    { endpoint: `GET ${OUTBOX}`, paths: [OUTBOX], before: outbox },
    {
      endpoint: `GET ${OUTBOX}/events`,
      paths: [
        "topic=case.c&state=dead",
        "topic=case.c&state=pending",
        "topic=case.b&state=pending",
        "topic=case.many&state=dead",
        "topic=case.many&state=dead&after=101",
        "topic=case.many&state=dead&after=0",
        "topic=case.many&state=dead&after=9999999999999999999",
        "topic=case.many&state=dead&after=x",
        "topic=case.many&state=other",
        "topic=case.many",
        "topic=Case&state=dead",
        "state=dead",
      ].map((query) => `${OUTBOX}/events?${query}`),
      before: outbox,
    },
    {
      endpoint: `GET ${OUTBOX}/events/$id`,
      paths: [1, 3, 5, 6, 7, 8, 9, 999, "x", "99999999999999999999"].map(
        (n) => `${OUTBOX}/events/${n}`,
      ),
      before: outbox,
    },
    {
      endpoint: `POST ${OUTBOX}/actions`,
      paths: [`${OUTBOX}/actions`],
      bodies: [
        { action: "requeue", ids: "5" },
        { action: "discard", ids: " 5, 6 ,5,1,999" },
        { action: "requeue", topic: "case.c", allDead: true },
        { action: "requeue", topic: "case.none", allDead: true },
        { action: "discard", topic: "case.c", allDead: true },
        { action: "requeue", ids: "5", topic: "case.c" },
        { action: "requeue", ids: "5", allDead: true },
        { action: "requeue", ids: "5", allDead: false },
        { action: "requeue", ids: "" },
        { action: "requeue", ids: "5,x" },
        { action: "requeue", ids: Array(101).fill("5").join() },
        { action: "requeue", allDead: true },
        { action: "requeue", topic: "Bad Topic", allDead: true },
        { action: "requeue" },
        { action: "drop", ids: "5" },
      ],
      before: outbox,
      rows: outboxRows,
    },
    { endpoint: `GET ${CANVAS}`, paths: [CANVAS], before: canvas },
    {
      endpoint: `POST ${CANVAS}`,
      paths: [CANVAS],
      bodies: (() => {
        const fine = {
          title: " Next é ",
          size: 64,
          cooldownMinutes: 5,
          startsAt: "2097-01-01T00:00:00Z",
          endsAt: "2097-01-02T00:00:00.500Z",
        };
        return [
          fine,
          { ...fine, size: 256 },
          { ...fine, size: 100 },
          { ...fine, size: "64" },
          { ...fine, cooldownMinutes: 0 },
          { ...fine, cooldownMinutes: 121 },
          { ...fine, title: " " },
          { ...fine, endsAt: fine.startsAt },
          {
            ...fine,
            startsAt: "2000-01-01T00:00:00Z",
            endsAt: "2000-01-02T00:00:00Z",
          },
          { ...fine, startsAt: "2095-01-15T00:00:00Z" },
          { ...fine, startsAt: "2095-02-01T00:00:00Z" },
          { ...fine, startsAt: "2097-01-01" },
          {},
        ];
      })(),
      before: canvas,
      rows: canvasRows,
    },
    {
      endpoint: `DELETE ${CANVAS}/$id`,
      paths: (world: World) =>
        ["live", "nothing"].map((name) => `${CANVAS}/${id(world, name)}`),
      before: canvas,
      rows: canvasRows,
    },
    {
      endpoint: `GET ${STORIES}`,
      paths: [
        "",
        "?q=",
        "?q=%20beta%20",
        "?q=100%25",
        "?q=a_o",
        "?q=nothing-at-all",
        `?q=${"x".repeat(101)}`,
      ].map((query) => STORIES + query),
      before: stories,
    },
    {
      endpoint: `POST ${STORIES}`,
      paths: [STORIES],
      bodies: [
        { title: " Case story ", summary: " s " },
        { title: "Àé — ß İ 42 ﬁ!" },
        { title: "💥💥" },
        { title: `${"long-title ".repeat(10)}` },
        { title: "A b" },
        { title: "x" },
        { title: "Fine", summary: null },
        { title: "Fine", summary: "x".repeat(601) },
        {},
      ],
      before: stories,
      rows: storyRows,
    },
    {
      endpoint: `PATCH ${STORIES}/$id`,
      paths: (world: World) =>
        ["one", "nothing"].map((name) => `${STORIES}/${id(world, name)}`),
      bodies: [
        { title: " New ", summary: "n" },
        { title: "Only" },
        { title: "" },
      ],
      before: stories,
      rows: storyRows,
    },
    {
      endpoint: `DELETE ${STORIES}/$id`,
      paths: (world: World) =>
        ["one", "nothing"].map((name) => `${STORIES}/${id(world, name)}`),
      before: stories,
      rows: storyRows,
    },
    {
      endpoint: `DELETE ${STORIES}/$id/articles`,
      paths: (world: World) =>
        [
          "?slug=case-a",
          "?slug=nothing",
          "?slug=",
          "",
          `?slug=${"x".repeat(201)}`,
        ].map((query) => `${STORIES}/${id(world, "one")}/articles${query}`),
      before: stories,
      rows: storyRows,
    },
    {
      endpoint: `GET ${FEEDBACK}`,
      paths: [
        "",
        "?status=closed",
        "?status=new&category=bug",
        "?status=nope",
        "?category=nope",
        "?q=100%25",
        "?q=%20message%20",
        "?q=_%C3%A9_&category=general",
        "?q=%20%20",
        "?q=%5C",
        "?limit=3",
        "?limit=0",
        "?limit=51",
        `?limit=2&after=${Date.parse(day(5))}_case-feedback-2`,
        `?q=Message&limit=2&after=${Date.parse(day(12))}_case-feedback-7`,
        "?after=bad",
        "?after=1_",
      ].map((query) => FEEDBACK + query),
      before: inbox,
      nodesAs: "admin",
      nodes: () => [`${FEEDBACK}?after=999999999999999_z`],
    },
    {
      endpoint: `GET ${FEEDBACK}/$id`,
      paths: [1, 2, 3, 4, 5, 6, 8]
        .map((n) => `${FEEDBACK}/case-feedback-${n}`)
        .concat(`${FEEDBACK}/nothing`, `${FEEDBACK}/no%20such`),
      before: inbox,
      nodesAs: "admin",
      nodes: () => [`${FEEDBACK}/case-feedback-7`],
    },
  ],
};
