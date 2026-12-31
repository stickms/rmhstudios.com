/**
 * The elections' rooms, leagues, chat and markets, RMHHomes, and the few writes of RMH News, the GIF search and the
 * character advisor. Nothing here asks another site or a model: no address is looked up (every listing has its
 * coordinates, every place search is too short), and what a model would write is stored already.
 */
import type { Domain, World } from "./cases";
import { insert } from "./insert";

const stamp = (n: number) => new Date(Date.UTC(2026, 0, 1 + n)).toISOString();
const short = ({ ids }: World) =>
  ids.member.replace(/[^A-Za-z0-9]/g, "").slice(-8);
const at = (world: World, name: string) => `${short(world)}-eh-${name}`;
const everyone = ({ ids }: World) => [
  ids.member,
  ids.other,
  ids.admin,
  ids.banned,
];

/** Eight letters of a room's or a league's alphabet, one set for each name. */
const codes: Record<string, string> = {
  mine: "EHMNEAAA",
  theirs: "EHTHERAA",
  old: "EHPASTAA",
  none: "EHNNEAAA",
};

/* ── homes ──────────────────────────────────────────────────────────────── */

const listing = (
  world: World,
  name: string,
  authorId: string,
  n: number,
  more: Record<string, unknown> = {},
) => ({
  id: at(world, name),
  authorId,
  listingType: "RENT",
  propertyType: "ROOM",
  title: `Room ${name} é "1" 👍`,
  description: "A room that is long enough to be one.",
  priceCents: 100_000 + n * 100,
  beds: 2,
  baths: 1.5,
  city: "Rochester",
  state: "NY",
  lat: 43.1 + n / 100,
  lng: -77.6,
  createdAt: stamp(n),
  updatedAt: stamp(n),
  ...more,
});

const homes = async (world: World) => {
  const { db, ids } = world;
  await db.query(`delete from home_listing where "authorId" = any($1)`, [
    everyone(world),
  ]);
  await db.query(`delete from home_watch where "userId" = any($1)`, [
    everyone(world),
  ]);
  await db.query(`delete from home_roommate_profile where "userId" = any($1)`, [
    everyone(world),
  ]);
  await insert(db, "home_listing", [
    listing(world, "mine", ids.member, 1, {
      priceDroppedAt: new Date().toISOString(),
    }),
    listing(world, "theirs", ids.other, 2, {
      sqft: 800,
      petsAllowed: true,
      amenities: ["Laundry"],
    }),
    listing(world, "rented", ids.other, 3, { status: "RENTED" }),
    listing(world, "moderated", ids.member, 4, {
      status: "REMOVED",
      moderatedAt: stamp(5),
    }),
  ]);
  const saved = (name: string, userId: string, n: number) => ({
    id: at(world, `fav-${name}-${n}`),
    userId,
    listingId: at(world, name),
    createdAt: stamp(n),
  });
  await insert(db, "home_favorite", [
    saved("theirs", ids.member, 1),
    saved("rented", ids.member, 2),
    saved("mine", ids.other, 3),
  ]);
  await insert(db, "home_listing_price_change", [
    {
      id: at(world, "change"),
      listingId: at(world, "mine"),
      oldCents: 120_000,
      newCents: 100_100,
      source: "author",
      changedAt: new Date(Date.now() - 3_600_000).toISOString(),
    },
  ]);
  await insert(db, "home_watch", [
    {
      id: at(world, "watch"),
      userId: ids.member,
      label: "Near work",
      minPriceCents: 50_000,
      createdAt: stamp(1),
      updatedAt: stamp(1),
    },
  ]);
  const quiz = (userId: string, sleep: number, pets: string) => ({
    userId,
    sleep,
    guests: 3,
    cleanliness: 4,
    noise: 2,
    pets,
    updatedAt: stamp(1),
  });
  await insert(db, "home_roommate_profile", [
    quiz(ids.member, 1, "has"),
    quiz(ids.other, 4, "no"),
  ]);
};

const listingPaths = (tail: string) => (world: World) =>
  ["mine", "theirs", "rented", "moderated", "none"].map(
    (name) => `/api/homes/listings/${at(world, name)}${tail}`,
  );

