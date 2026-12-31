/** The rows that the developer API's reads are compared on: members who may and may not be seen, their posts, follows,
 * bookmarks, news, the devlog and builds. */
import type { World } from "./cases";
import { insert } from "./insert";

export async function seedContent(
  world: World,
): Promise<Record<string, string>> {
  const { member, other, admin, banned } = world.ids;
  const at = (name: string) => `${member}-${name}`;
  const when = (day: number, second = 0) =>
    `2026-01-${String(day).padStart(2, "0")}T12:00:${String(second).padStart(2, "0")}.000`;
  const person = (name: string, more: Record<string, unknown> = {}) => ({
    id: at(name),
    name: `A "${name}" é 🐈`,
    email: `${at(name)}@example.test`,
    handle: `h_${at(name).toLowerCase()}`,
    updatedAt: when(1),
    ...more,
  });
  await insert(world.db, "user", [
    person("friend"),
    person("private"),
    person("mutuals"),
    person("blocker"),
    person("banned", { bannedUntil: "2099-01-01T00:00:00" }),
    person("leaving", { deletionScheduledAt: "2099-01-01T00:00:00" }),
  ]);
  await insert(world.db, "user_profile", [
    {
      id: at("p1"),
      userId: at("friend"),
      displayName: "Shown",
      customImage: "/x.png",
      bio: "b <&>",
      location: "l",
      website: "w",
      xp: 2500,
      hideCountsOnMine: true,
      updatedAt: when(1),
    },
    {
      id: at("p2"),
      userId: at("private"),
      followListVisibility: "me",
      updatedAt: when(1),
    },
    {
      id: at("p3"),
      userId: at("mutuals"),
      followListVisibility: "mutuals",
      updatedAt: when(1),
    },
  ]);
  const follow = (
    n: number,
    followerId: string,
    followingId: string,
    day = n,
  ) => ({
    id: at(`f${n}`),
    followerId,
    followingId,
    createdAt: when(day),
  });
  await insert(world.db, "follow", [
    follow(1, at("friend"), member),
    follow(2, other, member),
    // Two at one moment.
    follow(3, at("private"), member, 2),
    follow(4, at("blocker"), member),
    follow(5, member, other),
    follow(6, member, at("friend")),
    follow(7, member, at("mutuals")),
    follow(8, at("mutuals"), member),
    follow(9, other, at("friend")),
    follow(10, at("blocker"), at("friend")),
    follow(11, at("friend"), at("private")),
  ]);
  await insert(world.db, "user_block", [
    {
      id: at("block"),
      blockerId: at("blocker"),
      blockedId: member,
      createdAt: when(1),
    },
  ]);
  const post = (
    n: number,
    userId: string,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(`post${n}`),
    userId,
    content: `post ${n} "quoted" 🐈 </script>`,
    audience: "PUBLIC",
    createdAt: when(n, n),
    updatedAt: when(n),
    ...more,
  });
  await insert(world.db, "rmheet", [
    post(1, member, {
      imageUrls: ["/a.png"],
      imageAlts: ["a"],
      likeCount: 3,
      pinnedAt: when(3),
      isSensitive: true,
      contentWarning: "cw",
    }),
    post(2, member, {
      audience: "PRIVATE",
      pinnedAt: when(2),
      gifUrl: "/g.gif",
      gifAlt: "g",
    }),
    post(3, member, { deletedAt: when(4) }),
    post(4, other, { likeCount: 7 }),
    post(5, at("friend"), { likeCount: 9, commentCount: 2, viewCount: 11 }),
    post(6, at("friend"), { unlockPrice: 5 }),
    post(7, at("friend"), { audience: "FOLLOWERS" }),
    post(8, at("blocker"), {}),
    post(9, other, { audience: "PRIVATE" }),
    post(10, other, { unlockPrice: 5 }),
    post(11, admin, { unlockPrice: 0 }),
    post(12, banned, {}),
  ]);
  await insert(world.db, "post_unlock", [
    { id: at("unlock"), userId: member, rmheetId: at("post10"), pricePaid: 5 },
  ]);
  await insert(
    world.db,
    "saved_item",
    [1, 3, 4, 5, 6, 7, 8, 9, 10].map((n) => ({
      id: at(`save${n}`),
      userId: member,
      entityType: "rmhark",
      entityId: at(`post${n}`),
      createdAt: when(n === 4 ? 5 : n, n),
    })),
  );
  const article = (
    slug: string,
    day: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(slug),
    slug,
    title: "T é",
    date: "2026-01-01",
    description: "d",
    content: "# c",
    category: "rust-dev",
    tags: ["a", "b"],
    featured: false,
    sourceTitle: "s",
    sourceUrl: "https://example.test",
    sourcePublisher: "p",
    status: "PUBLISHED",
    createdAt: when(day),
    updatedAt: when(day),
    ...more,
  });
  await insert(world.db, "news_article", [
    article("rust-dev-one", 1, {
      featured: true,
      image: "/i.png",
      sourceDate: "x",
    }),
    article("rust-dev-two", 2, { category: "other", tags: null }),
    article("rust-dev-draft", 3, { status: "STAGING" }),
  ]);
  const log = (
    slug: string,
    day: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(slug),
    slug,
    title: "L",
    date: "2026-01-01",
    description: "d",
    content: "c",
    tags: ["t"],
    status: "published",
    publishedAt: when(day),
    createdAt: when(day),
    updatedAt: when(day),
    ...more,
  });
  await insert(world.db, "blog_post", [
    log("rust-dev-one", 1, { image: "/i.png" }),
    log("rust-dev-two", 2, { tags: null }),
    log("rust-dev-draft", 3, { status: "draft", publishedAt: null }),
    log("rust-dev-later", 3, { publishedAt: "2099-01-01T00:00:00" }),
    log("rust-dev-room", 4, { newsroomOnly: true }),
  ]);
  await insert(world.db, "build_category", [
    { id: at("cat"), slug: "rust-dev", name: "Dev" },
  ]);
  const build = (
    slug: string,
    day: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(slug),
    userId: at("friend"),
    slug,
    title: "B",
    description: "d",
    readme: "secret readme",
    repoUrl: "r",
    demoUrl: "q",
    technologies: ["x", { y: 1.5 }],
    visibility: "PUBLIC",
    publishedAt: when(day),
    createdAt: when(day),
    updatedAt: when(day),
    ...more,
  });
  await insert(world.db, "user_build", [
    build("rust-dev-paid", 1, {
      price: 10,
      categoryId: at("cat"),
      thumbnailUrl: "/t.png",
      thumbnailAlt: "t",
      likeCount: 2,
    }),
    build("rust-dev-free", 2, { userId: member }),
    build("rust-dev-hidden", 3, { visibility: "PRIVATE" }),
  ]);
  await insert(world.db, "build_tag", [
    { id: at("tag1"), buildId: at("rust-dev-paid"), name: "one" },
    { id: at("tag2"), buildId: at("rust-dev-paid"), name: "two" },
  ]);
  await insert(world.db, "build_screenshot", [
    {
      id: at("shot1"),
      buildId: at("rust-dev-paid"),
      url: "/1.png",
      width: 10,
      height: 20,
      position: 1,
      description: "one",
    },
    {
      id: at("shot2"),
      buildId: at("rust-dev-paid"),
      url: "/2.png",
      width: 10,
      height: 20,
      position: 0,
      description: "",
    },
  ]);
  await insert(world.db, "build_version", [
    {
      id: at("v1"),
      buildId: at("rust-dev-paid"),
      version: "1",
      createdAt: when(1),
    },
    {
      id: at("v2"),
      buildId: at("rust-dev-paid"),
      version: "2",
      changelog: "c",
      commitHash: "abc",
      createdAt: when(2),
    },
  ]);
  return {};
}
