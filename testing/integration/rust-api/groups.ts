import type { Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const id = ({ ids }: World, name: string) => `${ids.member}-m-${name}`;

/** `group` is of `member` (its admin), `other` (who owns it), and some more. `their-group` is of the others alone. */
export const groups: Domain = {
  name: "groups",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin, banned } = ids;
    const at = (name: string) => id(world, name);
    await people(db, [
      { id: at("g-guest"), name: 'Guest "G"', username: at("g-guest") },
    ]);
    await put(db, "user_profile", [
      {
        id: at("g-guest"),
        userId: at("g-guest"),
        displayName: "The guest",
        hideCountsOnMine: true,
        updatedAt: new Date(),
      },
    ]);
    await put(db, "user_inventory", [
      {
        id: at("g-i"),
        userId: at("g-guest"),
        itemId: "color.ocean",
        kind: "NAME_COLOR",
        equipped: true,
      },
    ]);
    const chat = (
      name: string,
      minutes: number,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(name),
      kind: "group",
      name: `Group ${name} "Ö"`,
      ownerId: other,
      lastMessageAt: ago(minutes, "minute"),
      ...more,
    });
    await put(db, "chat", [
      chat("group", 5, { disappearAfterSec: 60, themeKey: "forest" }),
      chat("their-group", 1),
      chat("unnamed", 4, { name: null, ownerId: null }),
      chat("seen", 3),
      chat("burnt", 6),
      chat("silent", 7),
      chat("long", 8, { ownerId: member }),
      chat("own-last", 9),
    ]);
    const joins = (
      name: string,
      who: string,
      more: Record<string, unknown> = {},
    ) => ({
      id: `${at(name)}-${who}`,
      chatId: at(name),
      userId: who,
      lastReadAt: ago(30, "minute"),
      ...more,
    });
    // `lastReadAt` is written by every look into a group, so each has a row that `before` puts back.
    await put(db, "chat_member", [
      joins("group", member, { role: "admin" }),
      joins("group", other),
      joins("group", at("g-guest"), { role: "nonsense" }),
      joins("group", banned),
      joins("their-group", other),
      joins("their-group", banned, { role: "admin" }),
      joins("unnamed", member),
      joins("seen", member, { lastReadAt: ago(1, "minute") }),
      joins("burnt", member),
      joins("silent", member),
      joins("long", member),
      joins("own-last", member),
      joins("own-last", admin),
    ]);
    const says = (
      name: string,
      chat: string,
      who: string,
      minutes: number,
      content: string,
      more = {},
    ) => ({
      id: at(name),
      chatId: at(chat),
      senderId: who,
      content,
      createdAt: ago(minutes, "minute"),
      ...more,
    });
    await put(db, "chat_message", [
      says("g1", "group", other, 20, 'Hello "all" \u2028 <b>', { read: true }),
      says("g2", "group", member, 19, "pictures", {
        imageUrls: ["/a.png", "/b.png"],
        imageAlts: [" one "],
        gifUrl: "https://g.if",
        gifAlt: "moves",
        replyCount: 2,
        forwardCount: 1,
      }),
      says("g3", "group", banned, 18, "poll", {
        pollQuestion: 'Which "one"?',
        pollOptions: ["a", "b", "c"],
      }),
      says("g4", "group", at("g-guest"), 17, "beside", {
        threadParentId: at("g2"),
      }),
      says("g5", "group", other, 16, "burnt", { expiresAt: ago(1, "minute") }),
      says("g6", "group", other, 15, "to burn", {
        expiresAt: new Date("2099-01-01"),
        gifAlt: "of nothing",
      }),
      says("g7", "group", at("g-guest"), 14, "by one who has left", {
        imageUrls: null,
        imageAlts: null,
        pollOptions: null,
      }),
      says("g8", "group", admin, 13, "by one who is no member"),
      says("g9", "group", other, 12, "changed the timer", {
        kind: "system",
        meta: { action: "timer", seconds: 60 },
      }),
      says("t1", "their-group", other, 3, "secret of theirs"),
      says("un1", "unnamed", other, 3, "unread"),
      says("s1", "seen", other, 3, "seen"),
      says("u1", "burnt", other, 3, "burnt", { expiresAt: new Date(0) }),
      says("u2", "burnt", other, 40, "before that, and read"),
      says("o1", "own-last", member, 2, "mine"),
      ...Array.from({ length: 205 }, (_, i) =>
        says(`l${i}`, "long", member, 1000 - (i >> 1), `n ${i}`),
      ),
    ]);
    await put(
      db,
      "chat_poll_vote",
      [
        [member, 1],
        [other, 1],
        [banned, 0],
      ].map(([userId, optionIdx], i) => ({
        id: at(`gv${i}`),
        messageId: at("g3"),
        userId,
        optionIdx,
      })),
    );
    await put(
      db,
      "chat_message_reaction",
      [other, member].map((userId, i) => ({
        id: at(`gr${i}`),
        messageId: at("g1"),
        userId,
        emoji: "🔥",
      })),
    );
    await put(db, "chat_pin", [
      {
        id: at("gp1"),
        scopeKey: `group:${at("group")}`,
        messageId: at("g7"),
        pinnedById: other,
      },
      {
        id: at("gp2"),
        scopeKey: `group:${at("group")}`,
        messageId: at("g5"),
        pinnedById: other,
      },
      {
        id: at("gp3"),
        scopeKey: `group:${at("group")}`,
        messageId: at("t1"),
        pinnedById: other,
      },
      {
        id: at("gp4"),
        scopeKey: `group:${at("their-group")}`,
        messageId: at("t1"),
        pinnedById: other,
      },
    ]);
    await put(db, "conversation_pref", [
      {
        userId: member,
        scopeKey: `group:${at("group")}`,
        hideReceipts: true,
        updatedAt: new Date(),
      },
    ]);
    await put(
      db,
      "chat_folder_item",
      ["group", "seen", "their-group"].map((name) => ({
        folderId: at("folder-chats"),
        scopeKey: `group:${at(name)}`,
      })),
    );
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/group-chats",
      paths: (world) => [
        "/api/group-chats",
        "/api/group-chats?filter=unread",
        "/api/group-chats?filter=x&folder=",
        ...["folder-chats", "folder-other", "folder-5", "none"].flatMap(
          (folder) => [
            `/api/group-chats?folder=${id(world, folder)}`,
            `/api/group-chats?folder=${id(world, folder)}&filter=unread`,
          ],
        ),
      ],
      before: readNothing,
    },
    {
      endpoint: "GET /api/group-chats/$id",
      paths: (world) => {
        const of = (name: string, query = "") =>
          `/api/group-chats/${id(world, name)}${query}`;
        return [
          of("group"),
          of("group", "?limit=2"),
          of("group", `?limit=2&before=${id(world, "g6")}`),
          // Of another group, and of one whose time is up.
          of("group", `?before=${id(world, "t1")}`),
          of("group", `?before=${id(world, "g5")}`),
          of("group", "?before=none"),
          of("group", "?before="),
          ...[
            "0",
            "-1",
            "1.9",
            "0.5",
            "x",
            "1e1",
            "Infinity",
            "-Infinity",
            "0x3",
            "%202",
          ].map((limit) => of("group", `?limit=${limit}`)),
          of("their-group"),
          of("unnamed"),
          of("silent"),
          of("long"),
          of("long", "?limit=205"),
          of("long", `?limit=199&before=${id(world, "l204")}`),
          // Direct conversations, `member`'s own too.
          of("d0"),
          `/api/group-chats/${id(world, `own-${world.ids.member}`)}`,
          "/api/group-chats/none",
        ];
      },
      before: readNothing,
      // Each look moves the reader's own row.
      anyOrder: ["members"],
      rows: (world) => [
        {
          text: 'select id, "lastReadAt" from chat_member where "chatId" = any($1) order by id',
          values: [
            ["group", "their-group", "unnamed", "silent", "long", "d0"].map(
              (name) => id(world, name),
            ),
          ],
        },
      ],
    },
  ],
};

/** A look into a group marks it as read. */
async function readNothing(world: World) {
  await world.db.query(
    `update chat_member set "lastReadAt" = case when "chatId" = any($2) then '2098-01-01' else '2026-01-01' end::timestamp
     where "userId" = any($1)`,
    [Object.values(world.ids), [id(world, "seen"), id(world, "burnt")]],
  );
}
