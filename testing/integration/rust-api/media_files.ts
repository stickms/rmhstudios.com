/**
 * The GETs that send a stored file. The files are written into the folder the store is without `S3_*`
 * (`.uploads` in the folder the servers run in), under names that hold the member's id.
 *
 * A picture made smaller on demand is not asked for where there is one: sharp's bytes are not the Rust
 * encoder's. Every way of asking that finds none is.
 */
import { createHash, createHmac } from "node:crypto";
import { existsSync } from "node:fs";
import { mkdir, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { brotliCompressSync, gzipSync } from "node:zlib";
import type { Domain, World } from "./cases";
import { insert } from "./insert";

const STORE = join(import.meta.dirname, "../../..", ".uploads");

/** The member's id as a name, and in lower case for where only that is taken. */
const me = ({ ids }: World) => ids.member;
const low = (world: World) =>
  me(world)
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "");
const hash = (world: World, name: string) =>
  createHash("sha256")
    .update(`${me(world)}-${name}`)
    .digest("hex");
const digits = (world: World) =>
  String(parseInt(hash(world, "icon").slice(0, 5), 16));

async function file(key: string, body: string | Buffer, brotli = false) {
  const path = join(STORE, key);
  await mkdir(dirname(path), { recursive: true });
  await writeFile(path, brotli ? brotliCompressSync(body) : body);
  if (brotli) await writeFile(`${path}.enc`, "br");
}

/** Bytes that are no picture, with every byte value among the text. */
const BYTES = '0123456789 stored bytes of a file \u00e4\u00f6 "quoted" 👍\n';

const ranges = () =>
  [
    "bytes=0-3",
    "bytes=5-",
    "bytes=-4",
    "bytes=-0",
    "bytes=-99999",
    "bytes=0-99999",
    "bytes=99999-",
    "bytes=9-2",
    "bytes=-",
    "bytes=0-1,4-5",
    "items=0-3",
    " bytes=1-1 ",
  ].map((range) => ({ Range: range }));

const encodings = () =>
  ["br", "gzip, br;q=0.5", "br;q=0", "gzip", "identity"].map((accepted) => ({
    "Accept-Encoding": accepted,
  }));

/** The plain ways to be wrong for a name in a path. */
const wrong = (base: string) =>
  ["none.webp", "a%20b", "a%2Fb", "%C3%A9.webp", "x.png"].map(
    (name) => `${base}/${name}`,
  );

