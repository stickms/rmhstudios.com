/** A member's year in numbers, and a made page ready to run. */
import type { Domain, Ids } from "./cases";
import { put } from "./put";

const at = (ids: Ids, name: string) => `${ids.member}-wv-${name}`;
const PAGES = ["ready", "building", "removed", "widget", "empty"];

const SPEC = [
  { key: "c", label: "  Colour ", type: "color", default: "#aabbcc", more: 1 },
  {
    key: "7",
    label: "x".repeat(60),
    type: "range",
    default: 99,
    min: 0,
    max: 10,
    step: -1,
  },
  {
    key: "r",
    label: "Range",
    type: "range",
    default: 1.5,
    min: -2.5,
    max: 2.5,
    step: 0.1,
  },
  { key: "t", label: "T", type: "toggle", default: false },
  {
    key: "s",
    label: "S",
    type: "select",
    default: "b",
    options: ["a", "b", "a", "", 5, "x".repeat(41)],
  },
  { key: "c", label: "Twice", type: "toggle", default: true },
  { key: "bad key", label: "B", type: "toggle", default: true },
  { key: "n", label: "   ", type: "toggle", default: true },
  { key: "m", label: "M", type: "range", default: 1, min: 3, max: 3 },
  { key: "o", label: "O", type: "select", default: "z", options: ["a"] },
  { key: "u", label: "U", type: "slider", default: 1 },
  null,
  "text",
];
const VALUES = [
  { c: "#000000", "7": 50, r: -9, t: true, s: "a", gone: 1 },
  { c: "red", "7": "5", r: null, t: 1, s: "z" },
];

export const wrappedVibe: Domain = {
  name: "wrapped-vibe",
  async seed(world) {
    const { member, other } = world.ids;
    const ids = world.ids;
    const updatedAt = new Date();
    for (const [n, name] of PAGES.entries()) {
      await put(world, "vibe_page", [
        {
          id: at(ids, name),
          slug: at(ids, name),
          prompt: `Prompt ${name}`,
          title: n % 2 ? null : `Title ${name}`,
          html: "<p>",
          conversationHistory: "[]",
          status: name === "building" || name === "removed" ? name : "ready",
          kind: name === "widget" ? "widget" : "page",
          tweakValues: JSON.stringify(VALUES[n % 2]),
          updatedAt,
        },
      ]);
      if (name === "empty") continue;
      for (const v of [1, 2]) {
        await put(world, "vibe_page_version", [
          {
            id: at(ids, `${name}-${v}`),
            pageId: at(ids, name),
            prompt: "p",
            title: v === 2 ? "" : `Version "é" ${v}`,
            description: v === 2 ? null : "d",
            html: `<p>${v}</p>`,
            conversationHistory: "[]",
            tweakSpec: JSON.stringify(v === 2 ? SPEC : {}),
            createdAt: new Date(Date.UTC(2026, 0, v)),
          },
        ]);
      }
    }
    // A year with something of every kind, in two months that tie.
    for (let n = 0; n < 6; n++) {
      await put(world, "rmheet", [
        {
          id: at(ids, `p${n}`),
          userId: member,
          content: `Year ${n} "é"`,
          likeCount: n === 2 ? 1000 : n,
          createdAt: new Date(Date.UTC(2025, n < 3 ? 2 : 6, 1 + n, 12)),
          updatedAt,
        },
      ]);
    }
    await put(world, "rmheet_like", [
      {
        id: at(ids, "l1"),
        rmheetId: at(ids, "p0"),
        userId: other,
        createdAt: new Date(Date.UTC(2025, 0, 1, 0)),
      },
    ]);
    await put(world, "rmheet_comment", [
      {
        id: at(ids, "c1"),
        rmheetId: at(ids, "p0"),
        userId: other,
        content: "c",
        createdAt: new Date(Date.UTC(2025, 11, 31, 23)),
        updatedAt,
      },
      {
        id: at(ids, "c2"),
        rmheetId: at(ids, "p0"),
        userId: member,
        content: "c",
        createdAt: new Date(Date.UTC(2025, 5, 1)),
        updatedAt,
      },
    ]);
    await put(world, "game_playtime_day", [
      { userId: member, gameId: "altair", day: "2025-04-01", seconds: 60 },
      { userId: member, gameId: "altair", day: "2025-04-02", seconds: 40 },
      { userId: member, gameId: "rmhtype", day: "2025-04-01", seconds: 100 },
      {
        userId: member,
        gameId: "not-a-title",
        day: "2025-04-01",
        seconds: 5000,
      },
      { userId: member, gameId: "altair", day: "2024-04-01", seconds: 1 },
    ]);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/wrapped",
      paths: [
        "",
        "?year=2025",
        "?year=2025abc",
        "?year=2019",
        "?year=9999",
        "?year=x",
        "?year=2021",
      ].map((query) => `/api/wrapped${query}`),
      // The others wrote posts with as many likes as each other, of which Node takes whichever the database gives.
      readers: ["nobody", "member", "banned"],
    },
    {
      endpoint: "GET /api/vibe/page/$slug",
      paths: ({ ids }) =>
        [...PAGES, "none"].flatMap((name) =>
          [
            "",
            "?versionId=",
            `?versionId=${at(ids, `${name}-1`)}`,
            `?versionId=${at(ids, "ready-2")}`,
            "?versionId=x",
          ]
            .map((query) => `/api/vibe/page/${at(ids, name)}${query}`)
            .concat(
              name === "ready"
                ? [
                    `/api/vibe/page/${at(ids, name)}?versionId=${"x".repeat(41)}`,
                  ]
                : [],
            ),
        ),
    },
  ],
};
