/**
 * The reminders and fan-outs of `rmh-jobs` (web-rs/crates/jobs/src/notices.rs) beside the Node handlers. How to run it:
 * ./jobs-harness.ts.
 */
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PgBoss } from "pg-boss";
import { beforeAll, describe, expect, it } from "vitest";
import { games } from "@/lib/catalog";
import { NOTICE_TEMPLATES } from "@/lib/notifications/notice-keys";
import { NAMES } from "@/server/jobs/rust-names/notices";
import { ago, DAY, NOW, jobsDatabase, type Register } from "./jobs-harness";

const { url, client, rust, compare } = jobsDatabase("notices");

const game = games[0]!;

/** What `rmh-jobs` reads of the Vite build: the games and the notices, the rest empty. */
const build = join(mkdtempSync(join(tmpdir(), "rmh-jobs-")), "web-rs.json");
writeFileSync(
  build,
  JSON.stringify({
    api: {
      cosmetics: {},
      announcements: { games: [], apps: [] },
      postCard: "",
      tools: [],
      shortcuts: [],
      assistedGames: [],
      storyCard: "",
      articleAds: false,
      businesses: [],
      games: { [game.id]: { title: game.title, href: game.href, image: null } },
      releases: {},
      mapGames: [],
      mapApps: [],
      officialBuilds: null,
      savedGames: [],
      achievements: [],
      cdn: "",
      faces: {},
      shop: [],
      themes: { official: {}, fallback: null },
      titles: {},
      zones: {},
      diacritics: [],
      notices: NOTICE_TEMPLATES,
    },
  }),
);
const env = { WEB_RS_BUILD: build };

const TABLES = [
  "user",
  "user_profile",
  "user_block",
  "user_mute",
  "notification",
  "notification_preference",
  "held_notification",
  "conversation_pref",
  "fanout_run",
  "event",
  "event_update",
  "rsvp",
  "community",
  "community_member",
  "community_post_alert_run",
  "rmheet",
  "rmheet_poll",
  "rmheet_poll_option",
  "rmheet_poll_vote",
  "rmhtube_room",
  "rmhtube_room_member",
  "rmhtube_room_rsvp",
  "rmhtube_subscription",
  "news_article",
  "news_story",
  "news_story_article",
  "news_story_follow",
  "reading_subscription",
  "game_follow",
  "game_patch_note",
  "game_guide",
  "study_buddy_request",
  "study_buddy_match",
  "reminder",
  "tournament",
  "tournament_entrant",
  "tournament_match",
  "game_jam",
  "game_jam_theme_candidate",
  "game_jam_theme_vote",
];

/** The queues that a reclaim sends to, as the Node worker makes them. */
const SENT_TO = [
  "events.update-fanout",
  "communities.post-alerts",
  "rmhtube.party-fanout",
  "news.story-article-fanout",
];
beforeAll(async () => {
  if (!url) return;
  const boss = new PgBoss({ connectionString: url });
  await boss.start();
  for (const name of SENT_TO) await boss.createQueue(name);
  await boss.stop({ graceful: false });
}, 60_000);

const q = (value: unknown): string =>
  value === null
    ? "null"
    : typeof value === "number" || typeof value === "boolean"
      ? String(value)
      : `'${String(value).replace(/'/g, "''")}'`;
function insert(table: string, rows: Record<string, unknown>[]): string[] {
  return rows.map((row) => {
    const keys = Object.keys(row);
    return `insert into "${table}" (${keys.map((k) => `"${k}"`).join(",")}) values (${keys.map((k) => q(row[k])).join(",")})`;
  });
}
const then = ago(0);
const before = (ms: number) => ago(0, ms);
const after = (ms: number) => ago(0, -ms);
const HOUR = 3_600_000;

