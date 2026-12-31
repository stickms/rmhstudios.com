/** Feeds, saved homes, job applications and watch parties as the developer API reads them. */
import { createHash } from "node:crypto";
import type { Case, World } from "./cases";
import { insert } from "./insert";
import { forgetSpent, keyOf, read } from "./developer-read";

const iso = (day: number) =>
  `2026-11-${String(day).padStart(2, "0")}T12:00:00.000`;
const b64 = (text: string) => Buffer.from(text).toString("base64url");
/** A six-letter room code of this run. */
const room = ({ ids }: World, n: number) =>
  `${ids.member.replace(/[^a-z0-9]/gi, "").slice(-5)}${n}`.toUpperCase();

export async function seedMore(world: World) {
  const { member, other } = world.ids;
  const at = (name: string) => `${member}-${name}`;
  const db = world.db;
  // `read:homes` and `read:ladder` are no part of `*`: a key lists them itself.
  await insert(db, "developer_api_key", [
    {
      id: at("key-explicit"),
      userId: member,
      name: "explicit",
      prefix: "rmh_live_abcde",
      hashedKey: createHash("sha256")
        .update(keyOf(world, "explicit"))
        .digest("hex"),
      scopes: ["read:homes", "read:ladder"],
      testMode: false,
      createdAt: "2025-12-31T00:00:00",
      allowedCidrs: [],
    },
  ]);

  const feed = (
    name: string,
    day: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(`cf-${name}`),
    ownerId: member,
    name,
    createdAt: iso(day),
    updatedAt: iso(day + 1),
    ...more,
  });
  await insert(db, "custom_feed", [
    feed("feed", 1, {
      description: "d",
      tags: ["a", "b"],
      keywords: ["k"],
      pinned: true,
      isPublic: true,
      visibility: "PUBLIC",
      subscriberCount: 3,
    }),
    feed("list", 2, { kind: "list" }),
    feed("search", 3, { kind: "search", query: "q", types: ["rmhark"] }),
    feed("alert", 3, { kind: "alert", notify: true }),
    feed("theirs", 4, { ownerId: other }),
  ]);
  await insert(
    db,
    "custom_feed_member",
    [other, at("friend"), at("private")].map((userId, i) => ({
      feedId: at("cf-list"),
      userId,
      addedAt: iso(i + 1),
    })),
  );

  const listing = (name: string, more: Record<string, unknown> = {}) => ({
    id: at(`home-${name}`),
    status: "ACTIVE",
    listingType: "RENT",
    propertyType: "HOUSE",
    title: name,
    description: "d",
    priceCents: 100000,
    beds: 2,
    baths: 1.5,
    city: "c",
    state: "s",
    address: "never",
    lat: 1.5,
    lng: 2,
    updatedAt: iso(1),
    ...more,
  });
  await insert(db, "home_listing", [
    listing("open", { sqft: 900, authorId: other }),
    listing("removed", { moderatedAt: iso(2) }),
    listing("blocked", { authorId: at("blocker") }),
  ]);
  await insert(
    db,
    "home_favorite",
    ["open", "removed", "blocked"].map((name, i) => ({
      id: at(`fav-${name}`),
      userId: member,
      listingId: at(`home-${name}`),
      createdAt: iso(i + 1),
      priceAlerts: i === 0,
      note: i === 0 ? "n" : null,
      priceNoticeAt: iso(1),
    })),
  );
  await insert(
    db,
    "home_listing_price_change",
    ["open", "removed"].flatMap((name) =>
      [1, 2].map((n) => ({
        id: at(`pc-${name}-${n}`),
        listingId: at(`home-${name}`),
        source: "owner",
        oldCents: 100 + n,
        newCents: n,
        changedAt: iso(n),
      })),
    ),
  );
  await insert(db, "home_watch", [
    {
      id: at("watch1"),
      userId: member,
      label: "l",
      listingType: "SALE",
      propertyTypes: ["HOUSE", "APARTMENT"],
      locationLabel: "x",
      lat: 1,
      lng: 2,
      radiusKm: 5,
      minPriceCents: 101,
      maxPriceCents: 999999,
      minBeds: 1,
      minBaths: 1.5,
      petsRequired: true,
      active: false,
      createdAt: iso(1),
      updatedAt: iso(1),
    },
    {
      id: at("watch2"),
      userId: member,
      label: "m",
      createdAt: iso(2),
      updatedAt: iso(2),
    },
  ]);

  await insert(db, "ladder_company", [
    {
      id: at("co"),
      name: "Co",
      normalizedName: at("co"),
      industry: "i",
      firmType: "f",
    },
  ]);
  const job = (name: string, more: Record<string, unknown> = {}) => ({
    id: at(`job-${name}`),
    companyId: at("co"),
    title: name,
    normalizedTitle: name,
    sourcePlatform: "greenhouse",
    sourceUrl: at(name),
    originalPostingUrl: "https://example.test/j",
    dedupeHash: at(name),
    ...more,
  });
  await insert(db, "ladder_job", [
    job("catalog", {
      locationRaw: "here",
      applicationDeadline: "2026-12-31T23:00:00",
    }),
    job("own", { ownerId: member, originalPostingUrl: "" }),
    job("theirs", { ownerId: other }),
  ]);
  const applied = (
    name: string,
    day: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(`app-${name}`),
    userId: member,
    jobId: at(`job-${name}`),
    updatedAt: iso(day),
    ...more,
  });
  await insert(db, "ladder_application", [
    applied("catalog", 1, {
      status: "applied",
      appliedDate: iso(1),
      followUpDate: iso(2),
      interviewDates: [iso(3), iso(4)],
      notes: "n",
      contactEmail: "never@example.test",
    }),
    applied("own", 2),
    applied("theirs", 3),
  ]);
  await insert(
    db,
    "ladder_application_event",
    [
      { fields: ["status", 3, "notes"], source: "x" },
      { fields: "no" },
      null,
    ].map((data, i) => ({
      id: at(`ev${i}`),
      applicationId: at("app-catalog"),
      userId: member,
      type: "updated",
      fromStatus: i ? null : "planning",
      toStatus: i ? null : "applied",
      data,
      createdAt: iso(i + 1),
    })),
  );

  // Parties of the coming week, a few hours apart.
  const soon = (hours: number) =>
    new Date(Math.floor(Date.now() / 3_600_000 + hours) * 3_600_000)
      .toISOString()
      .slice(0, -1);
  const party = (
    n: number,
    hostId: string,
    hours: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: room(world, n),
    name: `party ${n}`,
    hostId,
    isPublic: true,
    scheduledFor: soon(hours),
    createdAt: iso(1),
    updatedAt: iso(1),
    ...more,
  });
  await insert(db, "rmhtube_room", [
    party(1, member, 30, { isPublic: false, name: "  " }),
    party(2, other, 20, { description: "d" }),
    party(3, other, 21, { isPublic: false }),
    party(4, other, 22, { isPublic: false }),
    party(5, at("blocker"), 23),
    party(6, other, -30),
    party(7, other, 24, { closedAt: iso(2) }),
    party(8, other, 25, { moderatedAt: iso(2) }),
    party(9, other, 400),
  ]);
  await insert(
    db,
    "rmhtube_room_rsvp",
    [
      [2, member],
      [3, member],
      [2, at("friend")],
    ].map(([n, userId]) => ({ roomId: room(world, n as number), userId })),
  );
}