const listingRows = (world: World) => [
  {
    text: `select title, "priceCents", status::text, city, lat, images, "imageAlts", "moderatedAt" is null,
      "priceDroppedAt" is null from home_listing where "authorId" = any($1) order by title, "priceCents"`,
    values: [everyone(world)],
  },
  {
    text: `select "userId", "listingId", "priceAlerts", note from home_favorite where "userId" = any($1)
      order by "userId", "listingId"`,
    values: [everyone(world)],
  },
  {
    text: `select "listingId", "oldCents", "newCents", source from home_listing_price_change
      where "listingId" like $1 order by "listingId", "newCents"`,
    values: [`${short(world)}-eh-%`],
  },
];

const draft = {
  listingType: "RENT",
  propertyType: "ROOM",
  title: " A new room é 👍 ",
  description: "A description long enough.",
  price: 950.55,
  beds: 1,
  baths: 1,
  city: "Rochester",
  state: "NY",
  lat: 43.1,
  lng: -77.6,
};

/* ── elections ──────────────────────────────────────────────────────────── */

const elections = async (world: World) => {
  const { db, ids } = world;
  await db.query(
    `delete from election_room where "ownerId" = any($1) or code like 'EH%'`,
    [everyone(world)],
  );
  await db.query(
    `delete from election_league where "ownerId" = any($1) or code like 'EH%'`,
    [everyone(world)],
  );
  const room = (
    name: string,
    ownerId: string,
    n: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(world, `room-${name}`),
    code: codes[name],
    name: `Room ${name}`,
    visibility: "PUBLIC",
    ownerId,
    electionDate: "2030-11-05",
    config: JSON.stringify({
      layout: "2h",
      panes: [
        { id: "a", kind: "chat" },
        { id: "a", kind: "bad" },
      ],
    }),
    createdAt: stamp(n),
    updatedAt: stamp(n),
    expiresAt: "2030-11-09T05:00:00.000Z",
    ...more,
  });
  await insert(db, "election_room", [
    room("mine", ids.member, 1, { visibility: "PRIVATE" }),
    room("theirs", ids.other, 2),
    room("old", ids.member, 3, { expiresAt: stamp(1) }),
  ]);
  const league = (name: string, ownerId: string, n: number) => ({
    id: at(world, `league-${name}`),
    code: codes[name],
    name: `League ${name}`,
    cycle: "2030",
    ownerId,
    createdAt: stamp(n),
  });
  await insert(db, "election_league", [
    league("mine", ids.member, 1),
    league("theirs", ids.other, 2),
  ]);
  await insert(
    db,
    "election_league_member",
    [
      ["mine", ids.member],
      ["theirs", ids.other],
    ].map(([name, userId]) => ({
      id: at(world, `lm-${name}`),
      leagueId: at(world, `league-${name}`),
      userId,
    })),
  );
};

const roomPaths = Object.values(codes)
  .map((code) => `/api/elections/rooms/${code}`)
  .concat("/api/elections/rooms/ehtheraa", "/api/elections/rooms/short");
const leaguePaths = Object.values(codes)
  .map((code) => `/api/elections/leagues/${code}`)
  .concat("/api/elections/leagues/short");
const roomRows = (world: World) => [
  {
    text: `select name, visibility::text, "ownerId", "electionDate", config, "expiresAt" from election_room
      where "ownerId" = any($1) order by name, "ownerId"`,
    values: [everyone(world)],
  },
];
const leagueRows = (world: World) => [
  {
    text: `select l.name, l.cycle, l."ownerId", m."userId" from election_league l
      left join election_league_member m on m."leagueId" = l.id where l."ownerId" = any($1)
      order by l.name, l."ownerId", m."userId"`,
    values: [everyone(world)],
  },
];

/* ── news ───────────────────────────────────────────────────────────────── */

