import type { Domain, World } from "./cases";
import { put } from "./put";

/** Articles off the wire and what is said about them, and stories of them. */
async function stories(world: World) {
  const { member, other, admin } = world.ids;
  const at = (name: string) => `${member}-${name}`;
  const updatedAt = new Date();
  await put(
    world,
    "rmheet",
    [
      { id: at("said"), commentCount: 3, repostCount: 2, likeCount: 1 },
      { id: at("unsaid"), deletedAt: new Date(0) },
    ].map((row) => ({ userId: other, content: "news", updatedAt, ...row })),
  );
  await put(world, "rmheet_repost", [
    { id: at("said"), rmheetId: at("said"), userId: member },
  ]);
  const points = [
    " one  two ",
    3,
    "",
    ..."abcdef",
    `${"x".repeat(319)}`,
    `${"y".repeat(318)}👍 more`,
  ];
  const article = {
    date: "2026-03-01",
    title: "Off the wire",
    description: "d",
    content: "c",
    category: "Space",
    sourceTitle: "t",
    sourceUrl: "https://x.example/?a=1&b",
    sourcePublisher: "Wire",
    origin: "WIRE",
    updatedAt,
    publishedAt: new Date("2026-03-01T01:02:03.004Z"),
  };
  await put(
    world,
    "news_article",
    [
      ...[
        {
          slug: "said",
          postId: at("said"),
          image: "/a.png",
          summary: JSON.stringify({ tldr: " so \n it  was ", points }),
        },
        {
          slug: "unsaid",
          postId: at("unsaid"),
          summary: JSON.stringify({
            tldr: `${"z".repeat(359)}👍`,
            points: points.slice(-3),
            more: 1,
          }),
        },
        { slug: "gone", postId: at("nowhere"), summary: "" },
        { slug: "no-points", summary: '{"tldr":"a","points":[]}' },
        { slug: "no-summary", summary: "{" },
        { slug: "é b", summary: '{"tldr":" ","points":["a"]}' },
        { slug: "editorial", origin: "EDITORIAL" },
        { slug: "staging", status: "STAGING" },
      ].map((row) => ({ id: at(row.slug), ...article, ...row })),
      // Two of one day, two of one title, and days that come before others in no order.
      ...Array.from({ length: 80 }, (_, n) => ({
        ...article,
        id: at(`s${n}`),
        title: ["b", "B", "a é", "É a", "_a", "10", "9"][n % 7]! + (n % 14),
        date: `2026-02-${String(1 + ((n * 7) % 20)).padStart(2, "0")}`,
        status: n % 9 === 4 ? "STAGING" : "PUBLISHED",
      })).map((row, n) => ({ slug: at(`s${n}`), ...row })),
    ].map((row) => ({
      ...row,
      slug: row.slug.startsWith(member) ? row.slug : at(row.slug),
    })),
  );
  const names = ["b", "B", "a.x", "a-x", "a_x", "aX", "9", "10"];
  const story = (n: number) => at(`${names[n % 8]}${n >> 3}`);
  await put(
    world,
    "news_story",
    Array.from({ length: 46 }, (_, n) => ({
      id: at(`story${n}`),
      slug: story(n),
      title: `Story <${n}>`,
      summary: n % 2 ? 'What "it" is' : "",
      createdById: admin,
      updatedAt,
    })),
  );
  // Most stories have two articles; the last have none, or none that is published.
  await put(world, "news_story_article", [
    ...Array.from({ length: 80 }, (_, n) => ({
      id: at(`l${n}`),
      storyId: at(`story${n % 40 === 5 ? 1 : n % 40}`),
      articleSlug: at(`s${n}`),
    })),
    { id: at("l80"), storyId: at("story41"), articleSlug: at("staging") },
    { id: at("l81"), storyId: at("story42"), articleSlug: at("no-such") },
    { id: at("l82"), storyId: at("story1"), articleSlug: at("said") },
    { id: at("l83"), storyId: at("story1"), articleSlug: at("staging-2") },
  ]);
  return { story: story(1), empty: story(41), after: `2026-02-10|${story(3)}` };
}

/** The member follows one story by each of the two lists, and nobody else any. */
async function followed({ db, ids, seeded }: World) {
  const members = Object.values(ids);
  await db.query(`delete from news_story_follow where "userId" = any($1)`, [
    members,
  ]);
  await db.query(
    `delete from reading_subscription where "userId" = any($1) and kind = 'news_story'`,
    [members],
  );
  await db.query(
    `insert into news_story_follow ("storyId", "userId") select id, $2 from news_story where slug = $1`,
    [seeded.story, ids.member],
  );
  await db.query(
    `insert into reading_subscription (id, "userId", kind, target) values ($1, $2, 'news_story', $3) on conflict do nothing`,
    [`${ids.member}-rs`, ids.member, seeded.empty],
  );
}