/** u1 writes and hosts; u2 takes everything; u3 is blocked, u4 muted u1, u5 banned, u6 turned the system off. */
function seed(): string[] {
  const users = [1, 2, 3, 4, 5, 6, 7].map((n) => ({
    id: `u${n}`,
    name: `Member ${n}`,
    handle: `m${n}`,
    updatedAt: ago(1),
    bannedUntil: n === 5 ? after(DAY) : null,
  }));
  const everyone = [2, 3, 4, 5, 6].map((n) => `u${n}`);
  return [
    ...insert("user", users),
    ...insert("user_profile", [
      { id: "p1", userId: "u1", displayName: "Ann", updatedAt: then },
    ]),
    ...insert("user_block", [{ id: "b1", blockerId: "u3", blockedId: "u1" }]),
    ...insert("user_mute", [{ id: "m1", muterId: "u4", mutedId: "u1" }]),
    ...insert("notification_preference", [{ userId: "u6", system: false }]),

    ...insert("event", [
      {
        id: "e1",
        owner: "USER",
        hostId: "u1",
        title: "Picnic",
        startsAt: after(DAY),
        updatedAt: then,
      },
      {
        id: "e2",
        owner: "USER",
        hostId: "u1",
        title: "Weekly",
        startsAt: after(DAY),
        recurrence: "W",
        updatedAt: then,
      },
    ]),
    ...insert("event_update", [
      {
        id: "up1",
        eventId: "e1",
        authorId: "u1",
        body: `  Bring   a\nrug ${"x".repeat(130)}`,
      },
      {
        id: "up2",
        eventId: "e2",
        authorId: "u1",
        body: "Moved indoors",
        occurrenceAt: after(DAY),
      },
    ]),
    ...insert("rsvp", [
      ...everyone.map((userId, i) => ({
        id: `r${i}`,
        eventId: "e1",
        userId,
        status: i === 3 ? "no" : "going",
        occurrenceAt: "1970-01-01 00:00:00",
      })),
      {
        id: "s1",
        eventId: "e2",
        userId: "u2",
        status: "going",
        everyTime: true,
        occurrenceAt: "1970-01-01 00:00:00",
      },
      {
        id: "s2",
        eventId: "e2",
        userId: "u6",
        status: "going",
        everyTime: true,
        occurrenceAt: "1970-01-01 00:00:00",
      },
      {
        id: "s3",
        eventId: "e2",
        userId: "u6",
        status: "no",
        everyTime: false,
        occurrenceAt: after(DAY),
      },
      {
        id: "s4",
        eventId: "e2",
        userId: "u7",
        status: "waitlist",
        everyTime: false,
        occurrenceAt: after(DAY),
      },
    ]),

    ...insert("community", [
      { id: "c1", slug: "club", name: "Club", createdById: "u1" },
    ]),
    ...insert(
      "community_member",
      [1, 2, 3, 4, 5, 6, 7].map((n) => ({
        id: `cm${n}`,
        communityId: "c1",
        userId: `u${n}`,
        postAlerts: "all",
      })),
    ),
    ...insert("rmheet", [
      {
        id: "post1",
        userId: "u1",
        content: "hello",
        communityId: "c1",
        updatedAt: then,
      },
      { id: "post2", userId: "u1", content: "poll", updatedAt: then },
      { id: "post3", userId: "u1", content: "ranked", updatedAt: then },
    ]),
    ...insert("notification", [
      {
        id: "old",
        userId: "u7",
        type: "SYSTEM",
        entityType: "community_post",
        entityId: "c1",
        preview: "earlier",
        createdAt: before(60_000),
      },
    ]),

    ...insert("rmhtube_room", [
      {
        id: "room1",
        name: " Films ",
        hostId: "u1",
        scheduledFor: after(10 * 60_000),
        updatedAt: then,
      },
      {
        id: "room2",
        name: null,
        hostId: "u1",
        scheduledFor: before(60_000),
        updatedAt: then,
      },
      {
        id: "room3",
        name: "Empty",
        hostId: "u1",
        scheduledFor: before(4 * HOUR),
        updatedAt: then,
      },
    ]),
    ...insert("rmhtube_room_rsvp", [
      { roomId: "room1", userId: "u2" },
      { roomId: "room2", userId: "u2" },
      { roomId: "room2", userId: "u3", startedNotifiedAt: before(1000) },
    ]),
    ...insert(
      "rmhtube_subscription",
      everyone.map((subscriberId, i) => ({
        id: `sub${i}`,
        subscriberId,
        channelId: "u1",
      })),
    ),

    ...insert("news_article", [
      {
        id: "a1",
        slug: "art",
        title: "News",
        date: "2026",
        description: "d",
        content: "c",
        category: "x",
        sourceTitle: "s",
        sourceUrl: "u",
        sourcePublisher: "p",
        status: "PUBLISHED",
        updatedAt: then,
      },
    ]),
    ...insert("news_story", [
      { id: "st1", slug: "saga", title: "Saga", updatedAt: then },
    ]),
    ...insert("news_story_article", [
      { id: "l1", storyId: "st1", articleSlug: "art" },
    ]),
    ...insert(
      "news_story_follow",
      everyone.map((userId) => ({ storyId: "st1", userId })),
    ),
    ...insert("reading_subscription", [
      {
        id: "rs1",
        userId: "u7",
        kind: "news_story",
        target: "saga",
        inApp: true,
      },
    ]),

    ...insert(
      "game_follow",
      [2, 3, 4, 5, 6, 7].map((n) => ({ userId: `u${n}`, gameId: game.id })),
    ),
    ...insert("game_patch_note", [
      { id: "pn1", gameId: game.id, version: "1.2", title: "Fixes", body: "b" },
    ]),
    ...insert("game_guide", [
      {
        id: "gd1",
        authorId: "u1",
        gameId: game.id,
        title: "How",
        body: "b",
        published: true,
        updatedAt: then,
      },
    ]),

    ...insert("study_buddy_request", [
      {
        id: "sb1",
        userId: "u2",
        subjectKey: "maths",
        subject: "Maths",
        lengthMin: 25,
        mode: "now",
        startsAt: ago(0, 700_000),
        expiresAt: before(1000),
        status: "waiting",
      },
      {
        id: "sb2",
        userId: "u7",
        subjectKey: "art",
        subject: "Art",
        lengthMin: 50,
        mode: "slot",
        startsAt: ago(0, 700_000),
        expiresAt: before(1000),
        status: "waiting",
      },
      {
        id: "sb3",
        userId: "u3",
        subjectKey: "art",
        subject: "Art",
        lengthMin: 50,
        mode: "slot",
        startsAt: ago(9),
        expiresAt: ago(9),
        status: "expired",
      },
    ]),
    ...insert("study_buddy_match", [
      {
        id: "sm1",
        roomCode: "ABC",
        subject: "Art",
        lengthMin: 25,
        startsAt: ago(9),
        endsAt: ago(8),
        userAId: "u2",
        userBId: "u3",
      },
    ]),
    ...insert("reminder", [
      {
        id: "rm1",
        userId: "u2",
        kind: "page",
        targetId: "t",
        label: "Look",
        url: "/x",
        note: "now",
        remindAt: before(1000),
      },
      {
        id: "rm2",
        userId: "u6",
        kind: "page",
        targetId: "t2",
        label: "Again",
        url: "/y",
        note: "",
        remindAt: before(1000),
      },
      {
        id: "rm3",
        userId: "u2",
        kind: "page",
        targetId: "t3",
        label: "Old",
        url: "/z",
        remindAt: ago(40),
        firedAt: ago(31),
      },
    ]),

    ...insert("tournament", [
      {
        id: "t1",
        name: "Cup",
        gameId: game.id,
        createdById: "u1",
        status: "REGISTRATION",
        checkInMinutes: 15,
        startsAt: after(10 * 60_000),
        updatedAt: then,
      },
      {
        id: "t2",
        name: "League",
        gameId: game.id,
        createdById: "u1",
        status: "LIVE",
        updatedAt: then,
      },
    ]),
    ...insert(
      "tournament_entrant",
      [2, 7].flatMap((n) => [
        { id: `a${n}`, tournamentId: "t1", userId: `u${n}` },
        { id: `b${n}`, tournamentId: "t2", userId: `u${n}` },
      ]),
    ),
    ...insert("tournament_match", [
      {
        id: "mt1",
        tournamentId: "t2",
        round: 1,
        slot: 0,
        state: "READY",
        entrantAId: "b2",
        entrantBId: "b7",
        scheduledAt: after(30 * 60_000),
        updatedAt: then,
      },
      {
        id: "mt2",
        tournamentId: "t2",
        round: 1,
        slot: 1,
        state: "LIVE",
        entrantAId: "b2",
        entrantBId: "b7",
        deadlineAt: after(5 * HOUR),
        updatedAt: then,
      },
    ]),

    ...insert("game_jam", [
      {
        id: "j1",
        slug: "jam",
        title: "Jam",
        description: "d",
        theme: "Old",
        startsAt: before(1000),
        submitEndsAt: after(DAY),
        ratingEndsAt: after(2 * DAY),
        createdById: "u1",
        themeVoting: true,
      },
    ]),
    ...insert("game_jam_theme_candidate", [
      { id: "th1", jamId: "j1", text: "Water", position: 0 },
      { id: "th2", jamId: "j1", text: "Fire", position: 1 },
    ]),
    ...insert("game_jam_theme_vote", [
      { jamId: "j1", candidateId: "th1", userId: "u5" },
      { jamId: "j1", candidateId: "th2", userId: "u2" },
      { jamId: "j1", candidateId: "th2", userId: "u7" },
    ]),

    ...insert("rmheet_poll", [
      { id: "pl1", rmheetId: "post2", question: "?", closesAt: before(1000) },
      {
        id: "pl2",
        rmheetId: "post3",
        question: "?",
        closesAt: before(1000),
        ranked: true,
      },
    ]),
    ...insert("rmheet_poll_option", [
      {
        id: "o1",
        pollId: "pl1",
        text: "Yes".repeat(22),
        position: 0,
        voteCount: 2,
      },
      { id: "o2", pollId: "pl1", text: "No", position: 1, voteCount: 2 },
      { id: "o3", pollId: "pl2", text: "Red", position: 0, voteCount: 2 },
      { id: "o4", pollId: "pl2", text: "Green", position: 1, voteCount: 1 },
      { id: "o5", pollId: "pl2", text: "Blue", position: 2, voteCount: 1 },
    ]),
    ...insert("rmheet_poll_vote", [
      ...[2, 3, 4, 7].map((n) => ({
        id: `v${n}`,
        optionId: n < 4 ? "o1" : "o2",
        userId: `u${n}`,
      })),
      { id: "w1", optionId: "o3", userId: "u2", rank: 1 },
      { id: "w2", optionId: "o3", userId: "u4", rank: 1 },
      { id: "w3", optionId: "o4", userId: "u6", rank: 1 },
      { id: "w4", optionId: "o5", userId: "u7", rank: 1 },
      { id: "w5", optionId: "o4", userId: "u7", rank: 2 },
    ]),

    // A run whose worker died after telling u2, and one that keeps dying.
    ...insert("fanout_run", [
      {
        id: "f1",
        kind: "tube-party",
        subjectId: "gone",
        status: "RUNNING",
        heartbeatAt: before(600_000),
        startedAt: before(600_000),
      },
      {
        id: "f2",
        kind: "event-update",
        subjectId: "x",
        status: "RUNNING",
        heartbeatAt: before(600_000),
        claimedAt: before(600_000),
        reclaimedAt: before(900_000),
        reclaims: 5,
        startedAt: ago(1),
      },
      {
        id: "f3",
        kind: "post-alert",
        subjectId: "y",
        status: "RUNNING",
        heartbeatAt: before(600_000),
        claimedAt: before(600_000),
        reclaimedAt: before(900_000),
        reclaims: 1,
        startedAt: ago(1),
      },
      {
        id: "f4",
        kind: "news-story-article",
        subjectId: "st1:art",
        status: "RUNNING",
        heartbeatAt: before(600_000),
        startedAt: before(600_000),
        cursor: "u1",
      },
    ]),
    ...insert("notification", [
      {
        id: "told",
        userId: "u2",
        type: "SYSTEM",
        entityType: "news_story",
        entityId: "st1",
        link: "/news/art",
        createdAt: before(300_000),
      },
    ]),
  ];
}

