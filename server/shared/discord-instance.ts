/**
 * Is this Discord user actually in this Activity instance, and where does it run?
 *
 * Shared by the games hub's vibe room and RMHbox's voice-channel auto-join (which reads the instance's
 * `location` so the voice channel comes from Discord, never from the client).
 *
 * The vibe room is keyed by the Activity `instanceId`, which the client supplies. A socket that
 * authenticated through Discord (so its Discord user id is verified) may only join instances
 * Discord says it is in: `GET /applications/{application_id}/activity-instances/{instance_id}`
 * with the Activity application's BOT token returns `users: string[]` (Discord user ids).
 *
 * Without a bot token configured the check is skipped (dev keeps working; logged once at
 * creation). Lookups are bounded: 5 s timeout, positive results cached 30 s per instance, an
 * unknown instance (404) remembered 60 s, concurrent lookups of one instance share one call,
 * and each Discord user gets a small per-minute budget so a caller cannot make us spray Discord
 * with made-up instance ids. A transient failure (network, 5xx, 429) is never remembered.
 *
 * NOTE: server code imports `lib/` RELATIVELY — server/CLAUDE.md gotcha 7.
 */

import { createAuthCache } from './session-auth';
import { createRateLimiter } from './rate-limit';
import { createSingleFlight } from '../../lib/single-flight';

const DISCORD_API = 'https://discord.com/api/v10';
const TIMEOUT_MS = 5_000;
/** A looked-up member list is trusted this long. */
const MEMBERS_TTL_MS = 30_000;
/** An instance Discord does not know is not asked about again for this long. */
const UNKNOWN_TTL_MS = 60_000;
/** A user missing from a cached list may have just joined: re-ask, but not more often than this. */
const REFRESH_AFTER_MS = 5_000;

export type InstanceCheck =
  | 'skipped' // no bot token configured: not checked
  | 'member'
  | 'not_member' // the instance is unknown, or the user is not in it
  | 'unavailable' // Discord could not answer (network, 5xx, 429, or our bot token was refused)
  | 'over_budget'; // this Discord user asked about too many instances this minute

export interface InstanceVerifierDeps {
  appId: string;
  botToken: string;
  /** What the check guards, for the one boot log line when it is off. Defaults to the vibe room. */
  feature?: {
    event: string;
    message: string;
  };
  logger: {
    warn(entry: Record<string, unknown>): void;
  };
}

/** Where Discord says the instance runs: the voice channel (and guild, null in a DM call). */
export interface InstanceLocation {
  channelId: string;
  guildId: string | null;
}

interface Members {
  users: string[];
  location: InstanceLocation | null;
  at: number;
}

type Lookup =
  | {
      kind: 'users';
      users: string[];
      location: InstanceLocation | null;
    }
  | {
      kind: 'unknown';
    }
  | {
      kind: 'transient';
    };

export interface InstanceVerifier {
  readonly enabled: boolean;
  check(discordId: string, instanceId: string): Promise<InstanceCheck>;
  /**
   * The same membership check, plus where Discord says the instance runs. `location` is set only when the
   * answer is `member` and Discord named a channel: it is the server's own word for the voice channel, never
   * the client's.
   */
  locate(
    discordId: string,
    instanceId: string,
  ): Promise<{
    check: InstanceCheck;
    location: InstanceLocation | null;
  }>;
  /** Test seam. */
  reset(): void;
}

export function createInstanceVerifier(deps: InstanceVerifierDeps): InstanceVerifier {
  const enabled = Boolean(deps.appId && deps.botToken);
  if (!enabled) {
    deps.logger.warn(
      deps.feature ?? {
        event: 'vibe_room_instance_check_disabled',
        message:
          'DISCORD_ACTIVITY_CLIENT_ID or DISCORD_ACTIVITY_BOT_TOKEN is not set: Discord sockets may join any vibe room instance',
      },
    );
  }

  const members = createAuthCache<Members>();
  const unknown = createAuthCache<true>();
  const budget = createRateLimiter({
    'instance:lookup': {
      max: 20,
      windowMs: 60_000,
    },
  });
  const flight = createSingleFlight<Lookup>();

  async function lookup(instanceId: string): Promise<Lookup> {
    try {
      const res = await fetch(
        `${DISCORD_API}/applications/${encodeURIComponent(deps.appId)}/activity-instances/${encodeURIComponent(instanceId)}`,
        {
          headers: {
            Authorization: `Bot ${deps.botToken}`,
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
          deps.logger.warn({
            event: 'vibe_room_instance_lookup_rejected',
            status: res.status,
          });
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
        } | null;
      };
      if (!Array.isArray(body?.users))
        return {
          kind: 'transient',
        };
      const channelId = body.location?.channel_id;
      const guildId = body.location?.guild_id;
      return {
        kind: 'users',
        users: body.users.filter((u): u is string => typeof u === 'string'),
        location:
          typeof channelId === 'string' && channelId
            ? {
                channelId,
                guildId: typeof guildId === 'string' && guildId ? guildId : null,
              }
            : null,
      };
    } catch {
      return {
        kind: 'transient',
      };
    }
  }

  async function locate(
    discordId: string,
    instanceId: string,
  ): Promise<{
    check: InstanceCheck;
    location: InstanceLocation | null;
  }> {
    if (!enabled)
      return {
        check: 'skipped',
        location: null,
      };
    const none = (check: InstanceCheck) => ({
      check,
      location: null,
    });
    if (unknown.get(instanceId)) return none('not_member');

    const cached = members.get(instanceId);
    if (cached?.users.includes(discordId))
      return {
        check: 'member',
        location: cached.location,
      };
    if (cached && Date.now() - cached.at < REFRESH_AFTER_MS) return none('not_member');

    if (!budget.check(discordId, 'instance:lookup')) return none('over_budget');

    const result = await flight(instanceId, () => lookup(instanceId));
    if (result.kind === 'transient') return none('unavailable');
    if (result.kind === 'unknown') {
      unknown.set(instanceId, true, Date.now() + UNKNOWN_TTL_MS);
      return none('not_member');
    }
    members.set(
      instanceId,
      {
        users: result.users,
        location: result.location,
        at: Date.now(),
      },
      Date.now() + MEMBERS_TTL_MS,
    );
    return result.users.includes(discordId)
      ? {
          check: 'member',
          location: result.location,
        }
      : none('not_member');
  }

  return {
    enabled,
    async check(discordId, instanceId) {
      return (await locate(discordId, instanceId)).check;
    },
    locate,
    reset() {
      members.clear();
      unknown.clear();
      budget.reset();
    },
  };
}
