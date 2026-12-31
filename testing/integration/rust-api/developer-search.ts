/** The developer API's search of posts and people. The members and posts are those of developer-content.ts. */
import type { Case } from "./cases";
import { keyOf, read } from "./developer-read";

const cursor = (value: unknown) =>
  Buffer.from(JSON.stringify(value)).toString("base64url");

export function searchCases(): Case[] {
  // Every kind of key is turned away by the wrapper alike, so the queries are asked with one.
  const q = (path: string, ...queries: string[]): Case => ({
    ...read(path),
    paths: queries.map((query) => `${path}?${query}`),
    readers: ["member"],
    headers: (world) => [{ authorization: `Bearer ${keyOf(world, "full")}` }],
  });
  return [
    read("/api/v1/search/posts"),
    read("/api/v1/search/people"),
    // A ranked page's end holds a score that falls with the clock.
    {
      ...q(
        "/api/v1/search/posts",
        "q=post",
        "q=quoted&limit=1",
        "q=post%20has:media",
        "q=has:media&limit=3",
        "q=from:@nobody",
        "q=before:2026-01-05&limit=1",
        "q=after:2026-01-05%20before:2026-01-07&limit=1",
        "q=in:nothing",
        "q=zzzzqqq",
        "q=%20",
        "q=post&limit=0",
        "q=post&limit=x",
        "q=post&limit=51",
        `q=${"x".repeat(201)}`,
        "q=post&cursor=x",
        `q=post&cursor=${cursor({ t: "2026-01-05T00:00:00.000Z", id: "a" })}`,
        `q=has:media&limit=1&cursor=${cursor({ t: "2026-01-05T00:00:00.000Z", id: "a" })}`,
        `q=post&cursor=${cursor({ s: 0.9, id: "a" })}`,
        "q=a&q=post",
      ),
      unstable: ["request_id", "nextCursor"],
    },
    q(
      "/api/v1/search/people",
      "q=Shown",
      "q=A%20friend",
      "q=rust-member",
      "q=private&limit=1",
      "q=blocker",
      "q=banned",
      "q=leaving",
      "q=from:x",
      "q=zzzzqqq",
      "q=",
      "q=x&limit=26",
      `q=${"x".repeat(101)}`,
    ),
  ];
}
