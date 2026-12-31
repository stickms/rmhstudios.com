import Redis from "ioredis";
import type { Domain } from "./cases";

/** Three members heard from: two this minute, one of them and a third the minute before. */
async function heard() {
  const redis = new Redis(process.env.REDIS_STATE_URL || process.env.REDIS_URL!);
  const minute = Math.floor(Date.now() / 60_000);
  await redis.sadd(`presence:min:${minute}`, "rust-a", "rust-b");
  await redis.sadd(`presence:min:${minute - 1}`, "rust-b", "rust-c");
  await redis.quit();
}

export const presence: Domain = {
  name: "presence",
  cases: [{ endpoint: "GET /api/presence/online-count", paths: ["/api/presence/online-count"], before: heard }],
};
