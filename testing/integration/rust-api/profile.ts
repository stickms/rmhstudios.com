import Redis from "ioredis";
import type { Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const id = ({ ids }: World, name: string) => `${ids.member}-w-${name}`;

/** Whom the readers look at. Each differs in one thing, which its name says. */
const PEOPLE = [
  "full",
  "empty",
  "followers",
  "mutuals",
  "nobody",
  "unknown",
  "game",
  "quiet-game",
  "tube",
  "away",
  "long-gone",
  "leaving",
  "muted",
  "blocked",
  "blocking",
  "lists-mutual",
  "lists-me",
  "lists-odd",
  "status-over",
  "status-emoji",
  "born-yesterday",
  "broken",
] as const;

/** Who is here now is in Redis alone, and `forget` empties it. */
let redis: Redis | undefined;
async function here(world: World) {
  if (!process.env.REDIS_URL) return;
  redis ??= new Redis(process.env.REDIS_URL);
  const minute = Math.floor(Date.now() / 60_000);
  const now = [
    "followers",
    "mutuals",
    "nobody",
    "unknown",
    "game",
    "quiet-game",
    "tube",
  ].map((name) => id(world, name));
  for (const at of [minute, minute + 1])
    await redis.sadd(`presence:min:${at}`, ...now, world.ids.other);
  const does = (name: string, activity: unknown) =>
    redis!.set(
      `presence:activity:${id(world, name)}`,
      JSON.stringify(activity),
      "PX",
      60_000,
    );
  await does("game", {
    kind: "game",
    gameId: "altair",
    label: 'Playing "Altair" 👾',
  });
  await does("quiet-game", {
    kind: "game",
    gameId: "altair",
    label: "A secret",
  });
  await does("nobody", { kind: "game", gameId: "altair", label: "A secret" });
  await does("tube", { kind: "tube_room", roomId: "x", label: "A secret" });
}

async function persons(world: World) {
  const { db, ids } = world;
  const { member, other, admin } = ids;
  const at = (name: string) => id(world, name);
  const today = new Date();
  const user = (name: string, more: Record<string, unknown> = {}) => ({
    id: at(name),
    name: `Person ${name}`,
    handle: `${at(name).toLowerCase()}`,
    createdAt: new Date("2025-01-02T03:04:05.006Z"),
    ...more,
  });
  const special: Record<string, Record<string, unknown>> = {
    full: {
      username: at("user"),
      isVerified: true,
      image: "/f.png",
      followerCount: 12,
      followingCount: 3,
      postCount: 99,
    },
    empty: { name: null, handle: null },
    away: { lastSeenAt: ago(5, "minute") },
    muted: { lastSeenAt: ago(5) },
    "long-gone": { lastSeenAt: ago(16, "minute") },
    leaving: { deletionScheduledAt: ago(1, "day") },
    broken: { isBot: true, image: "" },
  };
  await people(
    db,
    PEOPLE.map((name) => user(name, special[name])),
  );
  // One whose handle is another's id: the handle is asked first.
  await people(db, [user("shadow", { handle: at("empty") })]);
  const profile = (name: string, more: Record<string, unknown>) => ({
    id: at(name),
    userId: at(name),
    updatedAt: new Date(),
    ...more,
  });
  const link = (label: unknown, url: unknown) => ({ label, url });
  await put(db, "user_profile", [
    profile("full", {
      displayName: 'Shown "é" 👍',
      customImage: "/mine.png",
      bannerUrl: "/b.png",
      bio: 'Line\nand "more" <b> \u2028',
      location: "Rome",
      website: "https://example.org",
      links: JSON.stringify([
        link(" Home ", " https://example.org/a?b=c "),
        link("x".repeat(31), "https://example.org"),
        link("No", "javascript:alert(1)"),
        link("Bad", "https://exa mple.org"),
        link("Upper", "HTTPS://EXAMPLE.ORG"),
        { ...link("More", "http://localhost:3000"), more: 1 },
        link("Long", `https://example.org/${"x".repeat(181)}`),
        link(1, "https://example.org"),
        "https://example.org",
      ]),
      showLikes: true,
      showSupporterMarks: false,
      guestbookMode: "everyone",
      dmPrivacy: "FOLLOWERS",
      dmRequests: true,
      profileSongSpotifyId: "song",
      profileSongTitle: "A song",
      profileSongArtist: "Somebody",
      profileSongPreviewUrl: "https://p.example/x",
      profileSongAlbumArt: "https://p.example/y",
      statusEmoji: " 🎮 ",
      statusText: " busy ",
      statusExpires: new Date("2099-01-01"),
      presenceVisibility: "followers",
      tipGoal: 100,
      tipGoalLabel: 'For "tea"',
      membershipPriceCoins: 5,
      coins: 1234567,
    }),
    profile("followers", {
      presenceVisibility: "followers",
      membershipPriceCoins: 0,
      tipGoal: 0,
      coins: 0,
    }),
    profile("mutuals", { presenceVisibility: "mutuals" }),
    profile("nobody", { presenceVisibility: "nobody" }),
    profile("unknown", { presenceVisibility: "friends" }),
    profile("game", { presenceVisibility: "followers" }),
    profile("quiet-game", {
      presenceVisibility: "followers",
      presenceDetail: false,
    }),
    profile("tube", { presenceVisibility: "followers" }),
    profile("away", { presenceVisibility: "followers" }),
    profile("muted", { presenceVisibility: "followers" }),
    profile("long-gone", { presenceVisibility: "followers" }),
    profile("lists-mutual", { followListVisibility: "mutuals" }),
    profile("lists-me", { followListVisibility: "me" }),
    profile("lists-odd", { followListVisibility: "friends" }),
    profile("status-over", {
      statusText: "over",
      statusExpires: ago(1, "minute"),
    }),
    profile("status-emoji", { statusEmoji: "💤", statusText: " " }),
    profile("broken", {
      links: JSON.stringify({ label: "x" }),
      customImage: "",
      statusText: " ",
      statusEmoji: "",
    }),
  ]);
  await put(db, "profile_layout", [
    {
      userId: at("full"),
      updatedAt: new Date(),
      modules: JSON.stringify([
        { kind: "about", config: { text: "Hello", more: 1 }, more: 1 },
        { kind: "about", config: {} },
        { kind: "about" },
        { kind: "about", config: { text: "x".repeat(601) } },
        { kind: "stats" },
        { kind: "stats", config: null },
        { config: { x: 1 }, kind: "counter" },
        {
          kind: "top-four",
          config: { items: [{ id: "altair", kind: "game", x: 1 }] },
        },
        { kind: "top-four" },
        { kind: "top-four", config: { items: [{ id: "", kind: "game" }] } },
        {
          kind: "top-four",
          config: { items: Array(5).fill({ id: "altair", kind: "app" }) },
        },
        { kind: "made", config: { kinds: ["deck"] } },
        { kind: "made", config: {} },
        { kind: "made", config: { kinds: ["nothing"] } },
        { kind: "nothing" },
        "about",
        null,
        ...[
          "status",
          "wishlist",
          "slice-it",
          "now",
          "stamps",
          "webrings",
          "endorsements",
        ].map((kind) => ({ kind })),
      ]),
    },
    {
      userId: at("broken"),
      updatedAt: new Date(),
      modules: JSON.stringify({ kind: "stats" }),
    },
  ]);
  await put(db, "profile_plus", [
    {
      userId: at("full"),
      pronouns: "they/them",
      timezone: "Europe/Rome",
      pronunciationKey: `a/b/clip é'(1).x.webm`,
      updatedAt: new Date(),
    },
    { userId: at("broken"), pronunciationKey: "name.", updatedAt: new Date() },
  ]);
  const yesterday = ago(1, "day");
  await put(db, "user_birthday", [
    {
      userId: at("full"),
      month: today.getUTCMonth() + 1,
      day: today.getUTCDate(),
      updatedAt: new Date(),
    },
    {
      userId: at("born-yesterday"),
      month: yesterday.getUTCMonth() + 1,
      day: yesterday.getUTCDate(),
      updatedAt: new Date(),
    },
  ]);
  // `member` follows all and some follow back; `admin` follows one; `other` nobody.
  await put(db, "follow", [
    ...PEOPLE.map((name) => ({
      id: at(`f-${name}`),
      followerId: member,
      followingId: at(name),
    })),
    ...(["mutuals", "unknown", "nobody", "lists-mutual", "full"] as const).map(
      (name) => ({
        id: at(`b-${name}`),
        followerId: at(name),
        followingId: member,
      }),
    ),
    { id: at("f-admin"), followerId: admin, followingId: at("game") },
    { id: at("b-other"), followerId: at("followers"), followingId: other },
  ]);
  await put(db, "user_mute", [
    { id: at("m1"), muterId: member, mutedId: at("muted") },
    {
      id: at("m2"),
      muterId: other,
      mutedId: at("muted"),
      expiresAt: ago(1, "day"),
    },
    { id: at("m3"), muterId: at("muted"), mutedId: admin },
  ]);
  await put(db, "user_block", [
    { id: at("k1"), blockerId: member, blockedId: at("blocked") },
    { id: at("k2"), blockerId: at("blocking"), blockedId: member },
  ]);
  const membership = (who: string, expiresAt: Date) => ({
    id: at(`s-${who}`),
    creatorId: at("full"),
    supporterId: who,
    priceCoins: 5,
    expiresAt,
  });
  await put(db, "creator_membership", [
    membership(member, new Date("2099-01-01")),
    membership(admin, new Date("2099-01-01")),
    membership(other, ago(1, "day")),
  ]);
  const tip = (n: number, more: Record<string, unknown> = {}) => ({
    id: at(`t${n}`),
    senderId: member,
    recipientId: at("full"),
    amount: 7,
    type: "TIP",
    ...more,
  });
  await put(db, "coin_transaction", [
    tip(1),
    tip(2, { amount: 4 }),
    tip(3, { createdAt: ago(40, "day") }),
    tip(4, { type: "GIFT" }),
    tip(5, { recipientId: at("followers") }),
  ]);
  await put(db, "user_inventory", [
    {
      id: at("i1"),
      userId: at("full"),
      itemId: "badge.star",
      kind: "BADGE",
      equipped: true,
    },
    {
      id: at("i2"),
      userId: at("full"),
      itemId: "color.ocean",
      kind: "NAME_COLOR",
      equipped: false,
    },
  ]);
  await db.query('update "user" set "handleChangedAt" = $2 where id = $1', [
    other,
    ago(1, "day"),
  ]);

  const post = (n: number, more: Record<string, unknown> = {}) => ({
    id: at(`post${n}`),
    userId: member,
    content: `Post ${n} "é"`,
    createdAt: ago(n * 5, "day"),
    viewCount: Math.trunc(n) % 3,
    likeCount: Math.trunc(n),
    commentCount: 1,
    repostCount: 2,
    updatedAt: new Date(),
    ...more,
  });
  await put(db, "rmheet", [
    ...[1, 1.1, 2, 3, 4, 5, 6, 7].map((n) => post(n)),
    post(20, { audience: "PRIVATE", viewCount: 9 }),
    post(21, {
      createdAt: ago(1, "day"),
      deletedAt: new Date(),
      viewCount: 1000,
    }),
    post(22, { userId: other, viewCount: 1000 }),
  ]);
}

export const profile: Domain = {
  name: "profile",
  async seed(world) {
    const { db, ids } = world;
    // One that takes several steps, one that is a secret and found, one that is a secret and begun.
    const { ACHIEVEMENTS } = await import("@/lib/achievements/catalog");
    const secret = ACHIEVEMENTS.filter((one) => one.secret).map(
      (one) => one.id,
    );
    const long = ACHIEVEMENTS.filter((one) => one.target > 5).map(
      (one) => one.id,
    );
    const row = (
      achievementId: string,
      progress: number,
      unlockedAt: Date | null,
    ) => ({
      id: `${ids.member}-${achievementId}`,
      userId: ids.member,
      achievementId,
      progress,
      unlockedAt,
      updatedAt: new Date(),
    });
    await put(db, "user_achievement", [
      row(long[0]!, 3, null),
      row(long[1]!, 1_000_000, new Date(1234567890123)),
      row(secret[0]!, 1, new Date(0)),
      row(secret[1]!, 1, null),
      row("gone.from-the-catalog", 1, new Date(0)),
    ]);
    const handle = `h_${ids.member.toLowerCase()}`;
    await db.query('update "user" set handle = $2 where id = $1', [
      ids.member,
      handle,
    ]);
    await persons(world);
    return { handle };
  },
  cases: [
    {
      endpoint: "GET /api/achievements/$userId",
      paths: ({ ids, seeded }) => [
        `/api/achievements/${ids.member}`,
        `/api/achievements/${seeded.handle}`,
        `/api/achievements/${ids.other}`,
        "/api/achievements/nobody-at-all",
      ],
    },
    {
      endpoint: "GET /api/profile/analytics",
      paths: ["/api/profile/analytics"],
    },
    {
      endpoint: "GET /api/profile/$id",
      paths: (world) => [
        ...[...PEOPLE, "shadow"].map(
          (name) => `/api/profile/${id(world, name)}`,
        ),
        `/api/profile/${id(world, "full").toLowerCase()}`,
        `/api/profile/${world.seeded.handle}`,
        ...Object.values(world.ids).map((reader) => `/api/profile/${reader}`),
        "/api/profile/nobody-at-all",
        "/api/profile/%20x",
        "/api/profile/%00",
      ],
      before: here,
      // It counts down.
      unstable: ["handleCooldownMs"],
    },
  ],
};
