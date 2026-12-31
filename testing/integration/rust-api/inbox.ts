import type { Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const at = (world: World, name: string) => `${world.ids.member}-in-${name}`;

async function seedRows(world: World) {
  const { db, ids } = world;
  const { member, other, admin } = ids;
  await put(db, "chat_folder", [
    { id: at(world, "f1"), userId: member, name: "Work é", position: 0 },
    { id: at(world, "f2"), userId: member, name: "Full", position: 1 },
    { id: at(world, "theirs"), userId: other, name: "Theirs", position: 0 },
    ...Array.from({ length: 10 }, (_, n) => ({
      id: at(world, `a${n}`),
      userId: admin,
      name: `${n}`,
      position: n,
    })),
  ]);
  await put(db, "chat_folder_item", [
    { folderId: at(world, "f1"), scopeKey: `dm:${at(world, "dm")}` },
    ...Array.from({ length: 200 }, (_, n) => ({
      folderId: at(world, "f2"),
      scopeKey: `dm:x${n}`,
    })),
  ]);
  await put(db, "away_message", [
    {
      id: at(world, "away"),
      userId: member,
      body: "Gone",
      startsAt: ago(1, "day"),
      endsAt: new Date("2030-01-01Z"),
      tz: "UTC",
    },
  ]);
}

async function restore(world: World) {
  const { member, other, admin, banned } = world.ids;
  const readers = [member, other, admin, banned];
  await world.db.query(
    `delete from chat_folder where "userId" = any($1) and (id like '%-in-%' or id ~ '^c[0-9a-z]{24}$')`,
    [readers],
  );
  await world.db.query(`delete from away_message where id = $1`, [
    at(world, "away"),
  ]);
  await seedRows(world);
}

const rows = () => [
  {
    text: `select "userId", name, position from chat_folder order by 1, 3, 2, id`,
  },
  {
    text: `select "folderId", "scopeKey" from chat_folder_item where "scopeKey" not like 'dm:x%' order by 1, 2`,
  },
];

export const inbox: Domain = {
  name: "inbox",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin } = ids;
    await people(db, [{ id: at(world, "pal"), name: "Pal" }]);
    const chat = async (name: string, kind: string, members: string[]) => {
      await put(db, "chat", [
        {
          id: at(world, name),
          kind,
          dmKey: kind === "dm" ? members.join(":") : null,
          name: kind === "group" ? "Group" : null,
          lastMessageAt: ago(1, "day"),
        },
      ]);
      await put(
        db,
        "chat_member",
        members.map((userId, n) => ({
          id: at(world, `${name}-${n}`),
          chatId: at(world, name),
          userId,
          slot: kind === "dm" ? n + 1 : null,
        })),
      );
    };
    await chat("dm", "dm", [at(world, "pal"), member]);
    await chat("waiting", "dm", [other, member]);
    await chat("group", "group", [member, admin]);
    await chat("not-mine", "group", [other, admin]);
    await put(db, "message_request", [
      {
        id: at(world, "request"),
        chatId: at(world, "waiting"),
        senderId: other,
        recipientId: member,
        status: "pending",
      },
    ]);
    const message = (
      name: string,
      chatName: string,
      senderId: string,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(world, name),
      chatId: at(world, chatName),
      senderId,
      content: name,
      ...more,
    });
    await put(db, "chat_message", [
      message("m1", "dm", at(world, "pal")),
      message("m2", "dm", at(world, "pal")),
      message("m3", "dm", at(world, "pal"), { read: true }),
      message("m4", "dm", member),
      message("m5", "dm", at(world, "pal"), { expiresAt: ago(1, "day") }),
      message("m6", "waiting", other),
      message("m7", "group", admin),
    ]);
    await seedRows(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/messages/unread-count",
      paths: ["/api/messages/unread-count"],
      fresh: true,
    },
    {
      endpoint: "DELETE /api/messages/away",
      paths: ["/api/messages/away"],
      before: restore,
      rows: () => [
        { text: `select "userId", body from away_message order by 1` },
      ],
    },
    {
      endpoint: "POST /api/chat-folders",
      paths: ["/api/chat-folders"],
      bodies: [
        { name: " New é " },
        { name: " " },
        { name: "x".repeat(41) },
        {},
      ],
      before: restore,
      rows,
    },
    {
      endpoint: "PATCH /api/chat-folders/$id",
      paths: (world) =>
        [at(world, "f1"), at(world, "theirs"), "nothing"].map(
          (id) => `/api/chat-folders/${id}`,
        ),
      bodies: [{ name: " Renamed " }, { name: "" }],
      before: restore,
      rows,
    },
    {
      endpoint: "DELETE /api/chat-folders/$id",
      paths: (world) =>
        [at(world, "f1"), at(world, "theirs"), "nothing"].map(
          (id) => `/api/chat-folders/${id}`,
        ),
      before: restore,
      rows,
    },
    {
      endpoint: "PUT /api/chat-folders/$id/items",
      paths: (world) =>
        [at(world, "f1"), at(world, "f2"), at(world, "theirs")].map(
          (id) => `/api/chat-folders/${id}/items`,
        ),
      bodies: (world) => [
        { chat: { kind: "group", id: at(world, "group") }, member: true },
        { chat: { kind: "group", id: at(world, "not-mine") }, member: true },
        { chat: { kind: "dm", id: at(world, "group") }, member: true },
        { chat: { kind: "dm", id: at(world, "dm") }, member: true },
        { chat: { kind: "dm", id: at(world, "waiting") }, member: true },
        { chat: { kind: "dm", id: at(world, "dm") }, member: false },
        { chat: { kind: "space", id: "a" }, member: true },
        { chat: { kind: "dm", id: "" }, member: true },
        { member: true },
      ],
      before: restore,
      rows,
    },
  ],
};
