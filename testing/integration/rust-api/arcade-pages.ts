import type { Case, Domain } from "./cases";
import { insert } from "./insert";

const GAME = "laundry-sort";
const OTHER = "void-breaker";

/** Follows, backlog, notes, reviews, guides and tips, as they were before each request. */
const rows: Case["before"] = async ({ db, ids }) => {
  const all = Object.values(ids);
  const at = (name: string) => `${ids.member}-${name}`;
  for (const table of [
    "game_play_status",
    "game_follow",
    "game_review",
    "achievement_tip",
    "game_playtime",
    "feature_restriction",
    "follow",
  ]) {
    const column = table === "follow" ? "followerId" : "userId";
    await db.query(`delete from ${table} where "${column}" = any($1)`, [all]);
  }
  await db.query('delete from game_guide where "authorId" = any($1)', [all]);
  await db.query("delete from game_patch_note where id like $1", [
    `${ids.member}%`,
  ]);
  await db.query(`delete from admin_audit_log where "targetId" like $1`, [
    `${ids.member}%`,
  ]);
  await db.query("delete from content_award where id like $1", [
    `${ids.member}%`,
  ]);
  const t = (n: number) => `2026-01-0${n}T00:00:00.000`;
  await insert(db, "game_play_status", [
    ...all.map((userId, n) => ({
      id: at(`s${n}`),
      userId,
      gameId: GAME,
      status: n === 0 ? "playing" : "finished",
      finishMinutes: n * 7 + 3,
      updatedAt: t(1),
    })),
  ]);
  await insert(db, "game_follow", [
    { userId: ids.member, gameId: GAME },
    { userId: ids.other, gameId: GAME },
    { userId: ids.admin, gameId: "gone-title" },
  ]);
  await insert(
    db,
    "game_patch_note",
    Array.from({ length: 24 }, (_, n) => ({
      id: at(`n${String(n).padStart(2, "0")}`),
      gameId: GAME,
      version: `v${n} ${ids.member.slice(-12)}`,
      title: `Note "${n}" é`,
      body: "b",
      createdAt: `2030-01-01T00:00:${String(Math.floor(n / 2)).padStart(2, "0")}.000`,
    })),
  );
  const review = (
    n: string,
    userId: string,
    stars: number,
    moderated = false,
    body: string | null = "é <b>",
  ) => ({
    id: at(`r${n}`),
    userId,
    gameId: GAME,
    stars,
    body,
    createdAt: t(Number(n) + 1),
    updatedAt: t(5),
    moderatedAt: moderated ? t(6) : null,
  });
  await insert(db, "game_review", [
    review("0", ids.member, 5),
    review("1", ids.other, 4, false, null),
    review("2", ids.admin, 2),
    review("3", ids.banned, 1, true),
  ]);
  await insert(db, "game_review_vote", [
    { reviewId: at("r1"), userId: ids.member, helpful: true },
    { reviewId: at("r1"), userId: ids.admin, helpful: true },
    { reviewId: at("r2"), userId: ids.member, helpful: false },
    { reviewId: at("r2"), userId: ids.other, helpful: true },
  ]);
  await insert(
    db,
    "game_playtime",
    [ids.member, ids.other, ids.admin].map((userId, n) => ({
      userId,
      gameId: GAME,
      totalSeconds: 100 + n,
      lastHeartbeatAt: t(1),
      lastPlayedAt: t(1),
    })),
  );
  await db.query(
    `update "user" set "playtimePrivacy" = case id when $1 then 'followers' when $2 then 'public' else 'private' end where id = any($3)`,
    [ids.other, ids.admin, all],
  );
  await insert(db, "follow", [
    { id: at("f"), followerId: ids.member, followingId: ids.other },
  ]);
  await insert(
    db,
    "content_award",
    ["gold", "gold", "silver"].map((awardId, n) => ({
      id: at(`a${n}`),
      awardId,
      giverId: ids.member,
      entityType: "review",
      entityId: at("r1"),
    })),
  );
  await insert(
    db,
    "game_guide",
    [
      ["g0", ids.member, true, false],
      ["g1", ids.member, false, false],
      ["g2", ids.other, true, false],
      ["g3", ids.other, true, true],
      ["g4", ids.other, false, false],
    ].map(([name, authorId, published, moderated], n) => ({
      id: at(name as string),
      authorId,
      gameId: GAME,
      title: `Guide ${n}`,
      body: "b",
      published,
      updatedAt: t(n + 1),
      moderatedAt: moderated ? t(6) : null,
    })),
  );
  const achievement = "social.first_post";
  await insert(
    db,
    "achievement_tip",
    [
      ["t0", ids.member, 3, false],
      ["t1", ids.other, 9, false],
      ["t2", ids.other, 2, true],
      ["t3", ids.admin, 0, false],
      ["t4", ids.admin, 0, false],
      ["t5", ids.admin, 0, false],
    ].map(([name, userId, votes, moderated], n) => ({
      id: at(name as string),
      achievementId: achievement,
      userId,
      body: `tip number ${n} é`,
      votes,
      createdAt: t(n + 1),
      moderatedAt: moderated ? t(6) : null,
    })),
  );
  await insert(db, "achievement_tip_vote", [
    { tipId: at("t1"), userId: ids.member },
  ]);
  await insert(db, "feature_restriction", [
    {
      id: at("x0"),
      userId: ids.banned,
      feature: "comment",
      reason: "r",
      expiresAt: "2031-01-01T00:00:00.000",
    },
    {
      id: at("x1"),
      userId: ids.admin,
      feature: "comment",
      reason: "r",
      expiresAt: null,
    },
  ]);
};

