import type { Domain, World } from "./cases";
import { club, clubId } from "./club";
import { insert } from "./insert";

const id = (world: World, name: string) => clubId(world, `note-${name}`);
/** By `admin`: open to all, deleted, the author's alone, in a private club, and one with ten notes. */
const POSTS = ["open", "gone", "own", "hidden", "full"] as const;
/** `rated` needs one more vote of somebody who disagrees to show. */
const NOTES = ["rated", "shown", "pending", "buried"] as const;

async function reset(world: World) {
  const { db, ids } = world;
  const posts = POSTS.map((post) => id(world, post));
  await db.query(`delete from context_note where "postId" = any($1)`, [posts]);
  await db.query(
    `update rmheet set "hasNote" = (id = $2), "updatedAt" = '2026-01-01' where id = any($1)`,
    [posts, id(world, "open")],
  );
  const authors = [ids.admin, ids.other, ids.banned, ids.admin];
  await insert(
    db,
    "context_note",
    NOTES.map((note, i) => ({
      id: id(world, note),
      postId: id(world, "open"),
      authorId: i === 3 ? ids.member : authors[i],
      body: `Note ${note} "quoted" 👍`,
      visible: note === "shown",
      hidden: note === "buried",
      createdAt: `2026-01-01T00:0${i}:00`,
    })),
  );
  await insert(
    db,
    "context_note_rating",
    [ids.other, ids.banned].map((raterId, i) => ({
      id: id(world, `rating${i}`),
      noteId: id(world, "rated"),
      raterId,
      helpful: true,
    })),
  );
  await insert(
    db,
    "context_note",
    Array.from({ length: 10 }, (_, i) => ({
      id: id(world, `full${i}`),
      postId: id(world, "full"),
      authorId: id(world, `writer${i}`),
      body: "one of ten",
      createdAt: `2026-01-01T00:0${i}:00`,
    })),
  );
}

const rows = (world: World) => {
  const posts = POSTS.map((post) => id(world, post));
  return [
    {
      text: `select "postId", "authorId", body, "helpfulCount", "notCount", visible, hidden from context_note
        where "postId" = any($1) order by "postId", "authorId"`,
      values: [posts],
    },
    {
      text: `select n."authorId", r."raterId", r.helpful from context_note_rating r
        join context_note n on n.id = r."noteId" where n."postId" = any($1) order by 1, 2`,
      values: [posts],
    },
    {
      text: `select id, "hasNote", "updatedAt" > '2026-01-02' as touched from rmheet where id = any($1) order by id`,
      values: [posts],
    },
  ];
};

export const contextNotes: Domain = {
  name: "context-notes",
  async seed(world) {
    const { db, ids } = world;
    await club(world, "noted");
    await insert(
      db,
      "rmheet",
      POSTS.map((post) => ({
        id: id(world, post),
        userId: ids.admin,
        content: `post ${post}`,
        audience: post === "own" ? "PRIVATE" : "PUBLIC",
        communityId: post === "hidden" ? clubId(world, "notedshut") : null,
        deletedAt: post === "gone" ? "2026-01-01" : null,
        updatedAt: "2026-01-01",
      })),
    );
    await insert(
      db,
      "user",
      Array.from({ length: 10 }, (_, i) => ({
        id: id(world, `writer${i}`),
        name: "w",
        email: `${id(world, `writer${i}`)}@example.test`,
        updatedAt: "2026-01-01",
      })),
    );
    await reset(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/context-notes",
      paths: (world) => [
        ...[...POSTS, "none"].map(
          (post) => `/api/context-notes?postId=${id(world, post)}`,
        ),
        "/api/context-notes",
        "/api/context-notes?postId=",
        `/api/context-notes?postId=${"x".repeat(41)}`,
      ],
    },
    {
      endpoint: "POST /api/context-notes",
      paths: ["/api/context-notes"],
      bodies: (world) => [
        ...[...POSTS, "none"].map((post) => ({
          postId: id(world, post),
          body: "  Some more context  ",
        })),
        { postId: id(world, "open"), body: "  short   " },
        { postId: id(world, "open"), body: "x".repeat(501) },
        {},
      ],
      before: reset,
      rows,
    },
    {
      endpoint: "DELETE /api/context-notes/$id",
      paths: (world) =>
        [...NOTES, "none"].map(
          (note) => `/api/context-notes/${id(world, note)}`,
        ),
      before: reset,
      rows,
    },
    {
      endpoint: "POST /api/context-notes/$id/rate",
      paths: (world) =>
        [...NOTES, "none"].map(
          (note) => `/api/context-notes/${id(world, note)}/rate`,
        ),
      bodies: [{ helpful: true }, { helpful: false }, { helpful: "yes" }, {}],
      before: reset,
      rows,
      atOnce: true,
    },
  ],
};