/** The study sweep does not wait for its notices: give them a moment before the rows are read. */
const settled =
  (register: Register): Register =>
  (boss) => {
    const real = boss as unknown as {
      work: (
        name: string,
        handler: (jobs: unknown[]) => Promise<unknown>,
      ) => Promise<void>;
    };
    return register({
      ...(boss as object),
      work: (name: string, handler: (jobs: unknown[]) => Promise<unknown>) =>
        real.work(name, async (jobs) => {
          await handler(jobs);
          await new Promise((done) => setTimeout(done, 1000));
        }),
    } as never);
  };

const jobs: [string, Record<string, unknown>?][] = [
  ["events.update-fanout", { updateId: "up1" }],
  ["events.update-fanout", { updateId: "up2" }],
  ["communities.post-alerts", { postId: "post1" }],
  ["rmhtube.party-fanout", { roomId: "room1" }],
  ["news.story-article-fanout", { storyId: "st1", articleSlug: "art" }],
  ["games.update-fanout", { kind: "update", gameId: game.id, noteId: "pn1" }],
  ["games.update-fanout", { kind: "guide", gameId: game.id, guideId: "gd1" }],
  ["fanouts.reclaim"],
  ["rmhtube.party-reminders"],
  ["study-buddy.expire"],
  ["reminders.fire"],
  ["tournaments.checkin-open"],
  ["tournament-match-schedule"],
  ["jam.theme-resolve"],
  ["feed.poll-ended"],
];

