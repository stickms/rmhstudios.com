import type { Domain } from "./cases";

export const news: Domain = {
  name: "news",
  async seed({ db, ids }) {
    // More than a page, two at one moment, and one that is not published.
    await db.query(
      `insert into news_article (id, slug, title, date, description, content, category, "sourceTitle", "sourceUrl", "sourcePublisher", image, status, "updatedAt", "publishedAt")
       select $1 || n, 'rust-' || $1 || n, 'Déjà vu ' || n || ' <b>&"\\', '2026-01-01', 'About 100% of ' || n, 'c', case when n % 2 = 0 then 'AI' else 'World' end,
              't', 'u', 'Rust "Wire"', case when n % 3 = 0 then '/i.png' end, (case when n = 5 then 'STAGING' else 'PUBLISHED' end)::"NewsStatus", now(),
              timestamp '2026-01-01 00:00:00.123' + (n / 2) * interval '1 hour'
       from generate_series(1, 70) n on conflict do nothing`,
      [ids.member],
    );
    return {};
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
  ],
};
