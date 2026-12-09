import { createFileRoute } from '@tanstack/react-router';
import { z } from 'zod';
import { defineHandler } from '@/lib/api/handler.server';
import { prisma } from '@/lib/prisma.server';
import { getDateSeed } from '@/lib/lights-out/seed';
import { getDailyShape, getShapeLabel } from '@/lib/lights-out/shapes';
import { stripTrailingSlash } from '@/lib/url';

/**
 * Discord embed posting endpoint.
 *
 * Handles these scenarios gracefully:
 *   - User app in DMs (no guildId) → track nothing, skip embeds
 *   - User app in a guild without the bot → track participation in DB, skip embeds
 *   - Activity in a guild with the bot → full tracking + embeds
 *   - Bot removed from guild → embed fails silently, DB tracking still works
 *   - No bot token configured → skip all Discord API calls, still track in DB
 */

// In-memory cache: channelId+dateKey → Discord message ID (for editing embeds)
const MAX_MSG_CACHE = 500;
const MSG_TTL_MS = 24 * 60 * 60 * 1000;
const messageCache = new Map<string, { messageId: string; updatedAt: number }>();

/** Every write to `messageCache` goes through here, so no path can grow it past MAX_MSG_CACHE. */
function rememberMessage(key: string, entry: { messageId: string; updatedAt: number }): void {
  if (!messageCache.has(key) && messageCache.size >= MAX_MSG_CACHE) {
    const oldest = messageCache.keys().next().value;
    if (oldest !== undefined) messageCache.delete(oldest);
  }
  messageCache.set(key, entry);
}

/** Discord snowflake ids (users, guilds, channels, messages). */
const SNOWFLAKE = /^\d{17,20}$/;
const DATE_KEY = /^\d{4}-\d{2}-\d{2}$/;
const ACTIONS = new Set(['started', 'completed', 'race_completed']);

/**
 * A snowflake from the request body. Stray quote characters are stripped (some SDK versions wrap the ids in them);
 * absent is `null`; anything that is still not a snowflake is `undefined`, which the caller refuses. These ids are
 * interpolated into Discord API paths sent with the bot token, so `../` or `?` in one would move the request to a
 * different endpoint.
 */
