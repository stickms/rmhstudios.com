import type { Domain } from "./cases";
import { put } from "./put";

export const preferences: Domain = {
  name: "preferences",
  async seed(world) {
    const { member, other, admin, banned } = world.ids;
    const updatedAt = new Date();
    await put(world, "keyboard_preference", [
      {
        userId: member,
        singleKeys: "alt",
        updatedAt,
        overrides: {
          "site.search": ["mod+k"],
          "site.go.home": ["x", "+"],
          "site.compose": ["mod+W"],
          "site.help": ["a", "b", "c"],
          "site.explore": ["👍"],
          "site.palette": "k",
          "feed.nav.like": [],
          "feed.nav.open": ["shift+enter", "mod++"],
          "feed.nav.save": ["ctrl"],
          "feed.nav.next": ["K", 5],
          "feed.nav.prev": ["K"],
          gone: ["a"],
          1: ["a"],
        },
      },
      { userId: other, singleKeys: "maybe", overrides: "[]", updatedAt },
      { userId: admin, singleKeys: "off", overrides: "null", updatedAt },
    ]);
    await put(world, "notification_preference", [
      {
        userId: member,
        likes: false,
        reposts: true,
        mentions: false,
        emailSecurity: false,
        emailProduct: true,
        quietStart: 1320,
        quietEnd: 0,
        tz: "Europe/Lisbon",
        matrix: {
          system: { email: false },
          social: { push: false, inapp: true, email: true },
          events: { inapp: false },
        },
      },
      {
        userId: other,
        follows: false,
        system: false,
        emailAnnouncements: false,
        emailDigest: true,
        matrix: { follows: { inapp: true } },
      },
      { userId: admin, matrix: { social: { inapp: false } } },
      { userId: banned, comments: false, matrix: "null" },
    ]);
    await put(world, "game_assist_preference", [
      { userId: member, holdToPress: true, speedFloorPerMille: 725, updatedAt },
      { userId: other, colorSafe: true, speedFloorPerMille: 100, updatedAt },
      {
        userId: admin,
        calmVisuals: true,
        noTimedInput: true,
        speedFloorPerMille: 5000,
        updatedAt,
      },
    ]);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/preferences/keyboard",
      paths: ["/api/preferences/keyboard"],
    },
    {
      endpoint: "GET /api/preferences/email",
      paths: ["/api/preferences/email"],
    },
    {
      endpoint: "GET /api/preferences/notifications",
      paths: ["/api/preferences/notifications"],
    },
    {
      endpoint: "GET /api/settings/game-assists",
      paths: ["/api/settings/game-assists"],
    },
  ],
};
