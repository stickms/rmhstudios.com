/**
 * `news.feed-pick` (web-rs/crates/jobs/src/content/feed_pick.rs) beside the Node handler: a story with no discussion
 * yet, one that has one, and two runs at once. How to run it: ./jobs-harness.ts.
 */
import { describe, expect, it, vi } from "vitest";
import { ago, DAY, NOW, jobsDatabase } from "./jobs-harness";

const { url, client, rust, compare } = jobsDatabase("content_news");

const hours = (n: number) => `'${ago(0, n * 3_600_000)}'`;

function article(
  id: string,
  age: number,
  category: string,
  publisher: string,
  extra: { post?: string; image?: boolean; featured?: number; status?: string } = {},
): string {
  return `insert into news_article(id,slug,title,date,description,content,category,"sourceTitle","sourceUrl","sourcePublisher",status,origin,"publishedAt",image,"postId","featuredAt","createdAt","updatedAt")
    values ('${id}','s-${id}','Title ${id}','2026-01-01','d','d','${category}','t','https://x.test/${id}','${publisher}','${extra.status ?? "PUBLISHED"}','WIRE',${hours(age)},
      ${extra.image ? "'https://x.test/i.png'" : "null"},${extra.post ? `'${extra.post}'` : "null"},${extra.featured === undefined ? "null" : hours(extra.featured)},${hours(age)},${hours(age)})`;
}

const post = (id: string, likes: number, deleted = "null") =>
  `insert into rmheet(id,"userId",content,"likeCount","deletedAt","createdAt","updatedAt") values ('${id}','v','x',${likes},${deleted},${hours(20)},${hours(20)})`;

const user = (id: string, handle = "null") =>
  `insert into "user"(id,name,handle,"createdAt","updatedAt") values ('${id}','N',${handle},${hours(99)},${hours(99)})`;

const base = () => [
  user("v", "'rmhnews'"),
  article("old", 30, "world", "A", { featured: 5 }),
  article("far", 13, "tech", "B", { image: true }),
  article("plain", 1, "world", "A"),
  article("draft", 1, "tech", "B", { status: "STAGING", image: true }),
  post("gone", 99, hours(1)),
  article("removed", 1, "tech", "C", { post: "gone", image: true }),
];

const SEEDS: Record<string, () => string[]> = {
  "a story nobody discussed": () => [
    ...base(),
    article("new", 2, "tech", "B", { image: true }),
  ],
  "a story with a discussion": () => [
    ...base(),
    post("talk", 7),
    article("liked", 3, "science", "D", { post: "talk" }),
  ],
};

const TABLES = [
  "user",
  "user_profile",
  "rmheet",
  "rmheet_repost",
  "news_article",
];

let seed = SEEDS["a story nobody discussed"]!;
const { reset, snapshot } = compare({
  tables: TABLES,
  seed: () => seed(),
  register: async () => [],
  jobs: [],
});

/** Without the ids each side makes up, and the moments each takes from its own clock. */
async function left(): Promise<string> {
  const out = await snapshot();
  const made = new Map<string, string>();
  for (const row of out.rmheet!) {
    const { id, userId } = JSON.parse(row) as { id: string; userId: string };
    if (userId === "rmh-news") made.set(id, "made");
  }
  for (const [table, rows] of Object.entries(out)) {
    out[table] = rows
      .map((row) =>
        JSON.stringify(JSON.parse(row), (key, value: unknown) => {
          if (key === "id" && ["rmheet_repost", "user_profile"].includes(table))
            return undefined;
          if (typeof value !== "string") return value;
          if (made.has(value)) return "made";
          const since =
            Date.parse(`${value.replace(/(Z|\+00:00)$/, "")}Z`) - NOW.getTime();
          return since >= 0 && since < DAY / 2 ? undefined : value;
        }),
      )
      .sort();
  }
  return JSON.stringify(out, null, 1);
}

const run = () => rust(["run", "news.feed-pick", String(NOW.getTime())]);

describe.skipIf(!url)("the news feed pick in Rust, beside Node", () => {
  it.each(Object.keys(SEEDS))(
    "%s: leaves what Node leaves",
    async (name) => {
      seed = SEEDS[name]!;
      const { registerNewsFeedPickCron } = await import(
        "@/lib/news-wire/feed-pick.server"
      );
      let handler!: () => Promise<unknown>;
      await registerNewsFeedPickCron({
        createQueue: async () => undefined,
        schedule: async () => undefined,
        work: async (_name, work) => {
          handler = work;
        },
      });
      await reset();
      const before = await left();
      // The account is remembered between runs in one process.
      vi.resetModules();
      vi.useFakeTimers({ toFake: ["Date"], now: NOW });
      try {
        await handler();
      } finally {
        vi.useRealTimers();
      }
      const node = await left();
      expect(node).not.toEqual(before);

      await reset();
      await run();
      expect(await left()).toEqual(node);
    },
    60_000,
  );

  it("run twice at once features one story once", async () => {
    seed = SEEDS["a story nobody discussed"]!;
    await reset();
    await Promise.all([run(), run()]);
    const { rows } = await client.query(
      `select (select count(*)::int from rmheet_repost) as reposts,
         (select count(*)::int from news_article where featured) as featured`,
    );
    expect(rows[0].reposts).toBe(1);
  }, 60_000);
});