const news = async (world: World) => {
  const { db } = world;
  const slug = (name: string) => at(world, `news-${name}`);
  await db.query("delete from news_article where slug like $1", [
    `${short(world)}-eh-news-%`,
  ]);
  await insert(
    db,
    "news_article",
    [
      [
        "summed",
        "PUBLISHED",
        JSON.stringify({ tldr: " It  happened. ", points: ["One", "", "Two"] }),
      ],
      ["short", "PUBLISHED", null],
      ["draft", "DRAFT", null],
    ].map(([name, status, summary]) => ({
      id: slug(name!),
      slug: slug(name!),
      title: `Title ${name} "1"`,
      date: "2026-01-01",
      description: "d",
      // Too short to be summed up, and written here: no page is asked for, and no model.
      content: "short",
      origin: "EDITORIAL",
      category: "World",
      sourceTitle: "s",
      sourceUrl: "https://example.invalid/a",
      sourcePublisher: "p",
      status,
      summary,
      summarizedAt: name === "short" ? new Date().toISOString() : null,
      updatedAt: stamp(1),
      publishedAt: stamp(1),
    })),
  );
};
const slugs = (world: World) =>
  ["summed", "short", "draft", "none"]
    .map((name) => ({ slug: at(world, `news-${name}`) }))
    .concat({ slug: "" });

