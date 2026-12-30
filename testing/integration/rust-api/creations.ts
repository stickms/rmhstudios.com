import type { Domain } from "./cases";
import { insert } from "./insert";

export const creations: Domain = {
  name: "creations",
  async seed({ db, ids }) {
    const { member, other, admin } = ids;
    const at = (name: string | number) => `${member}-made-${name}`;
    const day = (n: number) => new Date(Date.UTC(2026, 0, 1 + n)).toISOString();
    // More than two pages, three at each moment, some that are not done.
    await insert(
      db,
      "vibe_page",
      Array.from({ length: 60 }, (_, n) => ({
        id: at(`page${n}`),
        slug: at(`slug${n}`),
        prompt: n === 5 ? `100% rare_word ${member}` : `Make ${member} <b>`,
        title: n % 4 ? `Pägé "${n}"` : null,
        description: n % 3 ? `About ${n}` : null,
        html: "<p>",
        status: n === 7 ? "generating" : n === 8 ? "failed" : "ready",
        thumbnailUrl: n % 2 ? `/thumb${n}.png` : null,
        conversationHistory: [],
        createdAt: day(Math.floor(n / 3)),
        updatedAt: day(0),
        ownerId: other,
        kind: n % 5 === 0 ? "widget" : n === 11 ? "else" : "page",
      })),
    );
    await insert(
      db,
      "vibe_page_version",
      [0, 1, 1, 2, 2, 2, 2, 7, 30, 30, 59].map((page, n) => ({
        id: at(`version${n}`),
        pageId: at(`page${page}`),
        prompt: "p",
        html: "<p>",
        conversationHistory: [],
      })),
    );
    await insert(
      db,
      "ai_persona",
      Array.from({ length: 64 }, (_, n) => ({
        id: at(`persona${n}`),
        ownerId: [member, other, admin][n % 3],
        name: `Pérsona "${n}"`,
        tagline: n % 4 ? `Of ${member.toLowerCase()}` : null,
        systemPrompt: "secret",
        greeting: "Hi",
        emoji: n % 2 ? "🐈" : null,
        avatarUrl: n % 5 ? null : "/a.png",
        isPublic: n % 9 !== 0,
        chatCount: n % 7,
        createdAt: day(Math.floor(n / 4)),
        updatedAt: day(0),
      })),
    );
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/vibe/gallery",
      // The answer is kept by its address: `v` is new with each run. A cursor holds the moment a list was ranked at.
      paths: ({ ids }) =>
        [
          "",
          "sort=popular&",
          "sort=newest&",
          "sort=best&",
          "q=rare_word&",
          "q=100%25&",
          "q=%20%20&",
          "q=p%C3%A4g%C3%A9%20%2212%22&",
          "q=about%201&",
          "q=nothing-at-all&",
        ]
          .flatMap((query) => [
            `${query}cursor=1780000000000.0`,
            `${query}cursor=1780000000000.24`,
          ])
          .concat(
            "cursor=1780000000000.48",
            "cursor=1780000000000.99",
            "cursor=1.0",
            "sort=x",
            "sort=",
            "sort=best&sort=x",
            `q=${"x".repeat(101)}`,
            `cursor=${"1".repeat(201)}`,
          )
          .map((query) => `/api/vibe/gallery?${query}&v=${ids.member}`),
    },
    {
      endpoint: "GET /api/vibe/gallery",
      paths: ({ ids }) =>
        ["", "sort=popular&", "cursor=x&", "cursor=&"].map(
          (query) => `/api/vibe/gallery?${query}v=${ids.member}-first`,
        ),
      // The moment that the first page was ranked at.
      unstable: ["nextCursor"],
    },
    {
      endpoint: "GET /api/personas",
      paths: ({ ids }) =>
        [
          "",
          "?sort=popular",
          "?sort=newest",
          "?sort=x",
          "?sort=newest&sort=popular",
          `?q=${ids.member}`,
          `?q=%20P%C3%89rsona%20%221%20`,
          "?q=%22&sort=newest",
          "?q=%20",
          "?q=nothing-at-all",
          "?q=%25%5C",
        ].map((query) => `/api/personas${query}`),
    },
  ],
};
