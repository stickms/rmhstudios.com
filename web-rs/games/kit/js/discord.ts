/**
 * The Discord embedded SDK for the games in Rust (`kit::discord` is its only caller): `lib/discord-sdk.ts`'s handshake
 * without React. `scripts/web-rs/play.ts` builds it, names it in the head of a Discord page ahead of the game, and puts
 * the Activity's client id and the hubs' hosts in `meta name="play-discord"`.
 *
 * It leaves `window.__rmhDiscord`: `start(hear)` and `command(name, json)`. What it hears it says as `hear(name, json)`.
 * The access token goes to the game in `ready` and nowhere else: not into a log, an address or storage.
 */
import { DiscordSDK, patchUrlMappings } from "@discord/embedded-app-sdk";
import {
  activityFor,
  keepDiscordParent,
  type Presence,
} from "@/lib/discord-common";

type Hear = (name: string, data: string) => void;

interface Participant {
  id: string;
  username: string;
  discriminator: string;
  avatar?: string | null;
  global_name?: string | null;
}

const user = (p: Participant) => ({
  id: p.id,
  username: p.username,
  discriminator: p.discriminator,
  avatar: p.avatar ?? null,
  global_name: p.global_name ?? null,
});

let sdk: DiscordSDK | null = null;
let started = false;

function said(): {
  clientId: string;
  mappings: { prefix: string; target: string }[];
} {
  const meta = document
    .querySelector('meta[name="play-discord"]')
    ?.getAttribute("content");
  return JSON.parse(meta ?? '{"clientId":"","mappings":[]}');
}

/** As `api(discordTokenApi, ...)`: same origin, so through the proxy, with the site's time limit. */
async function exchange(
  code: string,
): Promise<{ access_token: string; linkedUserId: string | null }> {
  try {
    const answer = await fetch("/api/discord/token", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ code }),
      signal: AbortSignal.timeout(15_000),
    });
    if (answer.ok) return await answer.json();
  } catch {
    // Said below.
  }
  throw new Error("Token exchange failed");
}

async function handshake(hear: Hear) {
  const { clientId, mappings } = said();
  if (!clientId) throw new Error("Missing VITE_DISCORD_ACTIVITY_CLIENT_ID");
  keepDiscordParent();
  const discord = new DiscordSDK(clientId);
  sdk = discord;
  await discord.ready();
  // Must match the URL mappings in Discord's developer portal.
  if (mappings.length > 0) patchUrlMappings(mappings);
  const { code } = await discord.commands.authorize({
    client_id: clientId,
    response_type: "code",
    state: "",
    prompt: "none",
    scope: ["identify"],
  });
  const { access_token, linkedUserId } = await exchange(code);
  const auth = await discord.commands.authenticate({ access_token });
  if (!auth?.user) throw new Error("Discord authentication failed");
  const me = user(auth.user as Participant);
  hear(
    "ready",
    JSON.stringify({
      user: me,
      access_token,
      channel_id: discord.channelId,
      guild_id: discord.guildId,
      instance_id: discord.instanceId,
      linked_user_id: linkedUserId ?? null,
      participants: [me],
    }),
  );

  // The real roster, then kept live. Left at `[me]` if it cannot be had.
  const roster = (list: Participant[]) => {
    if (list.length > 0) hear("participants", JSON.stringify(list.map(user)));
  };
  discord.commands
    .getActivityInstanceConnectedParticipants()
    .then((res) => roster(res.participants))
    .catch((err) =>
      console.warn(
        "[Discord] getActivityInstanceConnectedParticipants failed:",
        err,
      ),
    );
  const failed = (what: string) => (err: unknown) =>
    console.warn(`[Discord] ${what} failed:`, err);
  discord
    .subscribe("ACTIVITY_INSTANCE_PARTICIPANTS_UPDATE", (update) =>
      roster(update.participants),
    )
    .catch(failed("subscribe participants"));
  discord
    .subscribe("ACTIVITY_LAYOUT_MODE_UPDATE", ({ layout_mode }) =>
      hear("layout", String(layout_mode)),
    )
    .catch(failed("subscribe layout"));
}

function command(name: string, data: string) {
  if (!sdk) return;
  const warn = (err: unknown) => console.warn(`[Discord] ${name} failed:`, err);
  if (name === "setActivity") {
    sdk.commands
      .setActivity({ activity: activityFor(JSON.parse(data) as Presence) })
      .catch(warn);
  } else if (name === "openExternalLink") {
    sdk.commands
      .openExternalLink({ url: JSON.parse(data) as string })
      .catch(warn);
  } else if (name === "openInviteDialog") {
    sdk.commands.openInviteDialog().catch(warn);
  }
}

(window as unknown as { __rmhDiscord: unknown }).__rmhDiscord = {
  start(hear: Hear) {
    if (started) return;
    started = true;
    handshake(hear).catch((err) => {
      console.error("Discord SDK init failed:", err);
      hear("failed", err instanceof Error ? err.message : "Unknown error");
    });
  },
  command,
};
