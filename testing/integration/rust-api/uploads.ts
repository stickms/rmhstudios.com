/**
 * Uploads and their removal. A body here is text, so a form can carry only files whose bytes are UTF-8: the sounds,
 * and what is refused. **No picture that is kept is compared**, and an avatar with a file is not asked at all: the
 * Node app of the comparison runs as production, which keeps no profile's files in a folder.
 */
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import type { Domain, World } from "./cases";

type Part = [name: string, value: string, filename?: string, type?: string];

const BOUNDARY = "rust-api-uploads";
const form = (...parts: Part[]) =>
  parts
    .map(
      ([name, value, filename, type]) =>
        `--${BOUNDARY}\r\nContent-Disposition: form-data; name="${name}"${filename === undefined ? "" : `; filename="${filename}"`}\r\n${type ? `Content-Type: ${type}\r\n` : ""}\r\n${value}\r\n`,
    )
    .join("") + `--${BOUNDARY}--\r\n`;
const asForm = () => [
  { "content-type": `multipart/form-data; boundary=${BOUNDARY}` },
];
const asFields = () => [
  { "content-type": "application/x-www-form-urlencoded" },
];

const file = (name: string, value: string, type = "image/png"): Part => [
  name,
  value,
  "f.bin",
  type,
];
const junk = (name: string) => file(name, "not a picture");

const OGG = `OggS${"x".repeat(40)}`;
/** 1a 45 df a3, the last two of which are one letter in UTF-8. */
const WEBM = `\u001aE\u07e3${"x".repeat(40)}`;
const MP4 = `\u0000\u0000\u0000\u0018ftypM4A ${"x".repeat(20)}`;

const readers = (world: World) => Object.values(world.ids);

function keep(key: string, body: string) {
  const to = path.resolve(process.env.LOCAL_STORAGE_DIR || ".uploads", key);
  mkdirSync(path.dirname(to), { recursive: true });
  writeFileSync(to, body);
}

/** A profile row for each of these, with these columns as given. */
async function profiles(
  { db }: World,
  rows: [userId: string, columns: Record<string, unknown>][],
) {
  for (const [userId, columns] of rows) {
    await db.query(
      `insert into user_profile (id, "userId", "updatedAt") values ($1, $2, now()) on conflict ("userId") do nothing`,
      [`uploads-${userId}`, userId],
    );
    const names = Object.keys(columns);
    await db.query(
      `update user_profile set ${names.map((name, i) => `"${name}" = $${i + 2}`).join()} where "userId" = $1`,
      [userId, ...Object.values(columns)],
    );
  }
}

async function clips({ db, ids }: World) {
  const keys: [string, string | null][] = [
    [ids.member, `profile-pronunciation/${ids.member}-1-1.ogg`],
    [ids.other, null],
    // A row whose file is gone, and a key that leaves its folder.
    [ids.admin, `profile-pronunciation/${ids.admin}-gone.ogg`],
    [ids.banned, "profile-pronunciation/../escape.ogg"],
  ];
  keep(keys[0]![1]!, OGG);
  for (const [userId, key] of keys)
    await db.query(
      `insert into profile_plus ("userId", "pronunciationKey", "pronunciationMs", "updatedAt") values ($1, $2, 900, now())
       on conflict ("userId") do update set "pronunciationKey" = $2, "pronunciationMs" = 900`,
      [userId, key],
    );
}

const profileRows = (world: World) => [
  {
    text: `select "userId", "customImage", "customImageSizeBytes", "bannerUrl", "bannerSizeBytes" from user_profile
           where "userId" = any($1) order by "userId"`,
    values: [readers(world)],
  },
  {
    text: `select id, image from "user" where id = any($1) order by id`,
    values: [readers(world)],
  },
];
const clipRows = (world: World) => [
  {
    text: `select "userId", regexp_replace("pronunciationKey", '-[0-9]+-[0-9]+[.]', '-N.'), "pronunciationMs"
           from profile_plus where "userId" = any($1) order by "userId"`,
    values: [readers(world)],
  },
];
const mediaRows = (world: World) => [
  {
    text: `select "userId", split_part(url, '.', 2), split_part(key, '/', 1), "contentType", bytes, status::text, tier
           from "Media" where "userId" = any($1) and key like 'card-sound/%' order by "userId", bytes`,
    values: [readers(world)],
  },
];

