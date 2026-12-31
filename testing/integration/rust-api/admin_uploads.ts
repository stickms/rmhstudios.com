/**
 * The endpoints that take a file. A body here is a text, so the files are those whose first bytes are letters: a PDF,
 * an EPUB, an MP4 head, the audio containers. No picture that could be decoded is one, so of pictures the refusals are
 * compared.
 */
import type { Domain, World } from "./cases";
import { ago, put } from "./put";

type Part = string | { file: string; data: string };

const BOUNDARY = "rust-uploads";
const form = (parts: Record<string, Part>) =>
  Object.entries(parts)
    .map(([name, part]) =>
      typeof part === "string"
        ? `--${BOUNDARY}\r\nContent-Disposition: form-data; name="${name}"\r\n\r\n${part}\r\n`
        : `--${BOUNDARY}\r\nContent-Disposition: form-data; name="${name}"; filename="${part.file}"\r\n\r\n${part.data}\r\n`,
    )
    .join("") + `--${BOUNDARY}--\r\n`;
const headers = () => [
  { "content-type": `multipart/form-data; boundary=${BOUNDARY}` },
  { "content-type": "application/x-www-form-urlencoded" },
];
const file = (data: string, name = "f") => ({ file: name, data });

/** What no picture is, one that is empty, a field where a file belongs, and no field at all. */
const notPictures = (field: string) => [
  form({ [field]: file("not a picture") }),
  form({ [field]: file("") }),
  form({ [field]: "text" }),
  form({ other: file("x") }),
  "--broken",
];

const sounds = [
  "RIFF0000WAVEfmt ",
  "ID3 tag and more",
  "OggS and more bytes",
  "0000ftypM4A and more",
  "no sound at all",
  "OggS",
].map((data) => form({ audio: file(data) }));

const audit = (action: string) => ({
  text: `select "adminId", action, "targetType", detail from admin_audit_log where action = $1 order by detail`,
  values: [action],
});

const books = async ({ db }: World) => {
  await db.query(
    `delete from library_document where title like 'Rust upload%'`,
  );
  await db.query(`delete from admin_audit_log where action = 'library.upload'`);
};

const PDF = "%PDF-1.7\nhello\n";
const EPUB = "PK\u0003\u0004 mimetype application/epub+zip";

export const adminUploads: Domain = {
  name: "admin_uploads",
  async seed(world) {
    const { member, other } = world.ids;
    const build = (name: string, userId: string, visibility: string) => ({
      id: `${member}-up-${name}`,
      userId,
      slug: `${member}-upslug-${name}`,
      title: name,
      description: "d",
      visibility,
      createdAt: ago(3),
      updatedAt: ago(3),
    });
    await put(world, "user_build", [
      build("own", member, "PRIVATE"),
      build("public", other, "PUBLIC"),
      build("private", other, "PRIVATE"),
    ]);
    return {};
  },
  cases: [
    {
      endpoint: "POST /api/admin/curated-builds/image",
      paths: ["/api/admin/curated-builds/image"],
      headers,
      bodies: notPictures("image"),
      rows: () => [audit("curated-build.image-upload")],
    },
    {
      endpoint: "POST /api/admin/blog/media",
      paths: ["/api/admin/blog/media"],
      headers,
      bodies: [
        form({ file: file("0000ftypisom and more") }),
        form({ file: file("0000ftypqt   and more") }),
        ...notPictures("file"),
      ],
      // A new name each time.
      unstable: ["url"],
    },
    {
      endpoint: "POST /api/admin/studio-challenges/upload",
      paths: ["/api/admin/studio-challenges/upload"],
      headers,
      bodies: [...sounds, form({ audio: "text" }), "--broken"],
      // The uploader, the moment and a random number.
      unstable: ["key"],
    },
    {
      endpoint: "POST /api/studio/challenges/audio",
      paths: ["/api/studio/challenges/audio"],
      headers,
      bodies: [...sounds, form({ audio: file("") }), "--broken"],
      // The uploader, the moment and a random number.
      unstable: ["key", "url"],
    },
    {
      endpoint: "POST /api/library/upload",
      paths: ["/api/library/upload"],
      headers,
      before: books,
      bodies: [
        form({
          file: file(PDF),
          title: "  Rust upload: a PDF!  ",
          description: 'About "it"',
          pages: "12.9",
        }),
        form({ pdf: file(EPUB), title: "Rust upload epub", pages: "-1" }),
        form({ file: file(PDF), title: "Rust upload", cover: file("junk") }),
        form({ file: file("plain text"), title: "Rust upload" }),
        form({ file: file(PDF), title: "   " }),
        form({ file: file(PDF), title: "t".repeat(201) }),
        form({
          file: file(PDF),
          title: "Rust upload",
          description: "d".repeat(1001),
        }),
        form({ file: "text", pdf: file(PDF), title: "Rust upload" }),
        form({ title: "Rust upload" }),
        "--broken",
      ],
      // The new book's id is in it.
      unstable: ["url"],
      rows: () => [
        {
          text: `select slug, title, description, pages, format, "sizeBytes", "uploadedByUserId", official
            from library_document where title like 'Rust upload%' order by slug`,
        },
        audit("library.upload"),
      ],
    },
    {
      endpoint: "POST /api/emoji-packs/$slug/upload",
      paths: ["/api/emoji-packs/any/upload"],
      headers,
      bodies: [
        ...notPictures("image"),
        form({ image: file("x".repeat(256 * 1024 + 1)), kind: "sticker" }),
        "x".repeat(600 * 1024),
      ],
      rows: ({ ids }) => [
        {
          text: `select "userId", status::text from "Media" where "userId" = any($1) and "createdAt" > now() - interval '1 minute'`,
          values: [Object.values(ids)],
        },
      ],
    },
    {
      endpoint: "POST /api/user-builds/$id/images",
      paths: ({ ids }) => [
        `/api/user-builds/${ids.member}-up-own/images`,
        `/api/user-builds/${ids.member}-upslug-public/images`,
        `/api/user-builds/${ids.member}-up-private/images`,
        "/api/user-builds/nothing/images",
      ],
      headers,
      bodies: notPictures("image"),
    },
  ],
};
