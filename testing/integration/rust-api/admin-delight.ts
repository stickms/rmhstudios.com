/** The April Fools switch, the hunt, the museum and the translations. Their tables are these cases' alone. */
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const id = ({ ids }: World, name: string | number) =>
  `${ids.member}-del-${name}`.slice(-38);
const day = (n: number) => new Date(Date.UTC(2026, 0, n)).toISOString();

async function fools(world: World) {
  await world.db.query("delete from delight_setting where key = 'aprilfools'");
  await insert(world.db, "delight_setting", [
    { key: "aprilfools", value: "0", updatedAt: day(1) },
  ]);
}

async function hunts(world: World) {
  const { db, ids } = world;
  await db.query("delete from hunt");
  await insert(db, "hunt", [
    { id: id(world, "on"), title: "On é", active: true, createdAt: day(3) },
    { id: id(world, "off"), title: "Off", createdAt: day(4) },
    { id: id(world, "bare"), title: "No clues", createdAt: day(1) },
  ]);
  await insert(
    db,
    "hunt_clue",
    [2, 1].flatMap((position) =>
      ["on", "off"].map((hunt) => ({
        id: id(world, `${hunt}-c${position}`),
        huntId: id(world, hunt),
        position,
        clueText: `Clue ${position}`,
        hint: "h",
        answer: "a",
        hiddenPath: "/news",
      })),
    ),
  );
  await insert(
    db,
    "hunt_progress",
    [ids.member, ids.other, ids.admin].map((userId, n) => ({
      id: id(world, `p${n}`),
      huntId: id(world, "on"),
      userId,
      finishedAt: n ? day(5) : null,
    })),
  );
}

const huntRows = () => [
  { text: "select title, active from hunt order by title" },
  {
    text: `select h.title, c.position, c."clueText", c.hint, c.answer, c."hiddenPath"
      from hunt_clue c join hunt h on h.id = c."huntId" order by 1, 2`,
  },
  { text: `select count(*) from hunt_progress` },
];

async function eras(world: World) {
  await world.db.query("delete from site_era");
  await insert(world.db, "site_era", [
    {
      id: id(world, "era"),
      eraDate: "2020-01-01",
      title: "Then",
      body: "Body",
      imageUrl: "https://example.test/a.png",
    },
  ]);
}

const eraRows = () => [
  {
    text: `select "eraDate"::text, title, body, "imageUrl" from site_era order by 1, 2, 3`,
  },
];

const ERA = { eraDate: "2021-06-15", title: " Title é ", body: "Body text" };
const ERAS = [
  ERA,
  { ...ERA, imageUrl: " https://example.test/b.png " },
  { ...ERA, imageUrl: null },
  { ...ERA, imageUrl: "http://example.test/b.png" },
  { ...ERA, imageUrl: "https://" },
  { ...ERA, imageUrl: "not a url" },
  { ...ERA, eraDate: "2021-02-30" },
  { ...ERA, eraDate: "2021-13-01" },
  { ...ERA, eraDate: "21-01-01" },
  { ...ERA, title: "x" },
  { ...ERA, body: "x".repeat(2001) },
  { title: "No date", body: "b b" },
];

async function translations(world: World) {
  const { db, ids } = world;
  await db.query("delete from translation_suggestion");
  const row = (
    name: string,
    more: Record<string, unknown> & { key: string },
  ) => ({
    id: id(world, name),
    userId: ids.member,
    locale: "zh",
    ns: "common",
    text: `Text ${name} "é" \u2028 \u0001 \n`,
    createdAt: day(2),
    ...more,
  });
  await insert(db, "translation_suggestion", [
    row("a", { key: "title", votes: 5 }),
    row("b", { key: "title", userId: ids.other, status: "accepted" }),
    row("c", { key: "title", userId: ids.admin, createdAt: day(1) }),
    row("d", { key: "404", status: "accepted" }),
    row("e", { key: "a.b", ns: "admin", status: "accepted" }),
    row("f", { key: "x", locale: "ar", status: "accepted" }),
    row("g", { key: "y", status: "rejected" }),
    row("h", { key: "z", votes: 5, createdAt: day(1) }),
  ]);
}

const translationRows = () => [
  {
    text: `select id, status, votes from translation_suggestion order by id`,
  },
];

const DELIGHT = "/api/admin/delight";