/** The one key that may read homes and applications, for what each query and id answers. */
function explicit(path: string, ...more: string[]): Case {
  return {
    endpoint: `GET ${path}`,
    paths: [path, ...more],
    headers: (world) => [
      { authorization: `Bearer ${keyOf(world, "explicit")}` },
    ],
    readers: ["nobody"],
    before: forgetSpent,
    unstable: ["request_id"],
  };
}

export function moreCases(): Case[] {
  const own = (world: World, name: string) => `${world.ids.member}-${name}`;
  return [
    read(
      "/api/v1/me/feeds",
      "/api/v1/me/feeds?limit=2",
      "/api/v1/me/feeds?kind=list&limit=&cursor=",
      "/api/v1/me/feeds?kind=nothing",
      "/api/v1/me/feeds?limit=51",
      "/api/v1/me/feeds?cursor=2026-11-03T12:00:00.000Z|zzz",
      "/api/v1/me/feeds?cursor=junk",
      "/api/v1/me/feeds?cursor=a|b|c",
    ),
    {
      ...read("/api/v1/me/feeds/$id"),
      paths: (world) =>
        [
          ...["feed", "list", "search", "theirs"].map((n) =>
            own(world, `cf-${n}`),
          ),
          "none",
          "x".repeat(65),
        ].map((id) => `/api/v1/me/feeds/${id}`),
    },
    read("/api/v1/me/homes/saved"),
    explicit(
      "/api/v1/me/homes/saved",
      "/api/v1/me/homes/saved?limit=1",
      "/api/v1/me/homes/saved?limit=0",
      "/api/v1/me/homes/saved?cursor=",
      `/api/v1/me/homes/saved?cursor=${b64(`${Date.UTC(2026, 10, 2, 12)}|zzz`)}`,
      `/api/v1/me/homes/saved?cursor=${b64("x|y")}`,
      "/api/v1/me/homes/saved?cursor=!!!",
    ),
    read("/api/v1/me/homes/searches"),
    explicit("/api/v1/me/homes/searches"),
    read("/api/v1/me/ladder/applications"),
    explicit(
      "/api/v1/me/ladder/applications",
      "/api/v1/me/ladder/applications?limit=1",
      "/api/v1/me/ladder/applications?status=applied,%20not_applied,",
      "/api/v1/me/ladder/applications?status=",
      "/api/v1/me/ladder/applications?status=applied,hired",
      `/api/v1/me/ladder/applications?status=${Array(10).fill("offer").join()}`,
      "/api/v1/me/ladder/applications?limit=x",
      `/api/v1/me/ladder/applications?cursor=${b64(`${Date.UTC(2026, 10, 2, 12)}|zzz`)}`,
      "/api/v1/me/ladder/applications?cursor=junk",
    ),
    read("/api/v1/me/ladder/applications/$id"),
    {
      ...explicit("/api/v1/me/ladder/applications/$id"),
      paths: (world) =>
        [
          ...["catalog", "own", "theirs"].map((n) => own(world, `app-${n}`)),
          "none",
          "x".repeat(65),
        ].map((id) => `/api/v1/me/ladder/applications/${id}`),
    },
    { ...read("/api/v1/rmhtube/parties") },
    {
      ...read("/api/v1/rmhtube/parties/$id"),
      paths: (world) =>
        [
          ...[1, 2, 3, 4, 5, 6, 7, 8].map((n) => room(world, n)),
          room(world, 2).toLowerCase(),
          "NOROOM",
          "short",
        ].map((id) => `/api/v1/rmhtube/parties/${id}`),
    },
  ];
}
