import type { Domain } from "./cases";
import { ago, put } from "./put";

export const saves: Domain = {
  name: "saves",
  async seed(world) {
    const { member, other, admin, banned } = world.ids;
    const at = (name: string) => `${member}-${name}`;
    const updatedAt = new Date();
    // `other` has the plan that clears up in bulk, `admin` had it.
    await put(world, "Subscription", [
      { id: at("pro"), plan: "pro", referenceId: other, status: "active" },
      {
        id: at("was-pro"),
        plan: "pro",
        referenceId: admin,
        status: "canceled",
      },
    ]);
    const save = (
      userId: string,
      gameId: string,
      saveData: unknown,
      minutes = 0,
    ) => ({
      id: at(`save-${userId === member ? "" : userId}${gameId}`),
      userId,
      gameId,
      saveData: JSON.stringify(saveData),
      updatedAt: ago(1, minutes),
    });
    await put(world, "game_save", [
      save(member, "vega", { state: { wave: 7, progress: 40 }, name: "é" }, 1),
      save(member, "hearthworks", { day: 34.4, score: 9 }, 2),
      save(member, "balatro", { files: [] }, 3),
      save(member, "gone-game", { level: 3 }, 4),
      save(member, "nightrail", { level: 0, floor: 1e21, percent: 0.6 }, 5),
      save(member, "void-breaker", [1], 6),
      save(
        member,
        "portal",
        { data: { score: 1 }, score: "2", completion: 150 },
        7,
      ),
      save(other, "vega", { chapter: 2 }),
    ]);
    await put(world, "game_save_snapshot", [
      ...[1, 2, 3].map((n) => ({
        userId: member,
        gameId: "vega",
        saveData: "{}",
        sizeBytes: 2,
        reason: "auto",
        createdAt: ago(n),
      })),
      {
        userId: member,
        gameId: "neon-driftway",
        saveData: "{}",
        sizeBytes: 2,
        reason: "auto",
      },
      {
        userId: other,
        gameId: "hearthworks",
        saveData: "{}",
        sizeBytes: 2,
        reason: "auto",
      },
    ]);
    const feedback = (name: string, more: Record<string, unknown>) => ({
      id: at(name),
      userId: member,
      category: "bug",
      message: "It broke",
      adminNote: "never to be seen",
      createdAt: ago(3),
      ...more,
    });
    await put(world, "feedback", [
      feedback("f1", { message: `\r\n  \n ${"é".repeat(118)}👍👍 \r\nmore` }),
      feedback("f2", { message: "x".repeat(121), createdAt: ago(3) }),
      feedback("f3", {
        message: " ",
        status: "closed",
        outcome: "fixed",
        reply: "Done <b>",
        repliedAt: ago(1),
      }),
      feedback("f4", { userId: other, message: "theirs" }),
      ...Array.from({ length: 101 }, (_, n) =>
        feedback(`f-a${n}`, {
          userId: admin,
          message: `${n}`,
          createdAt: ago(1, n >> 1),
        }),
      ),
    ]);
    const operation = (
      name: string,
      filter: unknown,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(name),
      userId: other,
      kind: "delete-posts",
      filter: JSON.stringify(filter),
      status: "DONE",
      total: 9,
      processed: 4,
      createdAt: ago(1, 30),
      ...more,
    });
    await put(world, "bulk_operation", [
      operation("op1", {
        tag: "é_1",
        onlyReplies: false,
        maxLikes: 3,
        before: "2024-02-29T01:02:03.4567Z",
        olderThanDays: 0,
      }),
      operation(
        "op2",
        { before: "2023-02-29T01:02:03Z" },
        { kind: "something" },
      ),
      operation(
        "op3",
        { more: 1, tag: "a" },
        {
          kind: "unfollow",
          status: "FAILED",
          error: 'Stopped "here"',
          finishedAt: ago(0),
        },
      ),
      operation("op4", null, { reclaims: 3 }),
      operation("op5", { olderThanDays: 1.5 }),
      operation("op6", {}, { userId: member }),
      ...Array.from({ length: 18 }, (_, n) =>
        operation(`op-n${n}`, { maxLikes: n }, { createdAt: ago(1, n >> 1) }),
      ),
    ]);

    const post = (
      name: string,
      days: number,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(name),
      userId: member,
      content: `Bin  ${name}`,
      createdAt: ago(200),
      deletedAt: ago(days),
      updatedAt,
      ...more,
    });
    await put(world, "rmheet", [
      post("bin-1", 1, {
        content: `a \n b ${"é".repeat(153)}👍👍👍`,
        deletedBy: "author",
        imageUrls: ["/a", "/b"],
      }),
      post("bin-2", 29.5),
      post("bin-3", 40),
      post("bin-4", 100),
      post("bin-admin", 2, { deletedBy: "author", deletedByAdmin: true }),
      post("bin-mod", 2, { deletedBy: "moderator" }),
      post("bin-system", 2, { deletedBy: "system" }),
      post("bin-held", 2, { deletedBy: "automod_hold" }),
      post("bin-quotes", 3, { originalId: at("plain") }),
      post("bin-quotes-gone", 3, { originalId: at("deleted") }),
      post("bin-in-thread", 4, { threadRootId: at("no-root") }),
      post("bin-in-thread-2", 4, {
        threadRootId: at("deleted"),
        originalId: at("plain"),
      }),
      post("bin-in-thread-3", 4, { threadRootId: at("plain") }),
      post("bin-other", 1, { userId: other }),
      // More than a page, some of one moment.
      ...Array.from({ length: 40 }, (_, n) =>
        post(`bin-a${n}`, 0, {
          userId: admin,
          deletedAt: new Date(Date.UTC(2026, 0, 1 + (n >> 2))),
        }),
      ),
    ]);
    const comment = (
      name: string,
      days: number,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(name),
      userId: member,
      rmheetId: at("plain"),
      content: `Said ${name}`,
      createdAt: ago(200),
      deletedAt: ago(days),
      updatedAt,
      ...more,
    });
    await put(world, "rmheet_comment", [
      comment("c-live", 1, { deletedAt: null }),
      comment("c-1", 1.5),
      comment("c-2", 1.5, { rmheetId: at("deleted") }),
      comment("c-3", 1.5, { parentId: at("c-live") }),
      comment("c-4", 5, { parentId: at("c-1") }),
      comment("c-5", 5, { deletedByAdmin: true, deletedBy: "author" }),
      ...Array.from({ length: 40 }, (_, n) =>
        comment(`c-a${n}`, 0, {
          userId: admin,
          deletedAt: new Date(Date.UTC(2026, 0, 1 + (n >> 3))),
        }),
      ),
    ]);
    return {};
  },
  cases: [
    { endpoint: "GET /api/game-saves", paths: ["/api/game-saves"] },
    { endpoint: "GET /api/feedback/mine", paths: ["/api/feedback/mine"] },
    { endpoint: "GET /api/bulk", paths: ["/api/bulk"] },
    {
      endpoint: "GET /api/trash",
      paths: ({ ids }) => {
        const at = (name: string) => `${ids.member}-${name}`;
        return [
          "",
          "kind=post",
          "kind=comment",
          `cursor=${at("bin-a20")}~${at("c-a20")}`,
          `cursor=${at("bin-a20")}~`,
          `cursor=~${at("c-a20")}`,
          `cursor=${at("bin-a20")}&kind=comment`,
          `cursor=${at("bin-a1")}~${at("c-a1")}~x`,
          // One that is not deleted, one of somebody else, and none.
          `cursor=${at("plain")}~${at("c-live")}`,
          `cursor=${at("bin-other")}`,
          "cursor=nothing~nothing",
          "cursor=~",
          "cursor=",
          "kind=",
          "kind=posts",
          `cursor=${"x".repeat(120)}`,
          `cursor=${"x".repeat(121)}`,
        ].map((query) => `/api/trash?${query}`);
      },
    },
  ],
};
