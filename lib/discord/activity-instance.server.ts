/**
 * Where a Discord Activity instance runs and who is in it, as Discord itself says, for an HTTP route.
 *
 * The Lights Out embed endpoint makes the Activity's bot post into a channel. That channel must be the one the
 * caller's Activity instance is running in, never a client-supplied id, or any player could make the bot post
 * into any channel of any guild it is in. `GET /applications/{app}/activity-instances/{instance}` with the
 * Activity application's BOT token returns `{ location: { channel_id, guild_id? }, users: string[] }`; the caller
 * (a Discord id verified from their token) must be one of `users`.
 *
 * Same shape as the games hub's check (`server/socket-server/discord-instance.ts`): 5 s timeout, a looked-up
 * instance trusted 30 s, an unknown instance (404) remembered 60 s, concurrent lookups of one instance share one
 * call, each Discord user gets a small per-minute budget of lookups, and a transient failure (network, 5xx, 429,
 * our own bot token refused) is never remembered.
 */

import { lruL1 } from '@/lib/cached.server';
import { rateLimit } from '@/lib/rate-limit';
import { createSingleFlight } from '@/lib/single-flight';

const DISCORD_API = 'https://discord.com/api/v10';
const TIMEOUT_MS = 5_000;
/** A looked-up instance (location and member list) is trusted this long. */
const MEMBERS_TTL_MS = 30_000;
/** An instance Discord does not know is not asked about again for this long. */
const UNKNOWN_TTL_MS = 60_000;
/** A user missing from a cached list may have just joined: re-ask, but not more often than this. */
const REFRESH_AFTER_MS = 5_000;
/** Instance lookups (one outbound Discord call each) per Discord user per minute. */
const LOOKUPS_PER_USER = 20;
const LOOKUP_WINDOW_MS = 60_000;
/** Discord instance ids are short ASCII (`i-<snowflake>-gc-<snowflake>-<snowflake>`). */
const INSTANCE_ID = /^[\w-]{1,128}$/;

export interface ActivityLocation {
  channelId: string;
  /** Null for an instance in a DM or group DM. */
  guildId: string | null;
}

export type ActivityLocationResult =
  /** The caller is in the instance; this is where it runs. */
  | {
      kind: 'ok';
      location: ActivityLocation;
    }
  /** No Activity application id or bot token configured: nothing can be checked (and the bot cannot post). */
  | {
      kind: 'unconfigured';
    }
  /** No or malformed instance id, an unknown instance, the caller is not in it, or over the lookup budget. */
  | {
      kind: 'refused';
    }
  /** Discord could not answer (network, timeout, 5xx, 429, or our bot token was refused). */
  | {
      kind: 'unavailable';
    };

interface Instance {
  users: string[];
  location: ActivityLocation;
  at: number;
}

type Lookup =
  | {
      kind: 'found';
      instance: Instance;
    }
  | {
      kind: 'unknown';
    }
  | {
      kind: 'transient';
    };

// In-process on purpose: Discord's answer about a live Activity instance, trusted 30 s at most; a miss only costs
// one more call, and it must never be served from Redis to another process after the instance changed.
const instances = lruL1('discord-activity-instance', {
  maxEntries: 1000,
});
// In-process on purpose: a short "Discord does not know this instance" memo, so made-up ids cost one call each.
const unknownInstances = lruL1('discord-activity-instance-unknown', {
  maxEntries: 1000,
});
const flight = createSingleFlight<Lookup>();

function botCredentials(): { appId: string; botToken: string } | null {
  const appId = process.env.DISCORD_ACTIVITY_CLIENT_ID ?? '';
  // The same token the embed route posts with (`discordApi` in app/routes/api/discord/embed.ts).
  const botToken = process.env.DISCORD_ACTIVITY_BOT_TOKEN ?? process.env.DISCORD_BOT_TOKEN ?? '';
  return appId && botToken ? { appId, botToken } : null;
}

async function lookup(appId: string, botToken: string, instanceId: string): Promise<Lookup> {
  try {
    const res = await fetch(
      `${DISCORD_API}/applications/${encodeURIComponent(appId)}/activity-instances/${encodeURIComponent(instanceId)}`,
      {
        headers: {
          Authorization: `Bot ${botToken}`,
        },
        signal: AbortSignal.timeout(TIMEOUT_MS),
      },
    );
    if (res.status === 404)
      return {
        kind: 'unknown',
      };
    if (res.status === 429 || res.status >= 500 || res.status === 401 || res.status === 403) {
      // 401/403 is OUR bot token or permissions being wrong: an operator problem, not the caller's.
      if (res.status === 401 || res.status === 403) {
        console.warn(`[discord-activity] instance lookup rejected our bot token (${res.status})`);
      }
      return {
        kind: 'transient',
      };
    }
    if (!res.ok)
      return {
        kind: 'unknown',
      };
    const body = (await res.json()) as {
      users?: unknown;
      location?: {
        channel_id?: unknown;
        guild_id?: unknown;
      };
    };
    const channelId = body?.location?.channel_id;
    const guildId = body?.location?.guild_id;
    if (!Array.isArray(body?.users) || typeof channelId !== 'string' || !channelId)
      return {
        kind: 'transient',
      };
    return {
      kind: 'found',
      instance: {
        users: body.users.filter((u): u is string => typeof u === 'string'),
        location: {
          channelId,
          guildId: typeof guildId === 'string' && guildId ? guildId : null,
        },
        at: Date.now(),
      },
    };
  } catch {
    return {
      kind: 'transient',
    };
  }
}

/**
 * Where the Activity instance `instanceId` runs, if the verified Discord user `discordId` is in it.
 * `instanceId` comes from the client (`discordSdk.instanceId`) and is only ever used to ask Discord.
 */
export async function resolveActivityLocation(discordId: string, instanceId: unknown): Promise<ActivityLocationResult> {
  const creds = botCredentials();
  if (!creds)
    return {
      kind: 'unconfigured',
    };
  if (typeof instanceId !== 'string' || !INSTANCE_ID.test(instanceId))
    return {
      kind: 'refused',
    };
  if (unknownInstances.get<true>(instanceId))
    return {
      kind: 'refused',
    };

  const cached = instances.get<Instance>(instanceId);
  if (cached?.users.includes(discordId))
    return {
      kind: 'ok',
      location: cached.location,
    };
  if (cached && Date.now() - cached.at < REFRESH_AFTER_MS)
    return {
      kind: 'refused',
    };

  const budget = rateLimit(discordId, {
    limit: LOOKUPS_PER_USER,
    windowMs: LOOKUP_WINDOW_MS,
    prefix: 'discord-activity-instance',
    applyMultiplier: false,
  });
  if (!budget.allowed)
    return {
      kind: 'refused',
    };

  const result = await flight(instanceId, () => lookup(creds.appId, creds.botToken, instanceId));
  if (result.kind === 'transient')
    return {
      kind: 'unavailable',
    };
  if (result.kind === 'unknown') {
    unknownInstances.set(instanceId, true, UNKNOWN_TTL_MS);
    return {
      kind: 'refused',
    };
  }
  instances.set(instanceId, result.instance, MEMBERS_TTL_MS);
  return result.instance.users.includes(discordId)
    ? {
        kind: 'ok',
        location: result.instance.location,
      }
    : {
        kind: 'refused',
      };
}

/** Test seam: forget every looked-up instance. */
export function clearActivityInstanceCache(): void {
  instances.clear();
  unknownInstances.clear();
}