export const electionsHomes: Domain = {
  name: "elections_homes",
  cases: [
    {
      endpoint: "GET /api/homes/listings",
      before: homes,
      paths: (world) => [
        "/api/homes/listings?lat=43.1&lng=-77.6",
        "/api/homes/listings?lat=43.1&lng=-77.6&sort=price_asc&pageSize=1&page=2",
        "/api/homes/listings?lat=43.1&lng=-77.6&sort=price_desc&pets=1&propertyTypes=ROOM,NONE&type=RENT",
        "/api/homes/listings?lat=43.1&lng=-77.6&reduced=1&minPrice=10&maxPrice=5000&minBeds=1&minBaths=1.5",
        "/api/homes/listings?lat=0&lng=0&location=Nowhere&radiusKm=1",
        "/api/homes/listings?lat=43.1&lng=-77.6&minBeds=1.5",
        "/api/homes/listings?scope=mine",
        "/api/homes/listings?scope=favorites",
        `/api/homes/listings?lat=43.1&lng=-77.6&x=${short(world)}`,
      ],
    },
    {
      endpoint: "POST /api/homes/listings",
      before: homes,
      paths: ["/api/homes/listings"],
      bodies: (world) => [
        draft,
        { ...draft, imageAlts: ["x".repeat(1001)] },
        { ...draft, images: [`/api/feed/image/${world.ids.other}-1.webp`] },
        { ...draft, price: 0 },
        { ...draft, sqft: null, availableFrom: "2026-05-01" },
        null,
        "{",
      ],
      rows: listingRows,
      unstable: ["id"],
    },
    {
      endpoint: "GET /api/homes/listings/$id",
      before: homes,
      paths: listingPaths(""),
      unstable: ["viewsCount"],
    },
    {
      endpoint: "PATCH /api/homes/listings/$id",
      before: homes,
      paths: listingPaths(""),
      bodies: [
        { status: "SOLD" },
        { status: "REMOVED" },
        { status: "NONE" },
        { ...draft, price: 500 },
        { ...draft, title: "x" },
        [],
      ],
      rows: listingRows,
    },
    {
      endpoint: "DELETE /api/homes/listings/$id",
      before: homes,
      paths: listingPaths(""),
      rows: listingRows,
    },
    {
      endpoint: "POST /api/homes/listings/$id/favorite",
      before: homes,
      paths: listingPaths("/favorite"),
      rows: listingRows,
    },
    {
      endpoint: "DELETE /api/homes/listings/$id/favorite",
      before: homes,
      paths: listingPaths("/favorite"),
      rows: listingRows,
    },
    {
      endpoint: "PUT /api/homes/listings/$id/favorite/alerts",
      before: homes,
      paths: listingPaths("/favorite/alerts"),
      bodies: [{ enabled: false }, { enabled: "no" }],
      rows: listingRows,
    },
    {
      endpoint: "PUT /api/homes/listings/$id/favorite/note",
      before: homes,
      paths: listingPaths("/favorite/note"),
      bodies: [
        { note: " near\r\nthe park " },
        { note: "" },
        { note: "x".repeat(1001) },
        {},
      ],
      rows: listingRows,
    },
    {
      endpoint: "GET /api/homes/listings/$id/prices",
      before: homes,
      paths: listingPaths("/prices"),
    },
    {
      endpoint: "GET /api/homes/listings/$id/roommate",
      before: homes,
      paths: listingPaths("/roommate"),
    },
    {
      endpoint: "GET /api/homes/roommate",
      before: homes,
      paths: ["/api/homes/roommate"],
    },
    {
      endpoint: "PUT /api/homes/roommate",
      before: homes,
      paths: ["/api/homes/roommate"],
      bodies: [
        { sleep: 2, guests: 2, cleanliness: 2, noise: 2, pets: "fine" },
        { sleep: 9 },
      ],
      rows: (world) => [
        {
          text: `select "userId", sleep, pets from home_roommate_profile where "userId" = any($1) order by "userId"`,
          values: [everyone(world)],
        },
      ],
    },
    {
      endpoint: "GET /api/homes/compare",
      before: homes,
      paths: (world) => [
        `/api/homes/compare?ids=${at(world, "rented")},${at(world, "theirs")},${at(world, "mine")},!`,
        `/api/homes/compare?ids=${at(world, "theirs")},${at(world, "theirs")},none`,
        "/api/homes/compare?ids=a,b,c,d,e",
        "/api/homes/compare?ids=",
        "/api/homes/compare",
      ],
    },
    {
      endpoint: "GET /api/homes/geocode",
      paths: ["/api/homes/geocode", "/api/homes/geocode?q=%20ab%20"],
    },
    {
      endpoint: "GET /api/homes/watches",
      before: homes,
      paths: ["/api/homes/watches"],
    },
    {
      endpoint: "POST /api/homes/watches",
      before: homes,
      paths: ["/api/homes/watches"],
      bodies: [
        {
          label: " New ",
          radiusKm: 2.5,
          lat: 43,
          lng: -77,
          minPrice: 10.5,
          propertyTypes: ["ROOM"],
        },
        { label: "" },
      ],
      rows: (world) => [
        {
          text: `select "userId", label, "radiusKm", "minPriceCents", "propertyTypes"::text, active from home_watch
            where "userId" = any($1) order by "userId", label`,
          values: [everyone(world)],
        },
      ],
      unstable: ["id"],
    },
    {
      endpoint: "PATCH /api/homes/watches",
      before: homes,
      paths: ["/api/homes/watches"],
      bodies: (world) => [
        { id: at(world, "watch"), active: false },
        { id: "none", active: true },
        {},
      ],
      rows: (world) => [
        {
          text: "select active from home_watch where id = $1",
          values: [at(world, "watch")],
        },
      ],
    },
    {
      endpoint: "DELETE /api/homes/watches",
      before: homes,
      paths: (world) => [
        `/api/homes/watches?id=${at(world, "watch")}`,
        "/api/homes/watches?id=%20",
        "/api/homes/watches",
      ],
      rows: (world) => [
        {
          text: "select id from home_watch where id = $1",
          values: [at(world, "watch")],
        },
      ],
    },
    { endpoint: "GET /api/homes/ai-image", paths: ["/api/homes/ai-image"] },
    {
      // With no key there is no picture, and nothing is asked.
      endpoint: "POST /api/homes/ai-image",
      paths: ["/api/homes/ai-image"],
      bodies: [{ prompt: "a kitchen" }, { prompt: "" }, {}],
    },
    { endpoint: "GET /api/gif/search", paths: ["/api/gif/search?q=cat"] },
    {
      endpoint: "POST /api/rmhcharacters/advisor",
      paths: ["/api/rmhcharacters/advisor"],
      // Only what is refused before a model would be asked.
      bodies: [
        {},
        { system: "dnd5e", question: " ", sheet: "" },
        { system: "other", question: "q", sheet: "" },
      ],
    },
    {
      endpoint: "POST /api/news/summary",
      before: news,
      paths: ["/api/news/summary"],
      bodies: slugs,
    },
    {
      endpoint: "POST /api/news/discussion",
      before: news,
      paths: ["/api/news/discussion"],
      bodies: slugs,
      rows: (world) => [
        {
          text: `select a.slug, p."userId", p.content, p.kind from news_article a join rmheet p on p.id = a."postId"
            where a.slug like $1 order by a.slug`,
          values: [`${short(world)}-eh-news-%`],
        },
      ],
      unstable: ["postId", "postHref"],
    },
    {
      endpoint: "GET /api/elections/rooms",
      before: elections,
      paths: [
        "/api/elections/rooms?cycle=2030",
        "/api/elections/rooms?cycle=2031",
        "/api/elections/rooms",
      ],
    },
    {
      endpoint: "POST /api/elections/rooms",
      before: elections,
      paths: ["/api/elections/rooms"],
      bodies: [
        { name: " My room ", visibility: "PUBLIC", cycle: "2030" },
        {
          name: "My room",
          visibility: "PRIVATE",
          cycle: "2030-03-10",
          config: { layout: "9" },
        },
        { name: "My room", visibility: "PRIVATE", cycle: "2020" },
        { name: "x", visibility: "PUBLIC", cycle: "2030" },
      ],
      rows: roomRows,
      unstable: ["code"],
    },
    {
      endpoint: "GET /api/elections/rooms/$code",
      before: elections,
      paths: roomPaths,
    },
    {
      endpoint: "PATCH /api/elections/rooms/$code",
      before: elections,
      paths: roomPaths,
      bodies: [
        {
          name: "Renamed",
          config: { layout: "1", panes: [{ id: "m", kind: "map" }] },
        },
        { visibility: "PRIVATE" },
        { config: null },
        {
          config: {
            layout: "1",
            panes: [{ id: "s", kind: "stream", url: "https://example.com" }],
          },
        },
        {},
      ],
      rows: roomRows,
    },
    {
      endpoint: "DELETE /api/elections/rooms/$code",
      before: elections,
      paths: roomPaths,
      rows: roomRows,
    },
    {
      endpoint: "POST /api/elections/chat",
      before: elections,
      paths: ["/api/elections/chat"],
      bodies: [
        { cycle: "2030", text: "hello" },
        { cycle: "2030", room: "ehtheraa", text: "see x.com" },
        { cycle: "2030", text: "   " },
        { cycle: "nope", text: "hello" },
        {},
      ],
      unstable: ["id"],
    },
    {
      endpoint: "DELETE /api/elections/chat",
      before: elections,
      paths: [
        "/api/elections/chat?cycle=2030&id=00000000-0000-0000-0000-000000000000",
        `/api/elections/chat?cycle=2030&room=${codes.mine}&id=00000000-0000-0000-0000-000000000000`,
        "/api/elections/chat?cycle=2030&id=nope",
      ],
    },
    {
      endpoint: "POST /api/elections/chat/react",
      before: elections,
      paths: ["/api/elections/chat/react"],
      bodies: [
        { cycle: "2030", emoji: "🔥" },
        { cycle: "2030", emoji: "x" },
        { cycle: "nope", emoji: "🔥" },
      ],
    },
    {
      endpoint: "GET /api/elections/leagues",
      before: elections,
      paths: ["/api/elections/leagues"],
    },
    {
      endpoint: "POST /api/elections/leagues",
      before: elections,
      paths: ["/api/elections/leagues"],
      bodies: [
        { name: " Our\tleague ", cycle: "2030" },
        { name: "x", cycle: "2030" },
        { name: "League", cycle: "none" },
      ],
      rows: leagueRows,
      unstable: ["code"],
    },
    {
      endpoint: "POST /api/elections/leagues/$code",
      before: elections,
      paths: leaguePaths,
      rows: leagueRows,
    },
    {
      endpoint: "DELETE /api/elections/leagues/$code",
      before: elections,
      paths: leaguePaths,
      rows: leagueRows,
    },
    {
      endpoint: "GET /api/elections/markets",
      paths: ["/api/elections/markets"],
    },
  ],
};