const { reset, snapshot } = compare({
  tables: TABLES,
  seed,
  register: async () => [
    (await import("@/lib/events/updates.server")).registerEventUpdateWorker,
    (await import("@/lib/communities/post-alerts.server"))
      .registerCommunityPostAlertWorker,
    (await import("@/lib/rmhtube/subscriptions.server"))
      .registerTubePartyFanoutWorker,
    (await import("@/lib/reading/story-follows.server"))
      .registerStoryArticleFanoutWorker,
    (await import("@/lib/arcade/updates-jobs.server"))
      .registerGameUpdateFanoutWorker,
    (await import("@/lib/fanout/queue.server")).registerFanoutReclaimCron,
    (await import("@/lib/rmhtube/parties-jobs.server"))
      .registerPartyRemindersCron,
    settled(
      (await import("@/lib/calendar/study-buddy-jobs.server"))
        .registerStudyBuddyCron as unknown as Register,
    ),
    (await import("@/lib/jobs/maintenance.server")).registerMaintenanceCrons,
    (await import("@/lib/tournaments/checkin-jobs.server"))
      .registerCheckInOpenCron,
    (await import("@/lib/tournaments/scheduling.server"))
      .registerMatchScheduleCron,
    (await import("@/lib/competitive/jam-themes.server")).registerJamThemeCron,
    (await import("@/lib/feed/poll-lifecycle-jobs.server"))
      .registerPollEndedCron,
  ],
  jobs: jobs.map(([name, data]) => ({ name, data, env })),
  clocked: {
    // Node's ORM fills these from its own clock, and Rust leaves the database's.
    notification: ["id", "createdAt"],
    community_post_alert_run: ["claimedAt"],
    held_notification: ["id"],
    fanout_run: ["id", "heartbeatAt", "claimedAt", "finishedAt"],
  },
});

