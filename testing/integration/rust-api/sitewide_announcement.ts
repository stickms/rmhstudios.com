import type { Domain } from "./cases";
import { ago, put } from "./put";

export const sitewideAnnouncement: Domain = {
  name: "sitewide_announcement",
  async seed(world) {
    const post = (id: string, more: Record<string, unknown>) => ({
      id,
      slug: id,
      title: "A",
      description: "A",
      content: "A",
      status: "published",
      announcement: true,
      publishedAt: ago(1),
      updatedAt: new Date(),
      ...more,
    });
    await put(world, "blog_post", [
      post("sw-live", {}),
      post("sw-quiet", { announcement: false }),
      post("sw-draft", { status: "draft" }),
      post("sw-later", { publishedAt: ago(-9) }),
      post("sw-room", { newsroomOnly: true }),
    ]);
    return {};
  },
  cases: [
    {
      endpoint: "POST /api/sitewide-announcement/seen",
      paths: ["/api/sitewide-announcement/seen"],
      bodies: [
        ...[
          "sw-live",
          "sw-quiet",
          "sw-draft",
          "sw-later",
          "sw-room",
          "none",
          "",
          "x".repeat(65),
        ].map((id) => ({ id })),
        {},
      ],
      async before({ db }) {
        await db.query(
          `delete from blog_announcement_seen where "postId" like 'sw-%'`,
        );
      },
      rows: () => [
        {
          text: `select "userId", "postId", "seenAt" from blog_announcement_seen where "postId" like 'sw-%' order by 1, 2`,
        },
      ],
    },
  ],
};
