import type { Domain } from "./cases";
import { put } from "./put";

export const home: Domain = {
  name: "home",
  async seed(world) {
    const at = (name: string) => `${world.ids.member}-${name}`;
    await put(world, "site_era", [
      {
        id: at("b"),
        eraDate: "2026-01-02",
        title: "Two",
        body: "b",
        imageUrl: "/b.png",
      },
      { id: at("a"), eraDate: "2026-01-02", title: "One <b>", body: 'a "\n👍' },
      { id: at("c"), eraDate: "1999-12-31", title: "Old", body: "" },
      { id: at("d"), eraDate: "10000-01-01", title: "Far", body: "" },
    ]);
    return {};
  },
  cases: [
    { endpoint: "GET /api/museum", paths: ["/api/museum", "/api/museum?x=1"] },
  ],
};