describe.skipIf(!url)("notices jobs in Rust, alone", () => {
  it("compares every queue it takes", () => {
    expect([...new Set(jobs.map(([name]) => name))].sort()).toEqual(
      [...NAMES].sort(),
    );
  });

  it("two runs at once tell each member once", async () => {
    // The game fan-out reads who was told and then writes, with no claim, as the TypeScript does.
    for (const [name, data] of jobs.filter(
      ([name]) => name !== "fanouts.reclaim" && name !== "games.update-fanout",
    )) {
      await reset();
      const run = () =>
        rust(
          [
            "run",
            name,
            String(NOW.getTime()),
            ...(data ? [JSON.stringify(data)] : []),
          ],
          env,
        );
      await run();
      const once = (await snapshot()).notification!.length;
      await reset();
      await Promise.all([run(), run()]);
      expect((await snapshot()).notification!.length, name).toBe(once);
    }
  }, 120_000);

  it("sends a stalled fan-out again, with its key and retries", async () => {
    await reset();
    await client.query("delete from pgboss.job where name = any($1)", [
      SENT_TO,
    ]);
    await rust(["run", "fanouts.reclaim", String(NOW.getTime())], env);
    const { rows } = await client.query(
      `select name, singleton_key, retry_limit, retry_delay, data from pgboss.job
       where name = any($1) order by name`,
      [SENT_TO],
    );
    expect(rows).toEqual([
      {
        name: "communities.post-alerts",
        singleton_key: "post:y",
        retry_limit: 3,
        retry_delay: 60,
        data: { postId: "y" },
      },
      {
        name: "news.story-article-fanout",
        singleton_key: "news-story-article:st1:art",
        retry_limit: 3,
        retry_delay: 60,
        data: { storyId: "st1", articleSlug: "art" },
      },
      {
        name: "rmhtube.party-fanout",
        singleton_key: "tube-party:gone",
        retry_limit: 3,
        retry_delay: 60,
        data: { roomId: "gone" },
      },
    ]);
  }, 60_000);
});
