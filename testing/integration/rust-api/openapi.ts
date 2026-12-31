import type { Domain } from "./cases";

export const openapi: Domain = {
  name: "openapi",
  cases: [
    {
      endpoint: "GET /api/v1/openapi.json",
      paths: ["/api/v1/openapi.json", "/api/v1/openapi.json?x=1"],
    },
  ],
};
