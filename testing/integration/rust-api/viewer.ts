import type { Domain } from "./cases";

export const viewer: Domain = {
  name: "viewer",
  async seed({ db, ids }) {
    await db.query(
      `insert into appearance_preference ("userId", style, "fontScale", "readableFont", "colorVision", "jellyMotion", "fontMain", "fontMono")
       values ($1, 'graphite', 1100, true, 'protanopia', 'still', 'inter', 'geist-mono'), ($2, 'gone', null, false, 'none', 'lively', 'neue-montreal', 'x')
       on conflict do nothing`,
      [ids.member, ids.other],
    );
    await db.query(
      `insert into layout_preference ("userId", sidebar, "toolPins", "updatedAt") values
       ($1, '{"pinned":["/tools"],"hidden":["/news","/"],"order":["/store","/x"],"segments":[{"id":"a","name":" Mine  é ","items":["/news","/tools"]},{"id":"a","items":["/news"]}]}', '["image","nothing","qr"]', now()),
       ($2, '[]', '{}', now()) on conflict do nothing`,
      [ids.member, ids.other],
    );
    await db.query(
      `insert into user_play_limits ("userId", "selfExcludedUntil", "updatedAt") values ($1, now() + interval '1 day', now()), ($2, now() - interval '1 day', now()) on conflict do nothing`,
      [ids.member, ids.other],
    );
    await db.query(
      `insert into "Subscription" (id, plan, "referenceId", status) values ($1, 'starter', $2, 'active'), ($3, 'pro', $2, 'canceled') on conflict do nothing`,
      [`sub-a-${ids.member}`, ids.member, `sub-b-${ids.member}`],
    );
    return {};
  },
  cases: [
    { endpoint: "GET /api/viewer", paths: ["/api/viewer", "/api/viewer?x=1"] },
  ],
};
