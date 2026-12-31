import { createHash } from "node:crypto";
import type { Domain, World } from "./cases";
import { insert } from "./insert";

const TOKEN = "dunesday-edit-token";
const HOOK = "https://discord.com/api/webhooks/1234/abcdEFGH_ij-kl";

/** A feed id is 8 to 32 letters. */
const feed = ({ ids }: World, name: string) =>
  `${createHash("sha1").update(ids.member).digest("hex").slice(0, 12)}-${name}`;

/** What a browser may have left in a plan, right and wrong. */
const STATES: Record<string, unknown> = {
  full: {
    v: 1,
    settings: {
      startDate: "2026-03-01",
      deadline: "2026-12-17",
      mode: "pace",
      minutesPerDay: 90.5,
      weekdayWeights: [9, -1, "x", 2, 0, 1.5, null],
      skipDates: ["2026-04-01", "soon", 3, "2026-05-01"],
      overrunPct: 1000,
      splitFilms: true,
    },
    order: "custom",
    dunePlacement: "mixed",
    customOrder: ["b", 1, "a"],
    included: {
      "iron-man": false,
      "custom-1": true,
      "7": false,
      nothing: "no",
    },
    watched: { "iron-man": "2026-01-02", x: "yesterday", "10": "2026-01-03" },
    episodesWatched: { loki: 3, bad: -1, worse: "2" },
    runtimeOverrides: { "iron-man": 126.25, big: 1e21 },
    customTitles: [
      { id: "custom-1", title: 'é "x" 👍', minutes: 100.5, episodes: 0.5 },
      {
        id: `custom-${"y".repeat(50)}`,
        title: "t".repeat(90),
        minutes: 9e9,
        episodes: 500,
      },
      { id: "custom-2", title: "two", minutes: 5, episodes: 2.5 },
      { id: "other", title: "no", minutes: 1 },
      { id: "custom-3", title: "no", minutes: -1 },
      null,
      "x",
    ],
    autoReplan: false,
    watchTime: "21:00",
    night: true,
    spoilerShield: false,
    stray: 1,
  },
  bare: { settings: { startDate: "2026-02-02" } },
  odd: {
    settings: {
      startDate: "2026-02-02",
      deadline: 4,
      mode: "x",
      minutesPerDay: "3",
      weekdayWeights: [1, 2],
    },
    order: 5,
    dunePlacement: "start",
    customOrder: {},
    included: [true, false, 1],
    watched: ["2026-01-01"],
    customTitles: {},
    watchTime: "9:00",
    night: "yes",
  },
};

async function reset(world: World) {
  const { db } = world;
  await db.query(`delete from dunesday_plan where "feedId" = any($1)`, [
    [...Object.keys(STATES), "hooked"].map((name) => feed(world, name)),
  ]);
  await insert(
    db,
    "dunesday_plan",
    [...Object.keys(STATES), "hooked"].map((name) => ({
      id: feed(world, `id-${name}`),
      feedId: feed(world, name),
      editTokenHash: createHash("sha256").update(TOKEN).digest("hex"),
      state: STATES[name] ?? STATES.bare,
      timeZone: "Europe/Paris",
      ...(name === "hooked"
        ? {
            discordWebhookUrl: HOOK,
            discordDaily: false,
            discordName: 'Sam "é"',
          }
        : {}),
      createdAt: "2026-01-01T00:00:00.000Z",
      updatedAt: "2026-01-01T00:00:00.000Z",
    })),
  );
}

const rows = (world: World) => [
  {
    text: `select "feedId", "editTokenHash", state, "timeZone", "discordWebhookUrl", "discordDaily",
      "discordProgress", "discordName", "lastDailyPostDate", "updatedAt" from dunesday_plan
      where "feedId" = any($1) order by "feedId"`,
    values: [
      [...Object.keys(STATES), "hooked"].map((name) => feed(world, name)),
    ],
  },
];

const tokens = () =>
  [TOKEN, `${TOKEN}x`, "", "x".repeat(101)].map((token) => ({
    "x-dunesday-token": token,
  }));

const paths = (after: string) => (world: World) =>
  [
    ...[...Object.keys(STATES), "hooked", "nothing"].map((name) =>
      feed(world, name),
    ),
    "short",
    "x".repeat(33),
    "not.an.id.at.all",
  ].map((id) => `/api/dunesday/sync/${id}${after}`);

export const dunesday: Domain = {
  name: "dunesday",
  async seed(world) {
    await reset(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/dunesday/sync/$feedId",
      paths: paths(""),
      headers: tokens,
    },
    {
      endpoint: "DELETE /api/dunesday/sync/$feedId",
      paths: paths(""),
      headers: tokens,
      before: reset,
      rows,
      readers: ["nobody", "member", "banned"],
    },
    {
      endpoint: "PUT /api/dunesday/sync/$feedId/discord",
      paths: (world) =>
        ["bare", "hooked", "nothing"].map(
          (name) => `/api/dunesday/sync/${feed(world, name)}/discord`,
        ),
      headers: tokens,
      before: reset,
      rows,
      readers: ["nobody", "banned"],
      bodies: [
        { daily: true, progress: false, name: "  Alex  " },
        { daily: false, progress: true, name: null },
        { daily: false, progress: true, name: "   " },
        { webhookUrl: null, daily: true, progress: true, name: null },
        { webhookUrl: "", daily: true, progress: true, name: null },
        { webhookUrl: "  ", daily: true, progress: true, name: null },
        ...[
          "https://discord.com/api/v10/webhooks/99/tok-_en/?wait=true#x",
          "HTTPS://PTB.Discord.com:443/api/webhooks/1/a",
          "https://user:pw@canary.discord.com:8443/api/webhooks/1/a",
          "http://discord.com/api/webhooks/1/a",
          "https://discord.com.evil.test/api/webhooks/1/a",
          "https://discord.com/api/webhooks/x/a",
          "https://discord.com/api/webhooks/1/a/b",
          "https://discord.com/api/webhooks/1/../2/a",
          "not a url",
        ].map((webhookUrl) => ({
          webhookUrl,
          daily: true,
          progress: true,
          name: "n",
        })),
        { webhookUrl: 4, daily: true, progress: true, name: null },
        { daily: true, progress: true },
        { daily: 1, progress: true, name: null },
        { daily: true, progress: true, name: "n".repeat(41) },
        {
          webhookUrl: `https://discord.com/api/webhooks/1/${"a".repeat(470)}`,
          daily: true,
          progress: true,
          name: null,
        },
        {},
        "{",
      ],
    },
  ],
};
