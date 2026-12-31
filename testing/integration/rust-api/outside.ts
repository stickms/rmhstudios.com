/**
 * Endpoints that ask somebody else (`endpoints/outside.rs`). Every case here is answered without leaving the machine:
 * a refusal, a private address, bad input, or a row that stands in for the page. What a real service would say is in
 * the Rust tests, with a fake in its place.
 */
import { createHash } from "node:crypto";
import type { Domain } from "./cases";
import { put } from "./put";

const asked = (path: string, urls: string[], rest = "") =>
  urls.map((url) => `${path}?url=${encodeURIComponent(url)}${rest}`);

/** Addresses that nobody's URL may reach, and what is no web address. */
const PRIVATE = [
  "https://127.0.0.1/a.png",
  "https://2130706433/",
  "https://10.0.0.1/a.png",
  "https://169.254.169.254/latest/meta-data/",
  "https://[::1]/",
  "https://[::ffff:127.0.0.1]/",
  "https://localhost/a.png",
  "https://user:pass@127.0.0.1/",
  "ftp://127.0.0.1/a",
  "file:///etc/passwd",
  "javascript:alert(1)",
  "not a url",
];
const long = `https://127.0.0.1/${"x".repeat(2040)}`;

export const outside: Domain = {
  name: "outside",
  async seed(world) {
    const { member } = world.ids;
    // Links whose card comes from the table and asks nobody: one with a site's name, one without.
    const dead = `https://127.0.0.1/dead/${member}`;
    const rows = [
      { url: `${dead}?a=1&b=2`, siteName: 'Gone "Site"', status: "archived" },
      { url: `${dead}/bare`, siteName: null, status: "archived" },
      { url: `${dead}/alive`, siteName: null, status: "ok" },
    ].map((row) => ({
      ...row,
      urlKey: createHash("sha256").update(row.url).digest("hex"),
      title: "Was <here> 👍",
      description: null,
      archiveUrl: "https://web.archive.org/web/20250101000000/x",
      archiveTimestamp: "20250101000000",
      nextCheckAt: new Date(Date.now() + 86_400_000),
    }));
    await put(world, "link_check", rows);
    return { dead };
  },
  cases: [
    {
      endpoint: "GET /api/unfurl",
      paths: [
        "/api/unfurl",
        "/api/unfurl?url=",
        ...asked("/api/unfurl", [long, ...PRIVATE]),
        `/api/unfurl?url=x&url=${encodeURIComponent("http://127.0.0.1/")}`,
      ],
      readers: ["nobody", "member"],
    },
    {
      endpoint: "GET /api/oembed",
      paths: ({ seeded }) => [
        // The same link spelled another way, with what a campaign adds.
        ...asked(
          "/api/oembed",
          [
            `${seeded.dead}?b=2&utm_source=x&a=1#top`,
            `${seeded.dead}/bare`,
            `${seeded.dead}/alive`,
          ],
          "&type=og",
        ),
        "/api/oembed",
        "/api/oembed?url=",
        "/api/oembed?type=og",
        ...asked("/api/oembed", [long, "not a url", "/relative"]),
        ...asked(
          "/api/oembed",
          [...PRIVATE, "http://example.com/"],
          "&type=og",
        ),
        ...asked("/api/oembed", [
          "http://tenor.com/view/x",
          "https://evil.example/tenor.com",
          "https://tenor.com.evil.example/",
          "https://eviltenor.com/",
          "https://127.0.0.1/",
        ]),
        ...asked("/api/oembed", ["https://127.0.0.1/"], "&type="),
        ...asked("/api/oembed", ["https://127.0.0.1/"], "&type=other"),
      ],
      readers: ["nobody", "member"],
    },
    {
      endpoint: "GET /api/image-proxy",
      paths: [
        "/api/image-proxy",
        "/api/image-proxy?url=",
        "/api/image-proxy?w=64",
        ...asked("/api/image-proxy", [...PRIVATE, "http://example.com/a.png"]),
        ...asked(
          "/api/image-proxy",
          ["https://127.0.0.1/a.png"],
          "&w=65&h=0&q=x&f=jpg",
        ),
      ],
      readers: ["nobody", "member"],
    },
    {
      // Any word would be asked of Spotify, so only none.
      endpoint: "GET /api/spotify/search",
      paths: [
        "/api/spotify/search",
        "/api/spotify/search?q=",
        "/api/spotify/search?q=%20%C2%A0%09",
        "/api/spotify/search?q=&q=x",
      ],
    },
    {
      // A code that is one would be asked of Discord.
      endpoint: "POST /api/discord/token",
      paths: ["/api/discord/token"],
      bodies: [
        {},
        { code: "" },
        { code: 1 },
        { code: null },
        { code: ["a"] },
        { Code: "a" },
        "[]",
        "null",
        "not json",
      ],
    },
  ],
};