export const mediaFiles: Domain = {
  name: "media_files",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin } = ids;
    const id = me(world);

    for (const key of [
      `rmharks/${id}-1.webp`,
      `personas/avatars/${id}.webp`,
      `user-avatars/${id}.webp`,
      `user-banners/${id}.webp`,
      `vibe-thumbs/${id}.webp`,
      `build-covers/${id}-wide.webp`,
      `curated-builds/${id}.png`,
      `profile-stamps/${id}.webp`,
      `blog/${id}.mp4`,
      `albums/${id}/clip.mp4`,
      `albums/${id}/photo.jpg`,
      `studio-challenge/${id}.mp3`,
      `studio-challenge/${id}.exe`,
    ])
      await file(key, BYTES);
    await file(`blog/${id}-empty.bin`, "");
    await file(`albums/${id}/notes.txt`, BYTES.repeat(30), true);

    // Books: plain, gzipped, an EPUB, one under another key, one hidden, one without a file.
    let bookAge = 0;
    const book = (name: string, more: Record<string, unknown> = {}) => ({
      id: `${low(world)}-${name}`,
      slug: `${id}-${name}`,
      title: `Book ${name} ${id}`,
      pdfKey: `library/${low(world)}-${name}.pdf`,
      createdAt: new Date(Date.now() - (bookAge += 1) * 1000),
      sizeBytes: BYTES.length,
      ...more,
    });
    await insert(db, "library_document", [
      book("plain"),
      book("zipped"),
      book("epub", { format: "epub", pdfKey: "library/nowhere.pdf" }),
      book("drifted", { pdfKey: `library/${id}-elsewhere.bin` }),
      book("hidden", { hidden: true }),
      book("lost"),
    ]);
    const at = (name: string) => `library/${low(world)}-${name}`;
    await file(`${at("plain")}.pdf`, BYTES);
    await file(`${at("zipped")}.pdf`, gzipSync(BYTES.repeat(20)));
    await file(`${at("epub")}.epub`, BYTES);
    await file(`library/${id}-elsewhere.bin`, BYTES);
    await file(`${at("hidden")}.pdf`, BYTES);
    await file(`library/covers/${low(world)}-plain.jpg`, BYTES);
    await file(`library/covers/${low(world)}-hidden.jpg`, BYTES);

    // Voice notes of the member and somebody else; the admin is in neither's conversation.
    const chat = `v${low(world)}`;
    await insert(db, "chat", [
      {
        id: chat,
        kind: "dm",
        dmKey: [member, other].sort().join(":"),
      },
      { id: `${chat}x`, kind: "dm", dmKey: [other, admin].sort().join(":") },
    ]);
    // Should the two have had a conversation already, theirs is the one.
    const { rows } = await db.query(`select id from chat where "dmKey" = $1`, [
      [member, other].sort().join(":"),
    ]);
    const dm = (rows[0] as { id: string }).id;
    const voice = (name: string, more: Record<string, unknown> = {}) => ({
      id: `${chat}-${name}`,
      chatId: dm,
      senderId: member,
      content: "",
      audioUrl: `/api/messages/voice/${dm}_${name}-${low(world)}.webm`,
      ...more,
    });
    await insert(db, "chat_message", [
      voice("kept"),
      voice("gone", { deletedAt: "2026-01-01T00:00:00.000Z" }),
      voice("lost"),
    ]);
    for (const name of ["kept", "gone", "stray"])
      await file(`dm-voice/${dm}_${name}-${low(world)}.webm`, BYTES);

    // Card sounds: the member's, and a row of theirs that names another's object.
    for (const [name, user] of [
      ["mine.ogg", member],
      ["theirs.m4a", other],
    ] as const) {
      const sound = `${user}-${low(world)}-${name}`;
      await file(`card-sound/${sound}`, BYTES);
      await insert(db, "Media", [
        {
          id: `${chat}-${name}`,
          userId: user,
          key: `card-sound/${sound}`,
          url: `/api/study/card-sound/${sound}`,
          contentType: "audio/ogg",
          bytes: BYTES.length,
          status: "ATTACHED",
        },
      ]);
    }
    await insert(db, "Media", [
      {
        id: `${chat}-crooked`,
        userId: member,
        key: `card-sound/${other}-${low(world)}-theirs.m4a`,
        url: `/api/study/card-sound/${member}-crooked.ogg`,
        contentType: "audio/ogg",
        bytes: 1,
        status: "ATTACHED",
      },
    ]);

    // The member's banner with its source, the other's without.
    const secret = process.env.BETTER_AUTH_SECRET;
    for (const [user, name] of [
      [member, `${id}.webp`],
      [other, `${id}.webp`],
    ] as const)
      await db.query(
        `insert into user_profile (id, "userId", "bannerUrl", "updatedAt") values ($1, $1, $2, now())
         on conflict ("userId") do update set "bannerUrl" = excluded."bannerUrl"`,
        [user, `/api/profile/banner/${name}`],
      );
    if (secret)
      await file(
        `user-banner-sources/${createHmac("sha256", secret).update(`banner-source:${id}.webp`).digest("hex")}.webp`,
        "the source",
      );

    // HUDs: public, unlisted, private, and one a moderator removed.
    const sha1 = createHash("sha1").update(`${BYTES}${id}`).digest("hex");
    await file(`tf2-hud/${sha1}`, `${BYTES}${id}`, true);
    await insert(db, "tf2_hud_blob", [
      {
        sha1,
        size: Buffer.byteLength(`${BYTES}${id}`),
        encoding: "br",
        storageKey: `tf2-hud/${sha1}`,
      },
    ]);
    const huds = [
      ["public", "PUBLIC"],
      ["unlisted", "UNLISTED"],
      ["private", "PRIVATE"],
      ["removed", "PUBLIC"],
    ] as const;
    for (const [name, visibility] of huds) {
      const hud = `${low(world)}-${name}`;
      await insert(db, "tf2_hud", [
        {
          id: hud,
          ownerId: member,
          slug: `slug-${hud}`,
          title: name,
          baseCommit: "abc",
          visibility,
          moderatedAt: name === "removed" ? "2026-01-01T00:00:00.000Z" : null,
          updatedAt: "2026-01-01T00:00:00.000Z",
        },
      ]);
      await insert(
        db,
        "tf2_hud_version",
        [1, 2].map((number) => ({
          id: `${hud}-${number}`,
          hudId: hud,
          number,
          manifest: [
            { path: "resource/a.res", sha1 },
            ...(number === 1 ? [{ path: "resource/old.res", sha1 }] : []),
            { path: "resource/gone.res", deleted: true },
            { path: "resource/lost.res", sha1: "0".repeat(40) },
          ],
        })),
      );
      await insert(db, "tf2_hud_share", [
        { id: hud, hudId: hud, token: `share-${hud}` },
      ]);
    }

    // The games' files.
    for (const game of ["tf2", "hl2", "portal", "csgo"]) {
      const root = `${game}-game/maps/${low(world)}`;
      await file(`${root}/index.json`, `{"game":"${game}"}`.repeat(50), true);
      await file(`${root}/${"a".repeat(40)}.hulls.bin`, BYTES);
      await file(`${game}-game/ui/${low(world)}.svg`, "<svg/>");
      await file(`${root}/_state.json`, "{}");
    }
    const effect = hash(world, "effect");
    await file(`tf2-particles/effects/${effect}.json`, "[1]".repeat(300), true);
    await file(`tf2-particles/tex/${effect}.webp`, BYTES);
    if (!existsSync(join(STORE, "tf2-particles/manifest.json")))
      await file("tf2-particles/manifest.json", "{}");
    await file(`tf2-paintkits/kits/${low(world)}.json`, "{}".repeat(400), true);
    await file(`tf2-paintkits/tex/${low(world)}/a-b.webp`, BYTES);
    await file(`tf2-icons/${digits(world)}.webp`, BYTES);
    await file(`tf2-models/${digits(world)}_scout.glb`, BYTES.repeat(30), true);
    if (!existsSync(join(STORE, "tf2-models/class_scout.glb")))
      await file("tf2-models/class_scout.glb", BYTES);
    if (!existsSync(join(STORE, "tf2-models/anims.json")))
      await file("tf2-models/anims.json", `{"a":1}`, true);
    await file(`tf2-hud-base/${low(world)}/Hud Layout.res`, BYTES);
    await file(`tf2-hud-base/${low(world)}/scheme.res`, BYTES.repeat(30), true);
    return { mediaDm: dm };
  },
  cases: [
    {
      endpoint: "GET /api/albums/asset/$",
      paths: (world) => [
        `/api/albums/asset/${me(world)}/clip.mp4`,
        `/api/albums/asset/${me(world)}/photo.jpg`,
        `/api/albums/asset/${me(world)}/clip.mp4?w=100`,
        `/api/albums/asset/${me(world)}/notes.txt`,
        `/api/albums/asset/${me(world)}%2Fclip.mp4`,
        `/api/albums/asset/${me(world)}/none.mp4`,
        `/api/albums/asset/${me(world)}/none.jpg?w=100`,
        `/api/albums/asset/${me(world)}/none.jpg?w=&h=&q=&f=`,
        `/api/albums/asset/${me(world)}`,
        "/api/albums/asset/a%20b",
      ],
      headers: ranges,
      nodes: () => ["/api/albums/asset/a/%zz"],
    },
    ...(
      [
        ["builds/cover/$file", "builds/cover", "-wide.webp"],
        ["personas/avatar/$filename", "personas/avatar", ".webp"],
        ["profile/banner/$filename", "profile/banner", ".webp"],
        ["stamps/image/$filename", "stamps/image", ".webp"],
      ] as const
    ).map(([endpoint, path, ending]) => ({
      endpoint: `GET /api/${endpoint}`,
      paths: (world: World) => [
        `/api/${path}/${me(world)}${ending}`,
        ...wrong(`/api/${path}`),
        `/api/${path}/.webp`,
      ],
    })),
    {
      endpoint: "GET /api/profile/avatar/$filename",
      paths: (world) => [
        `/api/profile/avatar/${me(world)}.webp`,
        ...wrong("/api/profile/avatar"),
      ],
    },
    {
      endpoint: "GET /api/vibe/thumb/$slug",
      paths: (world) => [
        `/api/vibe/thumb/${me(world)}`,
        `/api/vibe/thumb/${me(world)}?v=1`,
        ...wrong("/api/vibe/thumb"),
      ],
    },
    {
      endpoint: "GET /api/feed/image/$filename",
      paths: (world) => [
        `/api/feed/image/${me(world)}-1.webp`,
        `/api/feed/image/${me(world)}-1.webp?w=&q=`,
        "/api/feed/image/none.webp?w=100",
        "/api/feed/image/none.webp?f=avif&q=3",
        ...wrong("/api/feed/image"),
      ],
    },
    {
      endpoint: "GET /api/blog/media/$filename",
      paths: (world) => [
        `/api/blog/media/${me(world)}.mp4`,
        `/api/blog/media/${me(world)}-empty.bin`,
        ...wrong("/api/blog/media"),
      ],
      headers: ranges,
    },
    {
      endpoint: "GET /api/admin/curated-builds/image/$filename",
      paths: (world) => {
        const base = "/api/admin/curated-builds/image";
        return [
          `${base}/${me(world)}.png`,
          // No picture after all: both fail.
          `${base}/${me(world)}.png?w=100`,
          `${base}/none.png?w=100`,
          ...wrong(base),
        ];
      },
    },
    {
      endpoint: "GET /api/studio/challenges/audio/$filename",
      paths: (world) => [
        `/api/studio/challenges/audio/${me(world)}.mp3`,
        `/api/studio/challenges/audio/${me(world)}.exe`,
        ...wrong("/api/studio/challenges/audio"),
      ],
    },
    {
      endpoint: "GET /api/library/cover/$id",
      paths: (world) => [
        ...["plain", "hidden", "none", "none?w=100", "none?f=png"].map(
          (name) => `/api/library/cover/${low(world)}-${name}`,
        ),
        "/api/library/cover/a.b",
      ],
    },
    {
      endpoint: "GET /api/library/file/$id",
      // The first is one that no limit counts.
      paths: (world) => [
        "/api/library/file/a.b",
        ...["plain", "zipped", "epub", "drifted", "hidden", "lost", "none"].map(
          (name) => `/api/library/file/${low(world)}-${name}`,
        ),
      ],
      headers: ranges,
    },
    {
      endpoint: "GET /api/messages/voice/$filename",
      paths: (world) => [
        ...["kept", "gone", "lost", "stray"].map(
          (name) =>
            `/api/messages/voice/${world.seeded.mediaDm}_${name}-${low(world)}.webm`,
        ),
        `/api/messages/voice/v${low(world)}x_kept-1.webm`,
        "/api/messages/voice/none_1.webm",
        "/api/messages/voice/none_1.exe",
        "/api/messages/voice/none",
      ],
      headers: ranges,
    },
    {
      endpoint: "GET /api/study/card-sound/$file",
      paths: (world) => [
        `/api/study/card-sound/${me(world)}-${low(world)}-mine.ogg`,
        `/api/study/card-sound/${world.ids.other}-${low(world)}-theirs.m4a`,
        `/api/study/card-sound/${me(world)}-crooked.ogg`,
        `/api/study/card-sound/${me(world)}-none.ogg`,
        `/api/study/card-sound/${me(world)}-..ogg`,
        "/api/study/card-sound/a%20b",
      ],
    },
    {
      endpoint: "GET /api/profile/banner-source",
      paths: ["/api/profile/banner-source"],
    },
    {
      endpoint: "GET /api/tf2-hud/huds/$id/file",
      paths: (world) => {
        const of = (hud: string, query: string) =>
          `/api/tf2-hud/huds/${hud}/file?${query}`;
        const plain = `${low(world)}-public`;
        return [
          ...["public", "unlisted", "private", "removed"].flatMap((name) => [
            of(`${low(world)}-${name}`, "path=resource/a.res"),
            of(`slug-${low(world)}-${name}`, "path=resource/a.res&v=1"),
          ]),
          ...[
            "path=resource/old.res",
            "path=resource/old.res&v=1",
            "path=resource/gone.res",
            "path=resource/lost.res",
            "path=none",
            "path=resource/a.res&v=9",
            "path=resource/a.res&v=0",
            "path=resource/a.res&v=1.5",
            "path=resource/a.res&v=",
            "path=resource/a.res&v=99999999999",
            `path=${"a".repeat(241)}`,
            "path=",
            "",
          ].map((query) => of(plain, query)),
          of("none", "path=resource/a.res"),
        ];
      },
    },
    {
      endpoint: "GET /api/tf2-hud/share/$token/file",
      paths: (world) => [
        ...["public", "private", "removed"].map(
          (name) =>
            `/api/tf2-hud/share/share-${low(world)}-${name}/file?path=resource/a.res`,
        ),
        "/api/tf2-hud/share/none/file?path=resource/a.res",
        `/api/tf2-hud/share/share-${low(world)}-public/file`,
      ],
    },
    ...["tf2", "hl2", "portal", "csgo"].map((game) => ({
      endpoint: `GET /api/${game}-game/assets/$`,
      paths: (world: World) =>
        [
          `maps/${low(world)}/index.json`,
          `maps/${low(world)}/${"a".repeat(40)}.hulls.bin`,
          `ui/${low(world)}.svg`,
          `maps/${low(world)}/_state.json`,
          `maps/${low(world)}/none.json`,
          "maps/a.exe",
          "other/a.json",
          "maps",
        ].map((path) => `/api/${game}-game/assets/${path}`),
      headers: encodings,
    })),
    {
      endpoint: "GET /api/tf2-loadout/paintkits/$",
      paths: (world) =>
        [
          `kits/${low(world)}.json`,
          `tex/${low(world)}/a-b.webp`,
          "kits/none.json",
          "tex/a.png",
        ].map((path) => `/api/tf2-loadout/paintkits/${path}`),
      headers: encodings,
    },
    {
      endpoint: "GET /api/tf2-loadout/particles/$",
      paths: (world) =>
        [
          `effects/${hash(world, "effect")}.json`,
          `tex/${hash(world, "effect")}.webp`,
          "manifest.json",
          `effects/${"0".repeat(64)}.json`,
          "effects/short.json",
        ].map((path) => `/api/tf2-loadout/particles/${path}`),
      headers: encodings,
    },
    {
      endpoint: "GET /api/tf2-loadout/icons/$id",
      paths: (world) =>
        [
          digits(world),
          `${digits(world)}.webp`,
          "9999999",
          "12345678",
          "x",
        ].map((id) => `/api/tf2-loadout/icons/${id}`),
    },
    {
      endpoint: "GET /api/tf2-loadout/models/$id",
      paths: (world) =>
        [
          `${digits(world)}_scout`,
          `${digits(world)}_scout.glb`,
          "class_scout",
          "anims.json",
          "9999999",
          "class_X",
        ].map((id) => `/api/tf2-loadout/models/${id}`),
      headers: () => [
        ...encodings(),
        { "if-none-match": "*" },
        { "if-none-match": '"x"' },
        // The tag of the plain copy of the class body.
        {
          "if-none-match": `W/"${createHash("sha1").update(BYTES).digest("base64url").slice(0, 22)}"`,
        },
      ],
    },
    {
      endpoint: "GET /api/tf2-hud/base/$",
      paths: (world) =>
        [
          `${low(world)}/scheme.res`,
          `${low(world)}/scheme.res?v=0123456789ab`,
          `${low(world)}/scheme.res?v=xyz`,
          `${low(world)}/none.res`,
          "a.exe",
        ].map((path) => `/api/tf2-hud/base/${path}`),
      headers: encodings,
      // Written with `%`, which Node's router reads in a way of its own.
      nodes: (world) => [`/api/tf2-hud/base/${low(world)}/Hud%20Layout.res`],
    },
  ],
};
