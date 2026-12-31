/**
 * The bot-worker queues of `rmh-jobs` beside Node's (see `jobs-harness.ts`). DeepSeek, xAI and every other site are one
 * server on this machine, stored files are a folder of this test's own, and both sides draw the same numbers. What the
 * two send the models is compared byte for byte, and then every row.
 */
import {
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import sharp from "sharp";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import { DAY, jobsDatabase, NOW } from "./jobs-harness";

const dirs = vi.hoisted(() => {
  for (const name of [
    "S3_ENDPOINT",
    "S3_BUCKET",
    "CDN_PURGE_URL",
    "REDIS_URL",
    "VITE_CDN_BASE_URL",
  ])
    delete process.env[name];
  const root = `${process.env.TMPDIR ?? "/tmp"}/rust-jobs-bots-${process.pid}`;
  process.env.LOCAL_STORAGE_DIR = `${root}/node`;
  process.env.DEEPSEEK_API_KEY = "test-key";
  return { node: `${root}/node`, rust: `${root}/rust`, root };
});

const outside = vi.hoisted(() => ({ fake: "" }));

vi.mock("@/lib/ssrf-guard.server", async (original) => ({
  ...(await original<typeof import("@/lib/ssrf-guard.server")>()),
  safeFetch: (url: string, options: RequestInit) =>
    fetch(`${outside.fake}/${url.slice("https://".length)}`, {
      method: options.method,
      headers: options.headers,
      body: options.body,
    }),
}));

const { url, client, rust } = jobsDatabase("bots");

/** An off-peak moment at or just before now: at DeepSeek's peak half the ticks do nothing. */
const T = (() => {
  const at = new Date(NOW);
  const peak = () => {
    const [day, hour] = [at.getUTCDay(), at.getUTCHours()];
    return (
      day > 0 &&
      day < 6 &&
      ((hour >= 1 && hour < 4) || (hour >= 6 && hour < 10))
    );
  };
  while (peak()) at.setTime(at.getTime() - 60_000);
  return at;
})();
const before = (days: number, ms = 0) =>
  new Date(T.getTime() - days * DAY - ms).toISOString().replace("Z", "");

const build = join(mkdtempSync(join(tmpdir(), "rmh-jobs-")), "web-rs.json");
writeFileSync(
  build,
  JSON.stringify({
    api: {
      cosmetics: {},
      announcements: { games: [], apps: [] },
      postCard: "",
      tools: [],
      shortcuts: [],
      assistedGames: [],
      storyCard: "",
      articleAds: false,
      businesses: [],
      games: {},
      releases: {},
      mapGames: [],
      mapApps: [],
      officialBuilds: null,
      savedGames: [],
      achievements: [],
      cdn: "",
      faces: {},
      shop: [],
      themes: { official: {}, fallback: null },
      titles: {},
      zones: {},
      diacritics: [],
      notices: {},
      progress: {},
    },
  }),
);

// ── everything outside ──
let server: Server;
/** What was asked of the models and of the web server, in order. */
let asked: string[] = [];
let answers = 0;
let wide: Buffer;

function answer(body: { messages: { content: string }[] }): string {
  const system = body.messages[0]!.content;
  const n = ++answers;
  if (system.startsWith("You invent realistic"))
    return (
      "```json\n" +
      JSON.stringify({
        name: `Pat ${n}`,
        handle: `@Pat_${n}`,
        bio: "likes — things",
      }) +
      "\n```"
    );
  if (system.startsWith("You pick stock photos"))
    return JSON.stringify({
      avatar: ["tabby cat!", "espresso"],
      banner: ["foggy forest"],
    });
  if (system.startsWith("You turn a short")) return "a cat on a desk";
  return `"take ${n} — well, 3 – 4 of them."`;
}

beforeAll(async () => {
  wide = await sharp({
    create: { width: 1500, height: 900, channels: 3, background: "#3a7" },
  })
    .png()
    .toBuffer();
  server = createServer((req, res) => {
    const chunks: Buffer[] = [];
    req.on("data", (c) => chunks.push(c));
    req.on("end", () => {
      const body = Buffer.concat(chunks).toString();
      const path = req.url!;
      const json = (value: unknown) =>
        res
          .writeHead(200, { "content-type": "application/json" })
          .end(JSON.stringify(value));
      if (path === "/v1/chat/completions") {
        asked.push(body);
        return json({
          id: "x",
          object: "chat.completion",
          created: 0,
          model: "deepseek-flash",
          choices: [
            {
              index: 0,
              finish_reason: "stop",
              message: { role: "assistant", content: answer(JSON.parse(body)) },
            },
          ],
          usage: {
            prompt_tokens: 1000,
            completion_tokens: 40,
            prompt_cache_hit_tokens: 600,
          },
        });
      }
      if (path === "/v1/images/generations") {
        asked.push(body);
        return json({
          created: 0,
          data: [{ url: `${outside.fake}/made.png` }],
        });
      }
      if (path.startsWith("/api/internal/")) {
        // The ids and the moment of a message are each side's own.
        asked.push(
          `${path} ${body.replace(/"(id|createdAt)":"[^"]*"/g, '"$1":""')}`,
        );
        return json({});
      }
      if (path === "/made.png" || path === "/img.test/a.png")
        return res.writeHead(200, { "content-type": "image/png" }).end(wide);
      if (path.startsWith("/api.openverse.org/"))
        return json({
          results: [
            {
              url: "https://img.test/a.png",
              width: 1500,
              height: 900,
              title: "A cat",
            },
          ],
        });
      if (path === "/news.test/rss") {
        const item = (n: number) =>
          `<item><title>Thing ${n} happens</title><link>https://paper.test/${n}</link>` +
          `<pubDate>${new Date(T.getTime() - n * 3_600_000).toUTCString()}</pubDate>` +
          `<description><![CDATA[<p>All about &nbsp;thing ${n}.</p>]]></description></item>`;
        return res
          .writeHead(200)
          .end(
            `<rss version="2.0"><channel><title>The Paper</title>${item(1)}${item(2)}</channel></rss>`,
          );
      }
      res.writeHead(404).end();
    });
  });
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  outside.fake = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
});
afterAll(() => {
  server?.close();
  rmSync(dirs.root, { recursive: true, force: true });
});

// ── rows ──
const q = (s: string) => `'${s.replace(/'/g, "''")}'`;
const persona = (habit: string, extra = "") =>
  `THEME: cats.\nVOICE (plain): short.\nACTIVITY: ${habit}.${extra}`;
const chatty = "very online, posts frequently with quick thoughts";

const user = (
  id: string,
  bot: boolean,
  more: { persona?: string; image?: string; age?: number } = {},
) =>
  `insert into "user" (id, handle, name, image, "isBot", "botPersona", "createdAt", "updatedAt") values
   (${q(id)}, ${q(`h_${id}`)}, ${q(`Name ${id}`)}, ${more.image ? q(more.image) : "null"}, ${bot},
    ${more.persona ? q(more.persona) : "null"}, '${before(more.age ?? 100)}', '${before(1)}')`;

const settings = (multiplier: number, target = 0) =>
  `insert into bot_worker_settings (id, "targetBotCount", "createBatch", "postRateMultiplier", "maxPostsPerTick", "updatedAt")
   values ('default', ${target}, 2, ${multiplier}, 6, '${before(1)}')`;

const bots = () => [
  user("b1", true, { persona: persona(chatty) }),
  user("b2", true, {
    persona: persona(chatty, "\nNAME STYLE (x): y.\nTYPING (no-caps): never."),
  }),
  user("b3", true, {
    persona: persona(
      "rare poster",
      "\nPOLITICS (centrist): both.\nTYPING (no-periods): none.",
    ),
  }),
  user("p", false),
];

const post = (id: string, who: string, at: string, more = "") =>
  `insert into rmheet (id, "userId", content, "createdAt", "updatedAt") values
   (${q(id)}, ${q(who)}, ${q(`post ${id} ${more}`)}, '${at}', '${at}')`;
const comment = (
  id: string,
  postId: string,
  who: string,
  parent: string | null,
  extra = "null",
) =>
  `insert into rmheet_comment (id, "rmheetId", "userId", content, "parentId", "createdAt", "updatedAt", "deletedAt")
   values (${q(id)}, ${q(postId)}, ${q(who)}, ${q(`said ${id}`)}, ${parent ? q(parent) : "null"},
    '${before(0, 3_600_000)}', '${before(0, 3_600_000)}', ${extra})`;

const announcement = () => [
  `insert into blog_post (id, slug, title, description, content, date, announcement, "announcedAt", "publishedAt", "updatedAt")
   values ('log', 'new-thing', 'A new <item> thing', 'It is new.', 'Long words about it.', 'today', true,
    '${before(0, 7_200_000)}', '${before(1)}', '${before(1)}')`,
];

const queued = () => [
  `insert into bot_queued_post ("botId", content, "imagePrompt", "createdAt", "expiresAt")
   values ('b1', 'written ahead', 'a cat', '${before(0, 1000)}', '${before(-1)}')`,
  `insert into bot_queued_post ("botId", content, "expiresAt", "publishedPostId", "publishedAt")
   values ('b2', 'out', '${before(-1)}', 'r2', '${before(0, 1000)}')`,
  `insert into bot_queued_comment ("queuedPostId", "botId", content, "delayMs", "publishAt")
   values (2, 'b1', 'queued one', 1000, '${before(0, 1000)}')`,
  `insert into bot_queued_comment ("queuedPostId", "botId", "parentId", content, "delayMs")
   values (2, 'b2', 1, 'queued answer', 60000)`,
  `insert into bot_queued_comment ("queuedPostId", "botId", "parentId", content, "delayMs", "publishAt")
   values (2, 'b3', 1, 'never', 60000, '${before(0, 500)}')`,
];

const dm = () => [
  `insert into chat (id, kind, "dmKey", "lastMessageAt", "createdAt") values ('c', 'dm', 'b1:p', '${before(0, 1000)}', '${before(2)}')`,
  ...[
    ["b1", 1],
    ["p", 2],
  ].map(
    ([who, slot]) =>
      `insert into chat_member (id, "chatId", "userId", slot, "joinedAt", "lastReadAt")
       values ('m${slot}', 'c', '${who}', ${slot}, '${before(2)}', '${before(2)}')`,
  ),
  ...[
    ["b1", 2],
    ["p", 1],
  ].map(
    ([who, n]) =>
      `insert into chat_message (id, "chatId", "senderId", content, "createdAt")
       values ('g${n}', 'c', '${who}', 'line ${n}', '${before(0, (n as number) * 1000)}')`,
  ),
];

const TABLES = [
  "user",
  "user_profile",
  "rmheet",
  "rmheet_comment",
  "bot_reaction",
  "bot_queued_post",
  "bot_queued_comment",
  "bot_worker_settings",
  "blog_post",
  "blog_comment",
  "chat",
  "chat_member",
  "chat_message",
  "ai_usage",
  "image_gen_budget",
];

async function reset(seed: string[]) {
  await client.query(
    `truncate ${TABLES.map((t) => `"${t}"`).join(",")} restart identity cascade`,
  );
  for (const statement of seed) await client.query(statement);
}

const GENERATED = /^c[0-9a-z]{20,}$/;

/** Every row, with each id that a side made replaced by what its row says, and no defaults of the clock. */
async function snapshot(): Promise<Record<string, string[]>> {
  const rows: Record<string, Record<string, unknown>[]> = {};
  const names = new Map<string, string>();
  for (const table of TABLES) {
    rows[table] = (
      await client.query(`select to_jsonb(t) as r from "${table}" t`)
    ).rows.map((r) => r.r);
    for (const row of rows[table]) {
      if (typeof row.id === "string" && GENERATED.test(row.id))
        names.set(
          row.id,
          `<${table} ${row.handle ?? row.content ?? row.bio ?? ""}>`,
        );
    }
  }
  const out: Record<string, string[]> = {};
  for (const table of TABLES) {
    out[table] = rows[table]!.map((row) => {
      // Usage is counted in no order, and its ids are the order.
      if (table === "ai_usage" || table === "bot_reaction") delete row.id;
      // Node gives these from its own clock, Rust leaves them to the database's or to the moment of the send.
      for (const key of [
        "createdAt",
        "joinedAt",
        ...(table === "chat" ? ["lastMessageAt"] : []),
      ]) {
        const value = row[key];
        if (typeof value === "string" && Date.parse(`${value}Z`) >= T.getTime())
          delete row[key];
      }
      let text = JSON.stringify(row);
      for (const [id, name] of names) text = text.split(id).join(name);
      return text;
    }).sort();
  }
  return out;
}

function files(dir: string): string[] {
  try {
    return (
      readdirSync(dir, {
        recursive: true,
        withFileTypes: true,
      }) as import("node:fs").Dirent[]
    )
      .filter(
        (f) =>
          f.isFile() && !f.name.endsWith(".json") && !f.name.endsWith(".meta"),
      )
      .map((f) =>
        join(f.parentPath, f.name)
          .slice(dir.length)
          .replace(/c[0-9a-z]{20,}/g, "<id>"),
      )
      .sort();
  } catch {
    return [];
  }
}

function mulberry32(seed: number) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

async function nodeRun(name: string) {
  const worker = await import("@/lib/rmhark-ai/bot-worker.server");
  const { resetHeadlineCache } =
    await import("@/lib/rmhark-ai/headlines.server");
  const { invalidateCurrentAnnouncement } =
    await import("@/lib/sitewide-announcement.server");
  vi.useFakeTimers({ toFake: ["Date"], now: T });
  // Only the bot worker's own draws are the sequence's: the openai client, for one, draws for its log ids.
  const [drawn, real_random] = [mulberry32(SEED), Math.random.bind(Math)];
  const random = vi.spyOn(Math, "random").mockImplementation(() => {
    const caller =
      new Error()
        .stack!.split("\n")
        .slice(2)
        .find((line) => !/@vitest|tinyspy/.test(line)) ?? "";
    return caller.includes("/lib/rmhark-ai/") &&
      !caller.includes("node_modules")
      ? drawn()
      : real_random();
  });
  const handlers = new Map<string, () => Promise<void>>();
  await worker.registerBotWorkerJobs({
    createQueue: async () => undefined,
    schedule: async () => undefined,
    send: async () => undefined,
    work: async (queue: string, handler: () => Promise<void>) =>
      void handlers.set(queue, handler),
  });
  worker.resetBotWorkerState();
  resetHeadlineCache();
  await invalidateCurrentAnnouncement();
  const real = globalThis.fetch;
  vi.stubGlobal(
    "fetch",
    (input: string | URL | Request, init?: RequestInit) => {
      const at = String(input instanceof Request ? input.url : input);
      return real(
        at.replace(/^https:\/\/api\.(deepseek\.com|x\.ai)/, outside.fake),
        init,
      );
    },
  );
  try {
    await handlers.get(name)!();
    // The ledger is written beside the answer.
    await new Promise((done) => setTimeout(done, 500));
  } finally {
    random.mockRestore();
    vi.useRealTimers();
    vi.unstubAllGlobals();
  }
}

let SEED = 1;

const CASES: {
  name: string;
  job: string;
  seed: () => string[];
  env?: Record<string, string>;
  seeds: number[];
}[] = [
  {
    name: "posts: reactions, a queued one with its picture, live ones",
    job: "bot-worker.post",
    seed: () => [
      ...bots(),
      settings(10),
      ...announcement(),
      post("r2", "b2", before(0, 1000)),
      ...queued().slice(0, 1),
    ],
    env: {
      XAI_API_KEY: "x",
      BOT_IMAGE_PROBABILITY: "1",
      BOT_NEWS_FEEDS: "https://news.test/rss",
    },
    seeds: [1, 3, 7],
  },
  {
    name: "replies: what was written ahead, answers, seeded talk, the announcement",
    job: "bot-worker.reply",
    seed: () => [
      ...bots(),
      settings(3),
      ...announcement(),
      post("r1", "b1", before(0, 9_000_000)),
      post("r2", "b2", before(0, 9_000_000)),
      post("h", "p", before(0, 9_000_000)),
      comment("k1", "r1", "p", null),
      comment("k2", "h", "b3", null),
      comment("k3", "h", "p", "k2"),
      comment("k4", "h", "b3", "k3", q(before(0, 1000))),
      comment("k5", "h", "p", "k4"),
      `insert into blog_comment (id, "postId", "userId", content, "createdAt", "updatedAt") values
       ('d1', 'log', 'p', 'a question', '${before(0, 1000)}', '${before(0, 1000)}')`,
      ...queued(),
    ],
    seeds: [1, 3, 5],
  },
  {
    name: "private messages",
    job: "bot-worker.dm",
    seed: () => [...bots(), ...dm()],
    env: { INTERNAL_API_SECRET: "s" },
    seeds: [1, 4],
  },
  {
    name: "writing ahead",
    job: "bot-worker.fill",
    seed: () => [...bots(), settings(2)],
    env: {
      XAI_API_KEY: "x",
      BOT_IMAGE_PROBABILITY: "0.5",
      BOT_TO_BOT_REPLY_PROB: "0.6",
      BOT_PROACTIVE_PROB: "1",
    },
    seeds: [1, 9],
  },
  {
    name: "making bots and their first looks",
    job: "bot-worker.maintain",
    seed: () => [user("p", false), settings(1, 2)],
    seeds: [1, 2, 3],
  },
  {
    name: "first looks and names",
    job: "bot-worker.refresh",
    seed: () => [
      user("b1", true, {
        persona: persona(chatty),
        image: "https://api.dicebear.com/9.x/thumbs/svg?seed=a",
      }),
      user("b2", true, { persona: persona(chatty) }),
    ],
    seeds: [1, 2],
  },
  {
    name: "drift",
    job: "bot-worker.refresh",
    seed: () => [
      user("b1", true, {
        persona: persona(chatty, "\nNAME STYLE (x): y."),
        image: "/api/profile/avatar/bot-old.webp",
      }),
      `insert into user_profile (id, "userId", bio, "bannerUrl", "updatedAt") values
       ('f', 'b1', 'old bio', '/api/profile/banner/bot-old.webp', '${before(1)}')`,
    ],
    env: {
      BOT_AVATAR_CHANGE_DAYS: "0.01",
      BOT_BANNER_CHANGE_DAYS: "0.01",
      BOT_BIO_CHANGE_DAYS: "0.01",
      BOT_NAME_CHANGE_DAYS: "0.01",
    },
    seeds: [1, 6],
  },
];

describe.skipIf(!url)("bots jobs in Rust, beside Node", () => {
  it("has the TypeScript's lists", async () => {
    const p = await import("@/lib/rmhark-ai/persona");
    const l = await import("@/lib/rmhark-ai/bot-look");
    const h = await import("@/lib/handle");
    const b = await import("@/lib/businesses");
    const g = await import("@/lib/rmhark-ai/generate.server");
    const tables = JSON.parse(
      readFileSync("web-rs/crates/jobs/src/bots/tables.json", "utf8"),
    );
    expect(tables).toEqual({
      avatarStyles: p.AVATAR_STYLES,
      themes: p.THEME_SEEDS,
      voices: p.VOICE_STYLES,
      temperaments: p.TEMPERAMENTS,
      quirks: p.QUIRKS,
      habits: p.POSTING_HABITS,
      shapes: p.POST_SHAPES,
      leans: p.POLITICAL_LEANS,
      nameStyles: p.NAME_STYLES,
      archetypes: p.ARCHETYPES,
      typing: p.TYPING_HABITS,
      avatarQueries: l.GENERIC_AVATAR_QUERIES,
      bannerQueries: l.GENERIC_BANNER_QUERIES,
      reserved: [...h.RESERVED_HANDLES],
      businesses: b.BUSINESSES.map(({ id, name }) => ({ id, name })),
      newsLimits: g.NEWS_HARD_LIMITS,
      humanRules: g.HUMAN_TEXT_RULES,
    });
  });

  it.each(
    CASES.flatMap((c) => c.seeds.map((seed) => [c.name, seed, c] as const)),
  )(
    "%s (draws %i)",
    async (_, seed, one) => {
      SEED = seed;
      const env: Record<string, string> = {
        BOT_GEN_CONCURRENCY: "1",
        INTERNAL_API_URL: outside.fake,
        BETTER_AUTH_SECRET: "secret",
        ...one.env,
      };
      for (const [key, value] of Object.entries(env)) vi.stubEnv(key, value);
      rmSync(dirs.root, { recursive: true, force: true });

      await reset(one.seed());
      const start = await snapshot();
      asked = [];
      answers = 0;
      try {
        await nodeRun(one.job);
      } finally {
        vi.unstubAllEnvs();
      }
      const node = { asked, rows: await snapshot(), files: files(dirs.node) };

      await reset(one.seed());
      asked = [];
      answers = 0;
      const ran = await rust(["run", one.job, String(T.getTime())], {
        ...env,
        DEEPSEEK_API_KEY: "test-key",
        RMH_BOTS_SEED: String(seed),
        RMH_FAKE_DEEPSEEK: `${outside.fake}/v1`,
        RMH_FAKE_XAI: `${outside.fake}/v1`,
        RMH_FAKE_WEB: outside.fake,
        LOCAL_STORAGE_DIR: dirs.rust,
        WEB_RS_BUILD: build,
      });
      const theirs = { asked, rows: await snapshot(), files: files(dirs.rust) };

      expect(theirs.asked, ran.stderr).toEqual(node.asked);
      expect(theirs.rows, ran.stderr).toEqual(node.rows);
      expect(theirs.files, ran.stderr).toEqual(node.files);
      expect(node.rows, "the rows give the job something to do").not.toEqual(
        start,
      );
    },
    60_000,
  );
});