const writes = (
  endpoint: string,
  paths: Case["paths"],
  bodies: Case["bodies"],
  before: (world: World) => Promise<void>,
  rows: Case["rows"],
): Case => ({ endpoint, paths, bodies, before, rows });

export const adminDelight: Domain = {
  name: "admin-delight",
  cases: [
    {
      endpoint: `GET ${DELIGHT}/fools`,
      paths: [`${DELIGHT}/fools`],
      before: fools,
      fresh: true,
    },
    writes(
      `POST ${DELIGHT}/fools`,
      [`${DELIGHT}/fools`],
      [{ on: true }, { on: false }, { on: 1 }, {}],
      fools,
      () => [{ text: "select key, value from delight_setting order by key" }],
    ),
    {
      endpoint: `GET ${DELIGHT}/hunts`,
      paths: [`${DELIGHT}/hunts`],
      before: hunts,
    },
    writes(
      `POST ${DELIGHT}/hunts`,
      [`${DELIGHT}/hunts`],
      [
        {
          title: " New hunt ",
          clues: [
            {
              clueText: "First clue",
              answer: "  The ANSWER, é! 42 ",
              hiddenPath: "/a/b-c.d~e_f",
            },
            {
              clueText: "Second",
              hint: " hint ",
              answer: "ΟΔΟΣ  İ",
              hiddenPath: "/",
            },
          ],
        },
        { title: "t", clues: [] },
        { title: "Title", clues: [] },
        {
          title: "Title",
          clues: [{ clueText: "cl", answer: "a", hiddenPath: "//x" }],
        },
        {
          title: "Title",
          clues: [{ clueText: "cl", answer: "a", hiddenPath: "/a?b" }],
        },
        {
          title: "Title",
          clues: [
            { clueText: "cl", answer: "a", hiddenPath: "/a", hint: null },
          ],
        },
        {
          title: "Title",
          clues: Array.from({ length: 21 }, () => ({
            clueText: "cl",
            answer: "a",
            hiddenPath: "/a",
          })),
        },
      ],
      hunts,
      huntRows,
    ),
    writes(
      `PATCH ${DELIGHT}/hunts/$id`,
      (world: World) =>
        ["on", "off", "nothing"].map(
          (name) => `${DELIGHT}/hunts/${id(world, name)}`,
        ),
      [{ active: true }, { active: false }, { active: "true" }],
      hunts,
      huntRows,
    ),
    {
      endpoint: `DELETE ${DELIGHT}/hunts/$id`,
      paths: (world: World) =>
        ["on", "nothing"].map((name) => `${DELIGHT}/hunts/${id(world, name)}`),
      before: hunts,
      rows: huntRows,
    },
    writes(
      `POST ${DELIGHT}/museum`,
      [`${DELIGHT}/museum`],
      ERAS,
      eras,
      eraRows,
    ),
    writes(
      `PUT ${DELIGHT}/museum/$id`,
      (world: World) =>
        ["era", "nothing"].map(
          (name) => `${DELIGHT}/museum/${id(world, name)}`,
        ),
      ERAS,
      eras,
      eraRows,
    ),
    {
      endpoint: `DELETE ${DELIGHT}/museum/$id`,
      paths: (world: World) =>
        ["era", "nothing"].map(
          (name) => `${DELIGHT}/museum/${id(world, name)}`,
        ),
      before: eras,
      rows: eraRows,
    },
    {
      endpoint: `GET ${DELIGHT}/translations`,
      paths: ["zh", "ar", "fr", "en", "xx", "too-long-a-one", ""]
        .map((locale) => `${DELIGHT}/translations?locale=${locale}`)
        .concat(`${DELIGHT}/translations`),
      before: translations,
    },
    writes(
      `POST ${DELIGHT}/translations/$id`,
      (world: World) =>
        ["a", "b", "g", "nothing"].map(
          (name) => `${DELIGHT}/translations/${id(world, name)}`,
        ),
      [{ status: "accepted" }, { status: "rejected" }, { status: "open" }, {}],
      translations,
      translationRows,
    ),
    {
      endpoint: `GET ${DELIGHT}/translations/export`,
      paths: [
        "",
        "?locale=zh",
        "?locale=fr",
        "?locale=",
        "?locale=123456789",
      ].map((query) => `${DELIGHT}/translations/export${query}`),
      before: translations,
    },
  ],
};
