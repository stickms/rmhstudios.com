/**
 * What the Discord Activity's two editions share, with no React in it: `lib/discord-sdk.ts` and the script the Rust
 * games load (`web-rs/games/kit/js/discord.ts`).
 */

/** Where Discord runs its Activities from, as `@discord/embedded-app-sdk` lists them. */
const DISCORD_PARENTS = [
  "https://discord.com",
  "https://discordapp.com",
  "https://ptb.discord.com",
  "https://ptb.discordapp.com",
  "https://canary.discord.com",
  "https://canary.discordapp.com",
  "https://staging.discord.co",
  "https://pax.discord.com",
];
const PARENT_KEY = "rmh-discord-parent";

/**
 * The SDK posts to `document.referrer`'s origin, which is Discord only for the Activity's first document: after a move
 * inside the frame (the gateway handing a game to another page) it is our own, and Discord would hear nothing. So the
 * first document keeps Discord's origin for the tab, and a later one puts it back. Only an origin on Discord's own list
 * is ever put back, so the SDK is never made to post anywhere else. Call before `new DiscordSDK`.
 */
export function keepDiscordParent(): void {
  try {
    const from = document.referrer ? new URL(document.referrer).origin : "";
    if (DISCORD_PARENTS.includes(from)) {
      sessionStorage.setItem(PARENT_KEY, from);
      return;
    }
    const kept = sessionStorage.getItem(PARENT_KEY);
    if (
      from === window.location.origin &&
      kept &&
      DISCORD_PARENTS.includes(kept)
    ) {
      Object.defineProperty(document, "referrer", {
        configurable: true,
        get: () => `${kept}/`,
      });
    }
  } catch {
    // Storage may be refused in a frame. The first document works without it.
  }
}

/** The rich presence a game gives (`setActivityStatus`). */
export interface Presence {
  state: string;
  details?: string;
  partySize?: [current: number, max: number];
  imageUrl?: string;
  /** Alt text for `imageUrl`. */
  imageLabel?: string;
}

/** The `activity` of `setActivity`. A full HTTPS image address goes by Discord's `mp:external/` proxy form. */
export function activityFor({
  state,
  details,
  partySize,
  imageUrl,
  imageLabel,
}: Presence) {
  return {
    state,
    details,
    type: 0 as const,
    ...(partySize ? { party: { size: partySize } } : {}),
    ...(imageUrl
      ? {
          assets: {
            large_image: imageUrl.replace(/^https:\/\//, "mp:external/https/"),
            large_text: imageLabel ?? "RMH Studios",
          },
        }
      : {}),
  };
}