const followRows = ({ ids }: World) => [
  {
    text: `select "storyId", "userId" from news_story_follow where "userId" = any($1) order by 1, 2`,
    values: [Object.values(ids)],
  },
  {
    text: `select "userId", target from reading_subscription where "userId" = any($1) and kind = 'news_story' order by 1, 2`,
    values: [Object.values(ids)],
  },
];

const storyPaths = ({ seeded }: World) =>
  [seeded.story!, seeded.empty!, "nothing"].map(
    (slug) => `/api/news/stories/${slug}/follow`,
  );

export const news: Domain = {
  name: "news",
  async seed(world) {
    const { db, ids } = world;
    // More than a page, two at one moment, and one that is not published.
    await db.query(
      `insert into news_article (id, slug, title, date, description, content, category, "sourceTitle", "sourceUrl", "sourcePublisher", image, status, "updatedAt", "publishedAt")
       select $1 || n, 'rust-' || $1 || n, 'Déjà vu ' || n || ' <b>&"\\', '2026-01-01', 'About 100% of ' || n, 'c', case when n % 2 = 0 then 'AI' else 'World' end,
              't', 'u', 'Rust "Wire"', case when n % 3 = 0 then '/i.png' end, (case when n = 5 then 'STAGING' else 'PUBLISHED' end)::"NewsStatus", now(),
              timestamp '2026-01-01 00:00:00.123' + (n / 2) * interval '1 hour'
       from generate_series(1, 70) n on conflict do nothing`,
      [ids.member],
    );
    return stories(world);
  },
  cases: [
    {
      endpoint: "GET /api/news/front",
      // The answer is kept by its address, so each run must find what it seeded: `v` is new.
      paths: ({ ids }) =>
        [
          "",
          "page=2",
          "page=50",
          "category=AI",
          "category=AI&page=2",
          "q=d%C3%A9j%C3%A0%20vu%2012",
          "q=100%25&category=World",
          "q=%20%20",
          "q=a_b%5C",
          "q=nothing-at-all",
          "page=1&page=3",
          "category=ai",
          "category=",
          "page=0",
          "page=",
          "page=1.5",
          "page=0x2",
          "page=x",
          `q=${"x".repeat(101)}`,
        ].map((query) => `/api/news/front?${query}&v=${ids.member}`),
      readers: ["nobody", "member"],
    },
    {
      endpoint: "GET /api/news/article/$slug",
      paths: ({ ids }) => [
        ...[
          "said",
          "unsaid",
          "gone",
          "no-points",
          "no-summary",
          "%C3%A9%20b",
          "editorial",
          "staging",
          "s1",
          "s4",
          "nothing",
        ].map((name) => `/api/news/article/${ids.member}-${name}`),
        `/api/news/article/rust-${ids.member}2`,
        "/api/news/article/%F0%9F%91%8D",
      ],
    },
    {
      endpoint: "GET /api/news/stories",
      paths: ({ ids, seeded }) =>
        [
          "",
          `cursor=${seeded.after}`,
          `cursor=${encodeURIComponent(seeded.after!)}`,
          "cursor=2026-02-20%7CZ",
          "cursor=2026-02-01%7C0",
          "cursor=1999-02-01%7C0",
          "cursor=9999-99-99%7Ca",
          "cursor=",
          "cursor=x",
          "cursor=2026-02-01",
          "cursor=2026-02-01%7C",
          "cursor=2026-2-01%7Ca",
          "cursor=2026-02-01%7Ca%20b",
          "cursor=2026-02-01%7Ca%0A",
          "cursor=2026-02-01%7Ca%7Cb",
          `cursor=2026-02-01%7C${"a".repeat(200)}`,
          `cursor=2026-02-01%7C${"a".repeat(201)}`,
          "cursor=x&cursor=2026-02-10%7Ca",
        ].map((query) => `/api/news/stories?${query}&v=${ids.member}`),
      readers: ["nobody", "member"],
    },
    {
      endpoint: "GET /api/news/stories/$slug",
      paths: ({ ids, seeded }) =>
        [
          seeded.story!,
          seeded.empty!,
          `${ids.member}-a.x0`,
          "nothing",
          "%C3%A9",
        ].map((slug) => `/api/news/stories/${slug}`),
      readers: ["nobody", "member"],
    },
    {
      endpoint: "GET /api/news/discussion",
      paths: ({ ids }) =>
        ["said", "unsaid", "gone", "no-points", "staging", "nothing"]
          .map((name) => `/api/news/discussion?slug=${ids.member}-${name}`)
          .concat(
            "/api/news/discussion",
            "/api/news/discussion?slug=",
            `/api/news/discussion?slug=${"x".repeat(201)}`,
          ),
    },
    {
      endpoint: "GET /api/news/stories/$slug/follow",
      before: followed,
      paths: (world) => storyPaths(world),
    },
    {
      endpoint: "PUT /api/news/stories/$slug/follow",
      before: followed,
      rows: followRows,
      paths: (world) => storyPaths(world),
    },
    {
      endpoint: "DELETE /api/news/stories/$slug/follow",
      before: followed,
      rows: followRows,
      paths: (world) => storyPaths(world),
    },
  ],
};