export const uploads: Domain = {
  name: "uploads",
  async seed({ db, ids }) {
    // As many stamps as may be made, and as many as may be made in a day. Taken down, so that no list shows them.
    for (const [creator, count, age] of [
      [ids.other, 12, "30 days"],
      [ids.admin, 3, "1 hour"],
    ] as const)
      for (let i = 0; i < count; i++)
        await db.query(
          `insert into stamp (id, "creatorId", name, "imageKey", "imageUrl", width, height, bytes, "removedAt", "createdAt")
           values ($1, $2, 'seed', 'profile-stamps/seed.webp', '/api/stamps/image/seed.webp', 88, 31, 10, now(),
                   now() - $3::interval - make_interval(secs => $4)) on conflict do nothing`,
          [`uploads-${creator}-${i}`, creator, age, i],
        );
    return {};
  },
  cases: [
    {
      endpoint: "POST /api/rmharks/image",
      paths: ["/api/rmharks/image"],
      bodies: [
        form(),
        form(["images", "a string"]),
        form(file("images", "")),
        form(junk("images")),
        form(
          junk("images"),
          junk("images"),
          junk("images"),
          junk("images"),
          junk("images"),
        ),
        "--broken",
      ],
      headers: () => [...asForm(), ...asFields()],
    },
    {
      endpoint: "POST /api/profile/avatar",
      paths: ["/api/profile/avatar"],
      bodies: [form(), form(["avatar", "a string"]), form(file("avatar", ""))],
      headers: asForm,
    },
    {
      endpoint: "DELETE /api/profile/avatar",
      paths: ["/api/profile/avatar"],
      async before(world) {
        const { member, other, admin } = world.ids;
        keep(`user-avatars/${member}-seed.webp`, "picture");
        await profiles(world, [
          [
            member,
            {
              customImage: `/api/profile/avatar/${member}-seed.webp`,
              customImageSizeBytes: 7,
            },
          ],
          [
            other,
            {
              customImage: "https://elsewhere.example/a.png",
              customImageSizeBytes: 7,
            },
          ],
          [admin, { customImage: null, customImageSizeBytes: null }],
        ]);
        // One whose own picture an older server overwrote, and one who has a picture from elsewhere.
        await world.db.query(`update "user" set image = $2 where id = $1`, [
          member,
          `/api/profile/avatar/${member}-old.webp`,
        ]);
        await world.db.query(`update "user" set image = $2 where id = $1`, [
          other,
          "https://elsewhere.example/me.png",
        ]);
      },
      rows: profileRows,
    },
    {
      endpoint: "POST /api/profile/banner",
      paths: ["/api/profile/banner"],
      bodies: [
        form(),
        form(["banner", "a string"]),
        form(file("banner", "")),
        form(junk("banner")),
        form(junk("banner"), ["original", "a string"]),
        form(junk("banner"), file("original", "")),
        form(junk("banner"), junk("original")),
        form(junk("banner"), ["source", "other"]),
        form(junk("banner"), ["source", "keep"]),
        form(junk("original")),
        "--broken",
      ],
      headers: () => [...asForm(), ...asFields()],
      rows: profileRows,
    },
    {
      endpoint: "DELETE /api/profile/banner",
      paths: ["/api/profile/banner"],
      async before(world) {
        const { member, other, admin } = world.ids;
        keep(`user-banners/${member}-seed.webp`, "picture");
        await profiles(world, [
          [
            member,
            {
              bannerUrl: `/api/profile/banner/${member}-seed.webp`,
              bannerSizeBytes: 7,
            },
          ],
          [
            other,
            {
              bannerUrl: "https://elsewhere.example/b.png",
              bannerSizeBytes: 7,
            },
          ],
          [admin, { bannerUrl: null, bannerSizeBytes: null }],
        ]);
      },
      rows: profileRows,
    },
    {
      endpoint: "POST /api/profile/pronunciation",
      paths: ["/api/profile/pronunciation"],
      bodies: [
        form(),
        form(["audio", "a string"]),
        form(file("audio", "", "audio/ogg")),
        form(file("audio", OGG, "audio/ogg"), ["durationMs", "900.5"]),
        form(file("audio", WEBM, "Audio/WebM;codecs=opus"), [
          "durationMs",
          "5600",
        ]),
        form(file("audio", MP4, "audio/mpeg"), ["durationMs", " 0x10 "]),
        form(file("audio", OGG, "audio/ogg"), ["durationMs", "5601"]),
        form(file("audio", OGG, "audio/ogg"), ["durationMs", "0"]),
        form(file("audio", OGG, "audio/ogg")),
        form(file("audio", OGG, "audio/ogg"), ["durationMs", "soon"]),
        form(file("audio", OGG, "text/html"), ["durationMs", "900"]),
        form(file("audio", "<html>not a sound</html>", "audio/ogg"), [
          "durationMs",
          "900",
        ]),
        form(file("audio", `OggS${"x".repeat(160 * 1024)}`, "audio/ogg"), [
          "durationMs",
          "900",
        ]),
        form(file("audio", `OggS${"x".repeat(300 * 1024)}`, "audio/ogg"), [
          "durationMs",
          "900",
        ]),
        "--broken",
      ],
      headers: asForm,
      before: clips,
      rows: clipRows,
      // The clip's version is its file's name, which holds the moment and a random number.
      unstable: ["pronunciationUrl"],
    },
    {
      endpoint: "DELETE /api/profile/pronunciation",
      paths: ["/api/profile/pronunciation"],
      before: clips,
      rows: clipRows,
    },
    {
      endpoint: "GET /api/profile/$id/pronunciation",
      paths: (world) => [
        ...readers(world).map((id) => `/api/profile/${id}/pronunciation`),
        `/api/profile/${world.ids.member}/pronunciation?v=old`,
        "/api/profile/nobody-here/pronunciation",
      ],
      before: clips,
    },
    {
      endpoint: "POST /api/study/card-images",
      paths: ["/api/study/card-images"],
      bodies: [
        form(),
        form(["image", "a string"]),
        form(file("image", "")),
        form(junk("image")),
        "--broken",
      ],
      headers: asForm,
    },
    {
      endpoint: "POST /api/study/card-sound",
      paths: ["/api/study/card-sound"],
      bodies: [
        form(),
        form(["audio", "a string"]),
        form(file("audio", OGG, "audio/ogg"), ["durationMs", "900.5"]),
        form(file("audio", WEBM, "text/html"), ["durationMs", "15000"]),
        form(file("audio", MP4), ["durationMs", "1"]),
        form(file("audio", OGG), ["durationMs", "0.5"]),
        form(file("audio", OGG), ["durationMs", "15001"]),
        form(file("audio", OGG)),
        form(file("audio", "<html>not a sound</html>", "audio/ogg"), [
          "durationMs",
          "900",
        ]),
        form(file("audio", `OggS${"x".repeat(512 * 1024)}`), [
          "durationMs",
          "900",
        ]),
        form(file("audio", `OggS${"x".repeat(600 * 1024)}`), [
          "durationMs",
          "900",
        ]),
        "--broken",
      ],
      headers: asForm,
      async before(world) {
        await world.db.query(
          `delete from "Media" where "userId" = any($1) and key like 'card-sound/%'`,
          [readers(world)],
        );
      },
      rows: mediaRows,
      // The file's name is random.
      unstable: ["url"],
    },
    {
      endpoint: "POST /api/stamps",
      paths: ["/api/stamps"],
      bodies: [
        form(),
        form(["image", "a string"]),
        form(file("image", "")),
        form(junk("image")),
        form(junk("image"), ["name", "   "]),
        form(junk("image"), ["name", "n".repeat(41)]),
        // Past the name: the member is told of the format, the others of the cap they have reached.
        form(junk("image"), ["name", ' "quoted" 👍 ']),
        form(file("image", "x".repeat(96 * 1024 + 1)), ["name", "big"]),
        form(file("image", "x".repeat(200 * 1024)), ["name", "bigger"]),
        "--broken",
      ],
      headers: asForm,
      rows: (world) => [
        {
          text: `select "creatorId", count(*)::int from stamp where "creatorId" = any($1) group by 1 order by 1`,
          values: [readers(world)],
        },
      ],
    },
    {
      endpoint: "POST /api/photo-of-the-day",
      paths: ["/api/photo-of-the-day"],
      bodies: [
        form(),
        form(["image", "a string"]),
        form(file("image", "")),
        form(junk("image"), ["caption", "hi"]),
        "--broken",
      ],
      headers: () => [...asForm(), ...asFields()],
      rows: (world) => [
        {
          text: `select "userId", "dayKey", caption from photo_nomination where "userId" = any($1) order by 1, 2`,
          values: [readers(world)],
        },
      ],
    },
  ],
};