function snowflakeField(value: unknown): string | null | undefined {
  if (value === null || value === undefined || value === '') return null;
  if (typeof value !== 'string') return undefined;
  const id = value.replace(/"/g, '');
  return SNOWFLAKE.test(id) ? id : undefined;
}

/** A short display string from the client (a label or emoji), or null when it is not one. */
function shortText(value: unknown, max: number): string | null {
  return typeof value === 'string' && value.length > 0 ? value.slice(0, max) : null;
}

/**
 * Text from players (names, rating labels) rendered in an embed as plain text: control characters become spaces and
 * Discord markdown is backslash-escaped, so a name cannot add masked links, headings, mentions or auto-linked URLs.
 */
function escapeDiscordMarkdown(text: string): string {
  // eslint-disable-next-line no-control-regex
  return text.replace(/[\u0000-\u001f\u007f]/g, ' ').replace(/[\\*_~`|>[\]()#:<@-]/g, '\\$&');
}

/** Race results as the Activity reports them. Bounded, so an embed and its image URL stay small. */
const raceResultsSchema = z.object({
  roundNumber: z.number().int().min(0).max(100_000),
  raceMode: z.enum(['time', 'moves']),
  raceStartedAt: z
    .number()
    .int()
    .nonnegative()
    .nullish()
    .transform((v) => v ?? null),
  participants: z
    .array(
      z.object({
        username: z
          .string()
          .max(256)
          .transform((v) => v.trim().slice(0, 64) || 'Unknown'),
        userId: z.string().regex(SNOWFLAKE),
        // An avatar hash goes into a CDN URL: anything that is not one is dropped (the default avatar is drawn).
        avatar: z
          .string()
          .nullish()
          .transform((v) => (v && /^(a_)?[0-9a-f]{32}$/.test(v) ? v : null)),
        status: z.enum(['idle', 'solving', 'solved', 'dnf']),
        moves: z.number().int().min(0).max(1_000_000),
        finishedAt: z
          .number()
          .int()
          .nonnegative()
          .nullish()
          .transform((v) => v ?? null),
      }),
    )
    .max(25),
});

// Track channels where the bot is known to lack access (avoid repeated 403s)
const blockedChannels = new Set<string>();
const BLOCKED_TTL_MS = 30 * 60 * 1000; // retry after 30 min
const blockedTimers = new Map<string, ReturnType<typeof setTimeout>>();

const gcTimer = setInterval(
  () => {
    const now = Date.now();
    for (const [key, entry] of messageCache) {
      if (now - entry.updatedAt > MSG_TTL_MS) messageCache.delete(key);
    }
  },
  30 * 60 * 1000,
);
if (gcTimer && typeof gcTimer === 'object' && 'unref' in gcTimer) gcTimer.unref();

interface ParticipantRow {
  username: string;
  status: string;
  moves: number | null;
  ratingEmoji: string | null;
  ratingLabel: string | null;
}

// Verify a Discord access token → real Discord identity. Cached briefly to
// avoid hammering Discord's API on repeated embed pings within a session.
const tokenVerifyCache = new Map<string, { id: string; username: string | null; at: number }>();
const TOKEN_VERIFY_TTL_MS = 5 * 60 * 1000;

async function verifyDiscordIdentity(
  accessToken: string,
): Promise<{ id: string; username: string | null } | null> {
  const cached = tokenVerifyCache.get(accessToken);
  if (cached && Date.now() - cached.at < TOKEN_VERIFY_TTL_MS) {
    return { id: cached.id, username: cached.username };
  }
  try {
    const res = await fetch('https://discord.com/api/v10/users/@me', {
      headers: { Authorization: `Bearer ${accessToken}` },
      signal: AbortSignal.timeout(5000),
    });
    if (!res.ok) return null;
    const u = await res.json();
    if (!u?.id) return null;
    const identity = {
      id: u.id as string,
      username: (u.global_name ?? u.username ?? null) as string | null,
    };
    if (tokenVerifyCache.size > 1000) tokenVerifyCache.clear();
    tokenVerifyCache.set(accessToken, { ...identity, at: Date.now() });
    return identity;
  } catch {
    return null;
  }
}

const SITE_URL = stripTrailingSlash(
  process.env.SITE_URL ?? process.env.VITE_BETTER_AUTH_URL ?? 'https://rmhstudios.com',
);

function buildEmbed(dateKey: string, guildId: string, participants: ParticipantRow[]): object {
  const [y, m, d] = dateKey.split('-').map(Number);
  const date = new Date(y, m - 1, d);
  const seed = getDateSeed(date);
  const shape = getDailyShape(seed);
  const shapeLabel = getShapeLabel(shape);

  const playing = participants.filter((p) => p.status === 'playing');
  const completed = participants
    .filter((p) => p.status === 'completed')
    .sort((a, b) => (a.moves ?? 999) - (b.moves ?? 999));

  const lines: string[] = [];

  // Names, emoji and labels were supplied by players: escaped so they render as text, never as markdown.
  for (const p of completed) {
    const emoji = p.ratingEmoji ? escapeDiscordMarkdown(p.ratingEmoji) : '\u{1F4A1}';
    const label = p.ratingLabel ? ` (${escapeDiscordMarkdown(p.ratingLabel)})` : '';
    lines.push(
      `${emoji} **${escapeDiscordMarkdown(p.username)}** \u2014 ${p.moves} move${p.moves !== 1 ? 's' : ''}${label}`,
    );
  }

  if (playing.length > 0) {
    const names = playing.map((p) => escapeDiscordMarkdown(p.username)).join(', ');
    lines.push(`\u{1F3AE} ${names} ${playing.length === 1 ? 'is' : 'are'} playing...`);
  }

  // Cache-bust the image so Discord re-fetches on updates
  const imgUrl = `${SITE_URL}/api/discord/activity-image?type=leaderboard&guildId=${encodeURIComponent(guildId)}&dateKey=${encodeURIComponent(dateKey)}&_t=${Date.now()}`;

  return {
    embeds: [
      {
        title: `\u{1F526} Lights Out \u2014 ${dateKey}`,
        description: [`**${shapeLabel}**`, '', ...lines].join('\n'),
        color: 0xf59e0b,
        image: { url: imgUrl },
        footer: { text: 'Lights Out \u00b7 Daily Puzzle' },
        timestamp: new Date().toISOString(),
      },
    ],
  };
}

interface RaceParticipant {
  username: string;
  userId: string;
  avatar: string | null;
  status: string;
  moves: number;
  finishedAt: number | null;
}

function buildRaceEmbed(raceResults: {
  roundNumber: number;
  raceMode: string;
  raceStartedAt: number | null;
  participants: RaceParticipant[];
}): object {
  const { roundNumber, raceMode, participants } = raceResults;

  const sorted = [...participants]
    .filter((p) => p.status === 'solved')
    .sort((a, b) => {
      if (raceMode === 'moves') return a.moves - b.moves;
      return (a.finishedAt ?? Infinity) - (b.finishedAt ?? Infinity);
    });
  const dnf = participants.filter((p) => p.status === 'dnf');

  const medals = ['\u{1F947}', '\u{1F948}', '\u{1F949}'];
  const lines: string[] = [];

  for (let i = 0; i < sorted.length; i++) {
    const p = sorted[i];
    const medal = i < 3 ? medals[i] : `**#${i + 1}**`;
    lines.push(`${medal} **${escapeDiscordMarkdown(p.username)}** \u2014 ${p.moves} move${p.moves !== 1 ? 's' : ''}`);
  }

  for (const p of dnf) {
    lines.push(`\u{274C} **${escapeDiscordMarkdown(p.username)}** \u2014 DNF`);
  }

  const imgUrl = `${SITE_URL}/api/discord/activity-image?type=race&players=${encodeURIComponent(JSON.stringify(participants))}&phase=results&round=${encodeURIComponent(roundNumber)}&raceMode=${encodeURIComponent(raceMode)}&raceStartedAt=${encodeURIComponent(raceResults.raceStartedAt ?? 0)}&_t=${Date.now()}`;

  return {
    embeds: [
      {
        title: `\u{1F3C1} Race Results \u2014 Round ${roundNumber}`,
        description: [
          `**${raceMode === 'moves' ? 'Fewest Moves' : 'Timed Race'}** \u00b7 ${participants.length} racer${participants.length !== 1 ? 's' : ''}`,
          '',
          ...lines,
        ].join('\n'),
        color: 0xa855f7, // purple for race mode
        image: { url: imgUrl },
        footer: { text: 'Lights Out \u00b7 Race Mode' },
        timestamp: new Date().toISOString(),
      },
    ],
  };
}

/** The only Discord endpoints this route calls with the bot token: post to a channel, or edit one of its messages. */
const MESSAGES_PATH = /^\/channels\/\d{17,20}\/messages(?:\/\d{17,20})?$/;

/**
 * Call Discord API. Returns null on any failure (missing token, 403, 404, etc.)
 * Marks channels as blocked on 403 (Missing Access) to avoid spamming Discord.
 */
async function discordApi(path: string, method: string, body?: object): Promise<any> {
  // The request carries the bot's credentials, so refuse any path outside the messages endpoints, whatever a caller
  // built it from: a traversal in an id would otherwise reach other bot-authorised endpoints.
  if (!MESSAGES_PATH.test(path)) {
    console.warn(`[embed] Refusing Discord API call to unexpected path ${JSON.stringify(path.slice(0, 120))}`);
    return null;
  }
  const token = process.env.DISCORD_ACTIVITY_BOT_TOKEN ?? process.env.DISCORD_BOT_TOKEN;
  if (!token) {
    console.warn(
      '[embed] No bot token set (DISCORD_ACTIVITY_BOT_TOKEN or DISCORD_BOT_TOKEN) — skipping Discord API call',
    );
    return null;
  }

  try {
    const res = await fetch(`https://discord.com/api/v10${path}`, {
      method,
      headers: {
        Authorization: `Bot ${token}`,
        'Content-Type': 'application/json',
      },
      body: body ? JSON.stringify(body) : undefined,
      signal: AbortSignal.timeout(10_000),
    });

    if (!res.ok) {
      const status = res.status;
      const text = await res.text().catch(() => '');

      // 403 = bot not in guild or missing permissions
      // 404 = channel deleted
      // Don't log these as errors — they're expected when bot isn't installed everywhere
      if (status === 403 || status === 404) {
        console.warn(
          `Discord API ${method} ${path}: ${status} (bot lacks access) — ${text.slice(0, 200)}`,
        );
        // Extract channelId from path for blocking
        const channelMatch = path.match(/\/channels\/(\d+)/);
        if (channelMatch) {
          const chId = channelMatch[1];
          blockedChannels.add(chId);
          // Auto-unblock after TTL
          const existing = blockedTimers.get(chId);
          if (existing) clearTimeout(existing);
          blockedTimers.set(
            chId,
            setTimeout(() => {
              blockedChannels.delete(chId);
              blockedTimers.delete(chId);
            }, BLOCKED_TTL_MS),
          );
        }
        return null;
      }

      console.error(`Discord API ${method} ${path} failed:`, status, text);
      return null;
    }

    return res.json();
  } catch (e) {
    // Network errors — don't crash
    console.error(`Discord API ${method} ${path} network error:`, e);
    return null;
  }
}

// If the cached message is older than this, reply to it instead of editing
const EMBED_FRESHNESS_MS = 5 * 60 * 1000; // 5 minutes

/**
 * Post, edit, or reply to an embed in a channel.
 *
 * - If a cached message exists and is < 5 min old: EDIT it in place.
 * - If a cached message exists but is > 5 min old: REPLY to it (thread-style).
 * - Otherwise: POST a new standalone message.
 *
 * Silently skips if the channel is blocked (bot lacks access).
 */
async function postOrEditEmbed(
  channelId: string,
  guildId: string,
  dateKey: string,
  participants: ParticipantRow[],
) {
  if (blockedChannels.has(channelId)) {
    console.log(`[embed] Skipping channel ${channelId}: blocked (bot lacks access)`);
    return;
  }

  const cacheKey = `${channelId}:${dateKey}`;
  const cached = messageCache.get(cacheKey);
  const embed = buildEmbed(dateKey, guildId, participants);

  if (cached) {
    const age = Date.now() - cached.updatedAt;

    if (age < EMBED_FRESHNESS_MS) {
      // Message is fresh — edit it
      console.log(
        `[embed] Editing recent message ${cached.messageId} in channel ${channelId} (${Math.round(age / 1000)}s old)`,
      );
      const result = await discordApi(
        `/channels/${channelId}/messages/${cached.messageId}`,
        'PATCH',
        embed,
      );
      if (result) {
        cached.updatedAt = Date.now();
        return;
      }
      // PATCH failed — fall through to post new
      messageCache.delete(cacheKey);
      if (blockedChannels.has(channelId)) return;
    } else {
      // Message is stale — reply to it
      console.log(
        `[embed] Replying to stale message ${cached.messageId} in channel ${channelId} (${Math.round(age / 1000)}s old)`,
      );
      const replyBody = {
        ...embed,
        message_reference: { message_id: cached.messageId },
      };
      const msg = await discordApi(`/channels/${channelId}/messages`, 'POST', replyBody);
      if (msg?.id) {
        console.log(`[embed] Replied with message ${msg.id} to channel ${channelId}`);
        rememberMessage(cacheKey, { messageId: msg.id, updatedAt: Date.now() });
        return;
      }
      // Reply failed (original deleted?) — clear cache, fall through to fresh POST
      console.log(`[embed] Reply failed, posting fresh message instead`);
      messageCache.delete(cacheKey);
      if (blockedChannels.has(channelId)) return;
    }
  }

  console.log(
    `[embed] Posting new embed to channel ${channelId} (guild ${guildId}, ${participants.length} participants)`,
  );
  const msg = await discordApi(`/channels/${channelId}/messages`, 'POST', embed);
  if (msg?.id) {
    console.log(`[embed] Posted message ${msg.id} to channel ${channelId}`);
    rememberMessage(cacheKey, { messageId: msg.id, updatedAt: Date.now() });
  } else {
    console.log(`[embed] Failed to post to channel ${channelId} — discordApi returned null`);
  }
}

export const Route = createFileRoute('/api/discord/embed')({
  server: {
    handlers: {
      // GET — check completion or fetch guild leaderboard
      GET: async ({ request }) => {
        const url = new URL(request.url);
        const dateKey = url.searchParams.get('dateKey');
        const guildId = url.searchParams.get('guildId');
        const leaderboard = url.searchParams.get('leaderboard');
        const discordId = url.searchParams.get('discordId');

        if (!dateKey) {
          return Response.json({ error: 'Missing dateKey' }, { status: 400 });
        }

        // Leaderboard mode: return all participants for a guild+date
        if (leaderboard && guildId) {
          try {
            // Bounded: participant count scales with guild size, which is
            // outside this app's control, and a leaderboard only ever shows
            // a top slice. The ordering already puts the ranked entries
            // first, so the cap trims the tail nobody reads.
            const participants = await prisma.discordDailyParticipant.findMany({
              where: { guildId, dateKey },
              select: { username: true, status: true, moves: true, ratingEmoji: true },
              orderBy: [{ status: 'asc' }, { moves: 'asc' }],
              take: 100,
            });
            return Response.json({ participants });
          } catch (e) {
            console.error('Discord leaderboard GET error:', e);
            return Response.json({ participants: [] });
          }
        }

        // Completion check mode
        if (!discordId) {
          return Response.json({ error: 'Missing discordId' }, { status: 400 });
        }

        try {
          // Find completion across any guild (user may have completed in a different server)
          const participant = await prisma.discordDailyParticipant.findFirst({
            where: { discordId, dateKey, status: 'completed' },
            select: { moves: true, ratingEmoji: true, ratingLabel: true },
          });

          if (participant) {
            return Response.json({
              completed: true,
              moves: participant.moves,
              ratingEmoji: participant.ratingEmoji,
              ratingLabel: participant.ratingLabel,
            });
          }

          return Response.json({ completed: false });
        } catch (e) {
          console.error('Discord embed GET error:', e);
          return Response.json({ completed: false });
        }
      },

      POST: defineHandler(
        { auth: 'none', rateLimit: { limit: 30, windowMs: 60_000, prefix: 'discord-embed' } },
        async ({ request }) => {
          try {
            const body = await request.json();
            const { action, dateKey, user, accessToken } = body ?? {};
            // Snowflakes go into bot-token API paths: quotes stripped (some SDK versions
            // wrap them), and anything else that is not a snowflake is refused below.
            const channelId = snowflakeField(body?.channelId);
            const guildId = snowflakeField(body?.guildId);

            if (typeof action !== 'string' || !ACTIONS.has(action)) {
              return Response.json({ error: 'Unknown action' }, { status: 400 });
            }

            // Minimum required: dateKey and user ID (for any tracking)
            if (!dateKey || !user?.id) {
              console.log('[embed] Skipped: missing dateKey or user');
              return Response.json({ error: 'Missing dateKey or user' }, { status: 400 });
            }
            if (typeof dateKey !== 'string' || !DATE_KEY.test(dateKey)) {
              return Response.json({ error: 'Invalid dateKey' }, { status: 400 });
            }

            // Verify the caller's Discord identity from their access token
            // rather than trusting the client-supplied `user` object, which
            // could otherwise forge participation records for any account.
            // Every action is gated, race results included: they post with the
            // bot's credentials, so an anonymous caller must not reach them.
            if (!accessToken || typeof accessToken !== 'string') {
              return Response.json({ error: 'Missing access token' }, { status: 401 });
            }
            const verified = await verifyDiscordIdentity(accessToken);
            if (!verified) {
              return Response.json({ error: 'Invalid Discord token' }, { status: 401 });
            }
            // Override any client-claimed identity with the verified one.
            user.id = verified.id;
            user.username = verified.username ?? shortText(user.username, 64) ?? undefined;

            if (channelId === undefined || guildId === undefined) {
              return Response.json({ error: 'Invalid channelId or guildId' }, { status: 400 });
            }

            // Client-reported result fields are stored and shown in embeds: keep them to
            // short strings and a whole move count.
            const result =
              body.result && typeof body.result === 'object'
                ? {
                    moves:
                      Number.isInteger(body.result.moves) && body.result.moves >= 0
                        ? (body.result.moves as number)
                        : null,
                    ratingEmoji: shortText(body.result.ratingEmoji, 16),
                    ratingLabel: shortText(body.result.ratingLabel, 64),
                  }
                : null;

            console.log(
              `[embed] action=${action} guild=${guildId} channel=${channelId} user=${user.id} dateKey=${dateKey}`,
            );

            // No guild context (DM or user-app without guild) — nothing to track or post
            if (!guildId) {
              console.log('[embed] Skipped: no guildId (DM context)');
              return Response.json({ success: true, skipped: 'no-guild' });
            }

            if (!channelId) {
              console.log(
                '[embed] Warning: guildId present but channelId is null — will track in DB but cannot post embed',
              );
            }

            // ─── Race results: post or edit race leaderboard embed ───
            // In multiplayer, many rounds can be played in quick succession.
            // To prevent spam we always edit the original race message for
            // the session (ignoring the 5-min freshness limit) and deduplicate
            // so only the first player's request per round is processed.
            if (action === 'race_completed') {
              if (!body.raceResults || !channelId) {
                return Response.json({ success: true, skipped: 'no-race-data-or-channel' });
              }
              const parsedRace = raceResultsSchema.safeParse(body.raceResults);
              if (!parsedRace.success) {
                return Response.json({ error: 'Invalid race results' }, { status: 400 });
              }
              const raceResults = parsedRace.data;

              const roundNumber = raceResults.roundNumber;
              const roundDedupKey = `${channelId}:race-round:${roundNumber}`;

              // Deduplicate: if we already processed this round, skip
              // (multiple players send race_completed for the same round)
              if (messageCache.has(roundDedupKey)) {
                console.log(`[embed] Race round ${roundNumber} already posted, skipping`);
                return Response.json({ success: true, skipped: 'already-posted' });
              }

              // Mark this round as processed immediately to prevent races
              rememberMessage(roundDedupKey, { messageId: '', updatedAt: Date.now() });

              const raceEmbed = buildRaceEmbed(raceResults);
              if (!blockedChannels.has(channelId)) {
                // Session-level cache key: one message per channel for all rounds
                const sessionCacheKey = `${channelId}:race`;
                const cached = messageCache.get(sessionCacheKey);

                if (cached?.messageId) {
                  // Always edit the original race message (even if older than 5 min)
                  console.log(
                    `[embed] Editing race message ${cached.messageId} with round ${roundNumber} results`,
                  );
                  const result = await discordApi(
                    `/channels/${channelId}/messages/${cached.messageId}`,
                    'PATCH',
                    raceEmbed,
                  );
                  if (result) {
                    cached.updatedAt = Date.now();
                  } else {
                    // Edit failed (message deleted?) — post fresh
                    messageCache.delete(sessionCacheKey);
                    if (!blockedChannels.has(channelId)) {
                      const msg = await discordApi(
                        `/channels/${channelId}/messages`,
                        'POST',
                        raceEmbed,
                      );
                      if (msg?.id) {
                        console.log(
                          `[embed] Posted fresh race results (round ${roundNumber}) as message ${msg.id}`,
                        );
                        rememberMessage(sessionCacheKey, {
                          messageId: msg.id,
                          updatedAt: Date.now(),
                        });
                      }
                    }
                  }
                } else {
                  // First round in this session — post new message
                  const msg = await discordApi(
                    `/channels/${channelId}/messages`,
                    'POST',
                    raceEmbed,
                  );
                  if (msg?.id) {
                    console.log(
                      `[embed] Posted race results (round ${roundNumber}) as message ${msg.id}`,
                    );
                    rememberMessage(sessionCacheKey, { messageId: msg.id, updatedAt: Date.now() });
                  }
                }
              }

              return Response.json({ success: true });
            }

            const isCompleted = action === 'completed';

            // 1. Track participation in DB (always works, no bot needed)
            try {
              await prisma.discordDailyParticipant.upsert({
                where: {
                  discordId_guildId_dateKey: {
                    discordId: user.id,
                    guildId,
                    dateKey,
                  },
                },
                update: {
                  username: user.username ?? 'Unknown',
                  ...(isCompleted
                    ? {
                        status: 'completed',
                        moves: result?.moves ?? null,
                        ratingEmoji: result?.ratingEmoji ?? null,
                        ratingLabel: result?.ratingLabel ?? null,
                      }
                    : {}),
                },
                create: {
                  discordId: user.id,
                  guildId,
                  dateKey,
                  username: user.username ?? 'Unknown',
                  status: isCompleted ? 'completed' : 'playing',
                  moves: isCompleted ? (result?.moves ?? null) : null,
                  ratingEmoji: isCompleted ? (result?.ratingEmoji ?? null) : null,
                  ratingLabel: isCompleted ? (result?.ratingLabel ?? null) : null,
                },
              });
            } catch (dbErr) {
              console.error('Failed to upsert participant:', dbErr);
              // Don't fail the whole request — embed posting can still proceed
            }

            // 2. If completed, propagate to ALL guilds this user participated in today
            if (isCompleted) {
              try {
                await prisma.discordDailyParticipant.updateMany({
                  where: {
                    discordId: user.id,
                    dateKey,
                    status: 'playing',
                  },
                  data: {
                    status: 'completed',
                    moves: result?.moves ?? null,
                    ratingEmoji: result?.ratingEmoji ?? null,
                    ratingLabel: result?.ratingLabel ?? null,
                  },
                });

                // Update embeds in other guilds (fire-and-forget)
                const otherGuilds = await prisma.discordDailyParticipant.findMany({
                  where: { discordId: user.id, dateKey, guildId: { not: guildId } },
                  select: { guildId: true },
                  distinct: ['guildId'],
                });

                // Resolve every other guild's channel and participant list in two
                // queries instead of a channel lookup plus a participant lookup
                // per guild, awaited in sequence. A user in many shared guilds
                // otherwise paid 2 round-trips each just to fan out an embed.
                const otherGuildIds = otherGuilds.map((o) => o.guildId);
                const [channels, allParticipants] = await Promise.all([
                  prisma.discordActivityChannel.findMany({
                    where: { guildId: { in: otherGuildIds }, activity: 'lights-out' },
                  }),
                  prisma.discordDailyParticipant.findMany({
                    where: { guildId: { in: otherGuildIds }, dateKey },
                  }),
                ]);
                const participantsByGuild = new Map<string, typeof allParticipants>();
                for (const p of allParticipants) {
                  const list = participantsByGuild.get(p.guildId);
                  if (list) list.push(p);
                  else participantsByGuild.set(p.guildId, [p]);
                }
                for (const ch of channels) {
                  postOrEditEmbed(
                    ch.channelId,
                    ch.guildId,
                    dateKey,
                    participantsByGuild.get(ch.guildId) ?? [],
                  ).catch((e) => console.error('[embed] postOrEditEmbed error:', e));
                }
              } catch (propErr) {
                console.error('Failed to propagate completion:', propErr);
              }
            }

            // 3. Track channel + schedule recap (needs channelId)
            if (channelId) {
              try {
                const existing = await prisma.discordActivityChannel.findUnique({
                  where: { guildId_activity: { guildId, activity: 'lights-out' } },
                });

                const needsRecap = !existing?.recapDateKey || existing.recapDateKey !== dateKey;
                const recapDueAt = new Date(Date.now() + 24 * 60 * 60 * 1000);

                await prisma.discordActivityChannel.upsert({
                  where: { guildId_activity: { guildId, activity: 'lights-out' } },
                  update: {
                    channelId,
                    ...(needsRecap ? { recapDateKey: dateKey, recapDueAt } : {}),
                  },
                  create: {
                    guildId,
                    channelId,
                    activity: 'lights-out',
                    recapDateKey: dateKey,
                    recapDueAt,
                  },
                });
              } catch (chErr) {
                console.error('Failed to upsert channel:', chErr);
              }

              // 4. Post/edit embed in channel (bot may not have access — that's OK)
              const guildParticipants = await prisma.discordDailyParticipant.findMany({
                where: { guildId, dateKey },
              });

              // Fire-and-forget — don't let embed failure block the response
              postOrEditEmbed(channelId, guildId, dateKey, guildParticipants).catch((e) =>
                console.error('[embed] postOrEditEmbed error:', e),
              );
            }

            return Response.json({ success: true });
          } catch (e) {
            console.error('Discord embed endpoint error:', e);
            return Response.json({ error: 'Internal Server Error' }, { status: 500 });
          }
        },
      ),
    },
  },
});
