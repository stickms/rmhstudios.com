import type { Domain, World } from "./cases";
import { ago, put } from "./put";

const at = (world: World, name: string) => `${world.ids.member}-ca-${name}`;

async function seedRows(world: World) {
  const { member, other, admin } = world.ids;
  await put(world, "call_mute", [
    {
      id: at(world, "m1"),
      userId: member,
      mutedUserId: other,
      until: new Date("2030-01-01Z"),
    },
    {
      id: at(world, "m2"),
      userId: member,
      mutedUserId: admin,
      until: new Date("2029-01-01Z"),
    },
    {
      id: at(world, "m3"),
      userId: other,
      mutedUserId: member,
      until: ago(1),
    },
  ]);
  await put(world, "notification_preference", [
    {
      userId: member,
      callPrivacy: "nobody",
      callAnswerMode: "ring_reply",
      callBusyNote: "Out é",
    },
    { userId: admin, callPrivacy: "odd", callAnswerMode: "odd" },
  ]);
}

async function restore(world: World) {
  const { member, other, admin, banned } = world.ids;
  const readers = [member, other, admin, banned];
  await world.db.query(`delete from call_mute where "userId" = any($1)`, [
    readers,
  ]);
  await world.db.query(
    `delete from notification_preference where "userId" = any($1) and "userId" <> $2`,
    [readers, banned],
  );
  await seedRows(world);
}

const preferences = () => [
  {
    text: `select "userId", "callPrivacy", "callAnswerMode", "callBusyNote", likes, matrix::text from notification_preference order by 1`,
  },
];
const mutes = () => [
  {
    text: `select "userId", "mutedUserId", until > now() + interval '30 minutes' as long, until < now() + interval '2 days' as short from call_mute order by 1, 2`,
  },
];

export const calls: Domain = {
  name: "calls",
  async seed(world) {
    const { member, other, admin } = world.ids;
    await put(world, "user_profile", [
      {
        id: at(world, "up"),
        userId: admin,
        displayName: "Shown Admin",
        updatedAt: new Date(),
      },
    ]);
    const call = (
      name: string,
      callerId: string,
      calleeId: string,
      minutes: number,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(world, name),
      callerId,
      calleeId,
      status: "ENDED",
      durationSec: minutes,
      createdAt: ago(1, minutes),
      ...more,
    });
    await put(world, "call", [
      call("c1", member, other, 1),
      call("c2", other, member, 2, { status: "MISSED" }),
      call("c3", admin, member, 3, { conversationId: at(world, "conv") }),
      call("c4", other, admin, 4),
    ]);

    const community = at(world, "community");
    await put(world, "community", [
      {
        id: community,
        slug: community,
        name: "Callers",
        createdById: member,
      },
    ]);
    await put(
      world,
      "community_member",
      [member, other].map((userId) => ({
        id: at(world, `cm-${userId}`),
        communityId: community,
        userId,
      })),
    );
    const room = (name: string, more: Record<string, unknown> = {}) => ({
      id: at(world, name),
      hostId: member,
      origin: "ADHOC",
      status: "ENDED",
      createdAt: ago(2),
      startedAt: ago(2),
      endedAt: ago(1),
      peakParticipants: 3,
      ...more,
    });
    await put(world, "group_call", [
      room("g1"),
      room("g2", { origin: "PARTY", partyId: "party-1", hostId: other }),
      room("g3", { origin: "PROFILE", endedAt: null, status: "ACTIVE" }),
      room("g4", {
        origin: "COMMUNITY",
        communityId: community,
        status: "ACTIVE",
        endedAt: null,
        createdAt: ago(0, 3),
      }),
      // A Space nobody is in yet.
      room("g5", {
        origin: "COMMUNITY",
        communityId: community,
        status: "ACTIVE",
        endedAt: null,
        title: "A Space",
        createdAt: ago(0, 1),
      }),
    ]);
    const participant = (
      callId: string,
      userId: string,
      minutes: number,
      status = "LEFT",
    ) => ({
      callId: at(world, callId),
      userId,
      status,
      invitedAt: ago(2, minutes),
      joinedAt: ago(2, minutes),
      durationSec: minutes,
    });
    await put(world, "group_call_participant", [
      participant("g1", member, 10),
      participant("g1", other, 9),
      participant("g1", admin, 8),
      participant("g2", member, 20),
      participant("g3", member, 20),
      participant("g3", other, 1, "JOINED"),
      participant("g4", other, 1, "JOINED"),
      participant("g4", admin, 2, "JOINED"),
      participant("g4", member, 30),
    ]);
    await seedRows(world);
    return { community };
  },
  cases: [
    {
      endpoint: "GET /api/calls/history",
      paths: (world) =>
        [
          "",
          "take=2",
          `conversationId=${at(world, "conv")}`,
          "conversationId=",
          "conversationId=none",
          "take=0",
          "take=51",
          "take=",
          "take=1.5",
          `conversationId=${"x".repeat(65)}`,
        ].map((q) => `/api/calls/history?${q}`),
      anyOrder: ["inventory"],
    },
    { endpoint: "GET /api/calls/mute", paths: ["/api/calls/mute"] },
    {
      endpoint: "POST /api/calls/mute",
      paths: ["/api/calls/mute"],
      bodies: (world) => [
        { targetUserId: world.ids.other, duration: "1h" },
        { targetUserId: world.ids.banned, duration: "1w" },
        { targetUserId: world.ids.member, duration: "8h" },
        { targetUserId: "nobody", duration: "24h" },
        { targetUserId: world.ids.other, duration: "2h" },
        { duration: "1h" },
      ],
      before: restore,
      rows: mutes,
      // When it ends is the moment of the request.
      unstable: ["until"],
    },
    {
      endpoint: "DELETE /api/calls/mute",
      paths: ["/api/calls/mute"],
      bodies: (world) => [
        { targetUserId: world.ids.other },
        { targetUserId: "nobody" },
        {},
      ],
      before: restore,
      rows: mutes,
    },
    { endpoint: "GET /api/calls/privacy", paths: ["/api/calls/privacy"] },
    {
      endpoint: "PUT /api/calls/privacy",
      paths: ["/api/calls/privacy"],
      bodies: [{ callPrivacy: "everyone" }, { callPrivacy: "all" }, {}],
      before: restore,
      rows: preferences,
    },
    { endpoint: "GET /api/calls/answer", paths: ["/api/calls/answer"] },
    {
      endpoint: "PUT /api/calls/answer",
      paths: ["/api/calls/answer"],
      bodies: [
        { mode: "ring" },
        { mode: "reply_only", note: " Back\u202e soon \n é " },
        { mode: "ring", note: "   " },
        { mode: "ring", note: "x".repeat(801) },
        { mode: "ring", note: null },
        { mode: "loud" },
      ],
      before: restore,
      rows: preferences,
    },
    {
      endpoint: "GET /api/groupcalls/active",
      paths: (world) =>
        [
          `origin=community&originId=${at(world, "community")}`,
          "origin=community&originId=nothing",
          "origin=party&originId=party-1",
          "origin=adhoc&originId=a",
          "origin=community",
          "",
        ].map((q) => `/api/groupcalls/active?${q}`),
    },
    {
      endpoint: "GET /api/groupcalls/history",
      paths: (world) =>
        [
          "",
          "take=2",
          `take=2&cursor=${at(world, "g1")}`,
          `cursor=${at(world, "g3")}`,
          "cursor=nothing",
          "cursor=",
          "take=0",
          `cursor=${"x".repeat(65)}`,
        ].map((q) => `/api/groupcalls/history?${q}`),
    },
  ],
};
