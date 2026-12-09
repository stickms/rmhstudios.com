/**
 * Which Discord voice channel an RMHbox Activity socket is really in.
 *
 * Voice-channel auto-join seats everyone who opened the Activity from one voice channel in one lobby, so the
 * channel is a capability: whoever names it walks into that lobby. The handshake's `channelId` / `guildId`
 * come from the client and are never trusted for it. Instead the client names its Activity `instanceId`, and
 * Discord is asked (with the Activity application's bot token) whether this socket's VERIFIED Discord user is
 * in that instance and where the instance runs; the channel used is Discord's answer.
 *
 * Fails closed: no verified Discord id, no instance id, no bot token configured, the user not in the
 * instance, or Discord unreachable all mean "no voice channel", and the player joins by code as before.
 *
 * NOTE: server code imports `lib/` RELATIVELY — server/CLAUDE.md gotcha 7.
 */

import type { Socket } from 'socket.io';
import { createInstanceVerifier, type InstanceLocation, type InstanceVerifier } from '../shared/discord-instance';
import { config } from './config';
import { logger } from './logger';

/** What the handshake claimed, kept apart from anything verified. */
export interface DiscordVoiceClaim {
  instanceId: string | null;
}

let verifier: InstanceVerifier | null = null;

function instanceVerifier(): InstanceVerifier {
  verifier ??= createInstanceVerifier({
    appId: config.DISCORD_ACTIVITY_CLIENT_ID,
    botToken: config.DISCORD_ACTIVITY_BOT_TOKEN,
    logger,
    feature: {
      event: 'rmhbox_voice_auto_join_disabled',
      message:
        'DISCORD_ACTIVITY_CLIENT_ID or DISCORD_ACTIVITY_BOT_TOKEN is not set: voice-channel auto-join is off (players join by code)',
    },
  });
  return verifier;
}

/** Boot hook: builds the verifier now so a missing bot token is logged once at startup. */
export function initDiscordVoiceCheck(): void {
  instanceVerifier();
}

/** Test seam: replace (or clear) the instance verifier. */
export function setVoiceInstanceVerifierForTests(v: InstanceVerifier | null): void {
  verifier = v;
}

const INSTANCE_ID_RE = /^[A-Za-z0-9_-]{1,128}$/;

/** The claim from a handshake's `auth` (shape-checked only; nothing here is trusted). */
export function readVoiceClaim(auth: Record<string, unknown> | undefined | null): DiscordVoiceClaim {
  const instanceId = auth?.instanceId;
  return {
    instanceId: typeof instanceId === 'string' && INSTANCE_ID_RE.test(instanceId) ? instanceId : null,
  };
}

/** The voice channel Discord says this socket's Activity instance runs in, or null. */
export async function verifiedVoiceChannel(socket: Socket): Promise<InstanceLocation | null> {
  const discordId = socket.data?.discordId;
  const claim = socket.data?.discordVoiceClaim as DiscordVoiceClaim | undefined;
  if (typeof discordId !== 'string' || !discordId || !claim?.instanceId) return null;

  const v = instanceVerifier();
  if (!v.enabled) return null;

  const { check, location } = await v.locate(discordId, claim.instanceId);
  if (check !== 'member' || !location) {
    if (check === 'unavailable' || check === 'over_budget') {
      logger.warn({
        event: 'rmhbox_voice_channel_unverified',
        reason: check,
        userId: socket.data?.userId,
      });
    }
    return null;
  }
  return location;
}
