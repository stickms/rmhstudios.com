import type { Case, Domain } from "./cases";
import { ago, put } from "./put";

const subscriptions: Case["rows"] = () => [
  {
    text: `select "userId", endpoint, p256dh, auth, "userAgent" from push_subscription where endpoint like '%/pw-%' order by endpoint`,
  },
];
const at = (name: string) => `https://fcm.googleapis.com/pw-${name}`;
/** The member holds as many as one may, and the other one. */
const full: Case["before"] = async (world) => {
  await world.db.query(
    `delete from push_subscription where endpoint like '%/pw-%' or "userId" = $1`,
    [world.ids.member],
  );
  await put(world, "push_subscription", [
    ...Array.from({ length: 10 }, (_, n) => ({
      id: `pw-${n}`,
      userId: world.ids.member,
      endpoint: at(`${n}`),
      p256dh: "p",
      auth: "a",
      createdAt: ago(20 - n),
    })),
    {
      id: "pw-other",
      userId: world.ids.other,
      endpoint: at("other"),
      p256dh: "p",
      auth: "a",
    },
  ]);
};
const keys = { p256dh: "p2", auth: "a2" };

export const push: Domain = {
  name: "push",
  cases: [
    { endpoint: "GET /api/push/public-key", paths: ["/api/push/public-key"] },
    {
      endpoint: "POST /api/push/subscribe",
      paths: ["/api/push/subscribe"],
      headers: () => [{ "user-agent": `agent ${"é".repeat(300)}` }],
      bodies: [
        { endpoint: at("new"), keys },
        { endpoint: ` ${at("o\nther")} `, keys },
        { endpoint: at("0"), keys },
        { endpoint: "https://x.push.apple.com:443/pw-a", keys },
        { endpoint: "https://x.push.apple.com:444/pw-a", keys },
        { endpoint: "http://fcm.googleapis.com/pw-a", keys },
        { endpoint: "https://u@fcm.googleapis.com/pw-a", keys },
        { endpoint: "https://127.0.0.1/pw-a", keys },
        { endpoint: "https://fcm.googleapis.com.example.org/pw-a", keys },
        { endpoint: at("x".repeat(1024)), keys },
        { endpoint: "pw", keys },
        { endpoint: at("new"), keys: { p256dh: "", auth: "a" } },
        { endpoint: at("new") },
        {},
      ],
      before: full,
      rows: subscriptions,
    },
    {
      endpoint: "DELETE /api/push/subscribe",
      paths: ["/api/push/subscribe"],
      bodies: [
        { endpoint: at("1") },
        { endpoint: at("other") },
        { endpoint: "https://127.0.0.1/pw-a" },
        { endpoint: "x" },
        {},
      ],
      before: full,
      rows: subscriptions,
    },
  ],
};