const of =
  (table: string, columns: string, who = "userId"): Case["rows"] =>
  ({ ids }) => [
    {
      text: `select ${columns} from ${table} where "${who}" = any($1) order by 1, 2, 3`,
      values: [Object.values(ids)],
    },
  ];
const paths = (...list: string[]): string[] => list;
const fresh = { before: rows, fresh: true } as const;

export const gamePages: Domain = {
  name: "arcade-pages",
  cases: [
    {
      endpoint: "GET /api/arcade/backlog",
      paths: paths(
        ...[GAME, OTHER, "nothing", "x".repeat(65)].map(
          (g) => `/api/arcade/backlog?gameId=${g}`,
        ),
        "/api/arcade/backlog",
      ),
      ...fresh,
    },
    {
      endpoint: "PUT /api/arcade/backlog",
      paths: paths("/api/arcade/backlog"),
      bodies: [
        { gameId: GAME, status: "finished", finishMinutes: 60000 },
        { gameId: GAME, status: "completed", finishMinutes: null },
        { gameId: OTHER, status: "want", finishMinutes: 5 },
        { gameId: GAME, status: "finished", finishMinutes: 60001 },
        { gameId: GAME, status: "finished", finishMinutes: 1.5 },
        { gameId: GAME, status: "done" },
        { gameId: "nothing", status: "want" },
        { status: "want" },
      ],
      ...fresh,
      rows: of(
        "game_play_status",
        '"userId", "gameId", status, "finishMinutes"',
      ),
    },
    {
      endpoint: "DELETE /api/arcade/backlog",
      paths: paths(
        `/api/arcade/backlog?gameId=${GAME}`,
        "/api/arcade/backlog?gameId=nothing",
        "/api/arcade/backlog",
      ),
      ...fresh,
      rows: of("game_play_status", '"userId", "gameId", status'),
    },
    ...(["GET", "PUT", "DELETE"] as const).map((method): Case => ({
      endpoint: `${method} /api/games/$gameId/follow`,
      paths: paths(
        ...[GAME, OTHER, "gone-title", "nothing"].map(
          (g) => `/api/games/${g}/follow`,
        ),
      ),
      ...fresh,
      ...(method === "GET"
        ? {}
        : { rows: of("game_follow", '"userId", "gameId", 1') }),
    })),
    {
      endpoint: "GET /api/games/$gameId/updates",
      paths: ({ ids }) =>
        [
          "",
          `cursor=1893456009000_${ids.member}-n18`,
          "cursor=0_a",
          "cursor=999999999999999_zz",
          "cursor=junk",
          "cursor=",
          `cursor=${"1".repeat(81)}`,
        ]
          .map((q) => `/api/games/${GAME}/updates?${q}`)
          .concat("/api/games/nothing/updates"),
      ...fresh,
    },
    {
      endpoint: "GET /api/arcade/patch-notes/admin/$gameId",
      paths: paths(
        `/api/arcade/patch-notes/admin/${GAME}`,
        "/api/arcade/patch-notes/admin/nothing",
      ),
      ...fresh,
    },
    {
      endpoint: "GET /api/arcade/patch-notes",
      paths: paths(
        `/api/arcade/patch-notes?path=%2F${GAME}`,
        "/api/arcade/patch-notes?path=%2Fvoid-breaker",
        "/api/arcade/patch-notes?path=%2Fnothing",
        "/api/arcade/patch-notes?path=",
        "/api/arcade/patch-notes",
      ),
      ...fresh,
    },
    {
      endpoint: "PATCH /api/arcade/patch-notes/$id",
      paths: ({ ids }) => [
        `/api/arcade/patch-notes/${ids.member}-n03`,
        "/api/arcade/patch-notes/nothing",
      ],
      bodies: [
        { title: " New ", body: "é" },
        { title: "", body: "x" },
        { title: "t" },
      ],
      ...fresh,
      rows: ({ ids }) => [
        {
          text: "select id, title, body, version from game_patch_note where id like $1 order by id",
          values: [`${ids.member}%`],
        },
        {
          text: `select action, "targetType", "targetId", detail from admin_audit_log where "adminId" = $1 and "targetId" like $2 order by 1, 3, "createdAt"`,
          values: [ids.admin, `${ids.member}%`],
        },
      ],
    },
    {
      endpoint: "DELETE /api/arcade/patch-notes/$id",
      paths: ({ ids }) => [
        `/api/arcade/patch-notes/${ids.member}-n03`,
        "/api/arcade/patch-notes/nothing",
      ],
      ...fresh,
      rows: ({ ids }) => [
        {
          text: "select id from game_patch_note where id like $1 order by id",
          values: [`${ids.member}%`],
        },
      ],
    },
    {
      endpoint: "GET /api/games/$id/reviews",
      paths: paths(
        ...["", "?sort=recent", "?sort=helpful", "?sort=x&sort=recent"].map(
          (q) => `/api/games/${GAME}/reviews${q}`,
        ),
        `/api/games/${OTHER}/reviews`,
        "/api/games/nothing/reviews",
      ),
      ...fresh,
    },
    {
      endpoint: "PUT /api/games/$id/review",
      paths: paths(
        `/api/games/${GAME}/review`,
        `/api/games/${OTHER}/review`,
        "/api/games/nothing/review",
      ),
      bodies: [
        { stars: 3, body: "  trimmed é " },
        { stars: 1, body: "" },
        { stars: 5, body: null },
        { stars: 5, body: "x".repeat(2001) },
        { stars: 0 },
        { stars: 6 },
        { stars: 2.5 },
        { body: "x" },
      ],
      ...fresh,
      rows: of("game_review", '"userId", "gameId", stars, body, "moderatedAt"'),
    },
    {
      endpoint: "DELETE /api/games/$id/review",
      paths: paths(`/api/games/${GAME}/review`, "/api/games/nothing/review"),
      ...fresh,
      rows: of("game_review", '"userId", "gameId", stars'),
    },
    {
      endpoint: "GET /api/games/$id/guides",
      paths: paths(
        `/api/games/${GAME}/guides`,
        `/api/games/${OTHER}/guides`,
        "/api/games/nothing/guides",
      ),
      ...fresh,
    },
    {
      endpoint: "GET /api/arcade/tips",
      paths: paths(
        "/api/arcade/tips?achievementId=social.first_post",
        "/api/arcade/tips?achievementId=social.first_follower",
        "/api/arcade/tips?achievementId=nothing",
        "/api/arcade/tips",
      ),
      ...fresh,
    },
    {
      endpoint: "POST /api/arcade/tips",
      paths: paths("/api/arcade/tips"),
      bodies: [
        { achievementId: "social.first_post", body: "  long enough é  " },
        { achievementId: "social.first_post", body: "short" },
        { achievementId: "social.first_post", body: "x".repeat(501) },
        { achievementId: "nothing", body: "long enough" },
        {},
      ],
      ...fresh,
      rows: of("achievement_tip", '"userId", body, votes', "userId"),
      unstable: ["id"],
    },
    {
      endpoint: "PUT /api/arcade/tips",
      paths: paths("/api/arcade/tips"),
      bodies: ({ ids }) => [
        ...["t0", "t1", "t2", "t3", "nothing"].map((t) => ({
          tipId: `${ids.member}-${t}`,
        })),
        { tipId: "x".repeat(41) },
        {},
      ],
      ...fresh,
      rows: ({ ids }) => [
        {
          text: 'select id, votes from achievement_tip where "userId" = any($1) order by id',
          values: [Object.values(ids)],
        },
        {
          text: 'select "tipId", "userId" from achievement_tip_vote where "userId" = any($1) order by 1, 2',
          values: [Object.values(ids)],
        },
      ],
    },
  ],
};
