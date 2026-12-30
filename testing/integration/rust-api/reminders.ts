import type { Case, Domain } from "./cases";
import { ago, put } from "./put";

const some: Case["before"] = async (world) => {
  const { db, ids } = world;
  await db.query('delete from reminder where "userId" = any($1)', [
    Object.values(ids),
  ]);
  const row = (name: string, userId: string, days: number, more = {}) => ({
    id: `rm-${name}`,
    userId,
    kind: "page",
    targetId: name,
    label: name,
    url: "/x",
    remindAt: ago(-days),
    createdAt: ago(1),
    ...more,
  });
  await put(world, "reminder", [
    row("late", ids.member, 9),
    row("soon", ids.member, 2),
    row("fired", ids.member, 1, { firedAt: ago(1) }),
    row("theirs", ids.other, 1),
    // As many as one may have waiting.
    ...Array.from({ length: 200 }, (_, n) => row(`a${n}`, ids.admin, 3 + n)),
  ]);
  await db.query(`delete from notification where id = 'rm-n'`);
  await db.query(
    `insert into notification (id, "userId", type, "createdAt") values ('rm-n', $1, 'SYSTEM', '2001-01-01')`,
    [ids.member],
  );
};
const stored: Case["rows"] = ({ ids }) => [
  {
    text: `select "userId", kind, "targetId", label, url, note, "remindAt", "firedAt" from reminder where "userId" = any($1) and "targetId" not like 'a%' order by 1, 2, 3`,
    values: [Object.values(ids)],
  },
  { text: `select id, read from notification where id = 'rm-n'` },
];

export const reminders: Domain = {
  name: "reminders",
  cases: [
    { endpoint: "GET /api/reminders", paths: ["/api/reminders"], before: some },
    {
      endpoint: "POST /api/reminders",
      paths: ["/api/reminders"],
      bodies: () => {
        const later = new Date(Date.now() + 86_400_000).toISOString();
        const body = (more: Record<string, unknown>) => ({
          kind: "page",
          targetId: "new",
          label: "  A label ",
          url: "/a/b?c=1",
          remindAt: later,
          ...more,
        });
        return [
          body({}),
          body({ targetId: "soon", note: " n " }),
          body({ targetId: "fired", note: "" }),
          body({ kind: "notification", targetId: "rm-n" }),
          body({ remindAt: later.replace("Z", "+00:00") }),
          body({ remindAt: new Date(Date.now() - 1000).toISOString() }),
          body({ remindAt: "2999-01-01T00:00:00Z" }),
          body({ remindAt: "2999-01-01T00:00:00" }),
          body({ url: "//x" }),
          body({ url: "/a b" }),
          body({ url: "https://x" }),
          body({ label: "   " }),
          body({ label: "x".repeat(141) }),
          body({ kind: "other" }),
          body({ targetId: "" }),
          {},
        ];
      },
      before: some,
      rows: stored,
    },
    {
      endpoint: "DELETE /api/reminders/$id",
      paths: [
        "/api/reminders/rm-soon",
        "/api/reminders/rm-theirs",
        "/api/reminders/none",
      ],
      before: some,
      rows: stored,
    },
  ],
};
