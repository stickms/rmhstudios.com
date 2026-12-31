/**
 * The addresses RMH Box's one page answers, each with the head its React route has (`app/routes/rmhbox*`,
 * `app/routes/controller.$code.tsx`). RMH Box is not under `features/`, so what a manifest says is said here.
 * Read by `scripts/web-rs/play.ts`.
 */
import { buildCanonical, buildMeta, noindexHead } from "@/lib/seo";
import { gameRouteHead } from "@/lib/seo-catalog";
import { PROTOCOL_VERSION } from "@/lib/shared/realtime/protocol";

/** The `/rmhbox` layout's head, which its children add to. */
const shell = gameRouteHead("rmhbox");

export default {
  path: "/rmhbox",
  namespaces: [
    "c-rmhbox",
    "r-rmhbox",
    "rmhbox-stats",
    "rmhbox-presets",
    "f-party",
    "c-ui",
    // The emoji picker's words.
    "feed",
    // Games with words of their own.
    "sequence-sam",
    "human-keyboard",
    "ranking-file",
    "identity-crisis",
  ],
  // `lib/rmhbox/socket.ts`: the party games have a hub of their own. With no address set it is the page's origin.
  hub: {
    url: process.env.VITE_RMHBOX_SOCKET_URL ?? "",
    protocol: PROTOCOL_VERSION,
  },
  // The layout's `beforeLoad` sends a signed-out reader to sign in.
  signIn: "/rmhbox",
  head: [shell],
  pages: [
    {
      at: "/rmhbox/minigames",
      head: [
        shell,
        {
          meta: buildMeta({
            title: "RMH Box minigames | RMH Studios",
            description:
              "Every RMH Box minigame, with leaderboards and match history for each.",
            path: "/rmhbox/minigames",
          }),
          links: [buildCanonical("/rmhbox/minigames")],
        },
      ],
    },
    {
      at: "/rmhbox/minigames/*/history",
      head: [shell, noindexHead("Minigame History")],
    },
    { at: "/rmhbox/players/*", head: [shell, noindexHead("RMH Box player")] },
    { at: "/rmhbox/*", head: [shell, noindexHead("RMH Box Lobby")] },
    {
      // A phone as a game's controller: open to whoever scans the code, on the site's hub.
      at: "/controller/*",
      open: true,
      siteHub: true,
      head: [
        {
          meta: [
            ...buildMeta({
              title: "Phone Controller | RMH Studios",
              description: "Use your phone as a game controller.",
              path: "/controller",
            }),
            { name: "robots", content: "noindex" },
            {
              name: "viewport",
              content:
                "width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no",
            },
          ],
        },
      ],
    },
  ],
};
