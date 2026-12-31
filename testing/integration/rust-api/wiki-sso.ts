import type { Domain } from "./cases";

const state = "0123456789abcdef0123456789abcdef";

export const wikiSso: Domain = {
  name: "wiki-sso",
  cases: [
    {
      endpoint: "GET /api/wiki/sso",
      // The pass ends two minutes after the second it was made in: two calls across a second differ.
      paths: [
        `/api/wiki/sso?state=${state}`,
        `/api/wiki/sso?state=${state}&state=${"f".repeat(32)}`,
        "/api/wiki/sso",
        "/api/wiki/sso?state=",
        `/api/wiki/sso?state=${state.toUpperCase()}`,
        `/api/wiki/sso?state=${state}0`,
      ],
    },
  ],
};
