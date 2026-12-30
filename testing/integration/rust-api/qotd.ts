import type { Domain } from "./cases";
import { ago, put } from "./put";

const day = (n: number) => ago(n).toISOString().slice(0, 10);

export const qotd: Domain = {
  name: "qotd",
  async seed(world) {
    const { member, other } = world.ids;
    const updatedAt = new Date();
    await put(world, "user", [
      {
        id: "rmh-qotd",
        name: "Question of the Day",
        handle: "rmhqotd",
        updatedAt,
      },
    ]);
    // Today and two days before have their posts. One has a question of its own.
    for (const [n, answers] of [
      [0, 2],
      [1, 0],
      [3, 7],
    ] as const) {
      await put(world, "rmheet", [
        {
          id: `qotd-${n}`,
          userId: "rmh-qotd",
          content: "?",
          kind: "qotd",
          commentCount: answers,
          createdAt: ago(n),
          updatedAt,
        },
      ]);
      await put(world, "qotd_thread", [
        { dayKey: day(n), postId: `qotd-${n}` },
      ]);
    }
    await put(world, "qotd_prompt", [
      { id: "qotd-p1", text: 'A "question"?', dayKey: day(1) },
      { id: "qotd-p2", text: "Another?", dayKey: day(5) },
    ]);
    await put(world, "rmheet_comment", [
      {
        id: "qotd-c1",
        rmheetId: "qotd-0",
        userId: member,
        content: "a",
        updatedAt,
      },
      {
        id: "qotd-c2",
        rmheetId: "qotd-0",
        userId: member,
        content: "b",
        updatedAt,
        deletedAt: updatedAt,
      },
    ]);
    // A day from before the posts, answered with posts of their own.
    await put(world, "rmheet", [
      { id: "qotd-old", userId: other, content: "old", updatedAt },
    ]);
    await put(world, "qotd_answer", [
      { postId: "qotd-old", userId: other, dayKey: day(6) },
    ]);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/qotd/today",
      paths: ["/api/qotd/today"],
      fresh: true,
    },
    {
      endpoint: "GET /api/qotd/archive",
      paths: ["/api/qotd/archive"],
      fresh: true,
    },
    {
      endpoint: "GET /api/qotd/thread",
      // Days that have their post: one that has none is written by Node.
      paths: [
        "",
        `?day=${day(0)}`,
        `?day=${day(1)}`,
        `?day=${day(3)}`,
        `?day=${day(30)}`,
        `?day=${day(-1)}`,
        "?day=2026-02-31",
        "?day=x",
        "?day=",
      ].map((query) => `/api/qotd/thread${query}`),
      fresh: true,
    },
  ],
};
