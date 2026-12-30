import type { Domain } from "./cases";
import { ago, put } from "./put";

export const releaseNotes: Domain = {
  name: "release_notes",
  async seed(world) {
    const day = ago(3);
    await put(
      world,
      "release_note",
      Array.from({ length: 53 }, (_, n) => ({
        id: `rn-${n}`,
        version: `1.${n}`,
        title: 'A "note" \u{1f600}',
        body: "Two\nlines",
        publishedAt: n === 0 ? null : n < 3 ? day : ago(4, n),
        createdAt: ago(5, n),
      })),
    );
    return {};
  },
  cases: [
    { endpoint: "GET /api/release-notes", paths: ["/api/release-notes"] },
  ],
};
