import { createFileRoute } from '@tanstack/react-router';
import { z } from 'zod';
import { defineHandler } from '@/lib/api/handler.server';
import {
    DISCORD_AVATAR_HASH_RE,
    DISCORD_ID_RE,
    generateDailyImage,
    generateRaceImage,
    generateLeaderboardImage,
    generateCaretakersImage,
    type CaretakerEntry,
} from '@/lib/discord-activity-image';
import { prisma } from '@/lib/prisma.server';
import { getDateSeed } from '@/lib/lights-out/seed';
import { getDailyShape, getShapeLabel } from '@/lib/lights-out/shapes';

/**
 * Dynamic image generation for Discord Activity rich presence.
 * Returns a PNG image based on query parameters.
 *
 * Optimizations:
 * - Fonts loaded once at startup, kept in memory
 * - Discord avatars pre-fetched as base64 data URIs (10 min cache)
 * - Rendered PNGs cached in-memory LRU (1 min TTL, 100 entries)
 * - Cache-Control headers: 5 min for completed, 30s for in-progress
 *
 * Anonymous by necessity (Discord's media proxy and the Activity iframe load it),
 * so it is rate limited per IP and every query parameter is bounded: a request
 * renders at most 6 avatars and accepts at most 10 players.
 */

/**
 * A race player as the Activity sends it (`players` query param, JSON). Every entry used to cost a CDN fetch and a
 * cache entry, so the list is validated and capped: a lobby holds at most ten players (partySize in
 * LightsOutDiscordActivity), and ids and hashes must be Discord's shape before they go into a CDN path.
 */
const MAX_PLAYERS_JSON = 4 * 1024;
const MAX_RACE_PLAYERS = 10;
const racePlayersSchema = z
    .array(
        z.object({
            username: z
                .string()
                .max(256)
                .transform((v) => v.slice(0, 64)),
            userId: z.string().regex(DISCORD_ID_RE),
            // A user with no avatar arrives as null (or an empty string from an older client).
            avatar: z
                .preprocess((v) => (v === '' ? null : v), z.string().regex(DISCORD_AVATAR_HASH_RE).nullish())
                .transform((v) => v ?? null),
            status: z.enum(['idle', 'solving', 'solved', 'dnf']),
            moves: z.number().int().min(0).max(1_000_000),
            finishedAt: z
                .number()
                .nonnegative()
                .nullish()
                .transform((v) => v ?? null),
        }),
    )
    .max(MAX_RACE_PLAYERS);

const DATE_KEY = /^\d{4}-\d{2}-\d{2}$/;
const RACE_PHASES = new Set(['empty', 'waiting', 'countdown', 'racing', 'results']);
export const Route = createFileRoute('/api/discord/activity-image')({
    server: {
        handlers: {
            GET: defineHandler(
                { auth: 'none', rateLimit: { limit: 120, windowMs: 60_000, prefix: 'discord-activity-image' } },
                async ({ request }) => {
                    const url = new URL(request.url);
                    const type = url.searchParams.get('type');

                    try {
                        let png: Buffer;
                        let maxAge = 30;

                        if (type === 'daily') {
                            const userId = url.searchParams.get('userId') ?? '0';
                            const avatar = url.searchParams.get('avatar') || null;
                            const username = (url.searchParams.get('username') ?? 'Player').slice(0, 64);
                            const status = url.searchParams.get('status') === 'completed' ? 'completed' : 'solving';

                            png = await generateDailyImage(userId, avatar, username, status);
                            maxAge = status === 'completed' ? 300 : 30;
                        } else if (type === 'leaderboard') {
                            const guildId = url.searchParams.get('guildId');
                            const dateKey = url.searchParams.get('dateKey');
                            const recap = url.searchParams.get('recap') === '1';

                            if (!guildId || !dateKey) {
                                return new Response('Missing guildId or dateKey', { status: 400 });
                            }
                            if (!DATE_KEY.test(dateKey) || !DISCORD_ID_RE.test(guildId)) {
                                return new Response('Invalid guildId or dateKey', { status: 400 });
                            }

                            // Bounded like the embed route's leaderboard read: the image draws the top six, and a
                            // guild's size is outside our control.
                            const participants = await prisma.discordDailyParticipant.findMany({
                                where: { guildId, dateKey },
                                orderBy: [{ status: 'asc' }, { moves: 'asc' }],
                                take: 100,
                            });

                            if (participants.length === 0) {
                                return new Response('No participants found', { status: 404 });
                            }

                            // Get puzzle info for the header
                            const [y, m, d] = dateKey.split('-').map(Number);
                            const date = new Date(y, m - 1, d);
                            const seed = getDateSeed(date);
                            const shape = getDailyShape(seed);
                            const shapeLabel = getShapeLabel(shape);
                            png = await generateLeaderboardImage(dateKey, shapeLabel, participants, recap);
                            maxAge = recap ? 3600 : 30; // recap is static, live updates frequently
                        } else if (type === 'race') {
                            const playersJson = url.searchParams.get('players');
                            if (playersJson && playersJson.length > MAX_PLAYERS_JSON) {
                                return new Response('Too many players', { status: 400 });
                            }
                            let rawPlayers: unknown = [];
                            if (playersJson) {
                                try {
                                    rawPlayers = JSON.parse(playersJson);
                                } catch {
                                    return new Response('Invalid players', { status: 400 });
                                }
                            }
                            const parsedPlayers = racePlayersSchema.safeParse(rawPlayers);
                            if (!parsedPlayers.success) {
                                return new Response('Invalid players', { status: 400 });
                            }
                            const players = parsedPlayers.data;
                            const phaseParam = url.searchParams.get('phase') ?? 'waiting';
                            const phase = RACE_PHASES.has(phaseParam) ? phaseParam : 'waiting';
                            const roundParam = parseInt(url.searchParams.get('round') ?? '0', 10);
                            const round = Number.isFinite(roundParam) ? Math.min(Math.max(roundParam, 0), 100_000) : 0;
                            const raceMode = url.searchParams.get('raceMode') === 'moves' ? 'moves' : 'time';
                            const raceStartedAt = parseInt(url.searchParams.get('raceStartedAt') ?? '0', 10) || null;

                            png = await generateRaceImage(players, phase, round, raceMode, raceStartedAt);
                            maxAge = phase === 'results' ? 120 : 15;
                        } else if (type === 'caretakers') {
                            // Global Alex caretaker leaderboard (one shared Alex → keyed by
                            // the "global" sentinel; GLOBAL_PET_KEY in server/discord-bot/pet.ts).
                            const rows = await prisma.discordAlexCaretaker.findMany({
                                where: { guildId: 'global' },
                                orderBy: [{ points: 'desc' }, { updatedAt: 'asc' }],
                                take: 10,
                            });
                            if (rows.length === 0) {
                                return new Response('No caretakers yet', { status: 404 });
                            }
                            const entries: CaretakerEntry[] = rows.map(r => ({
                                userId: r.userId,
                                username: r.username,
                                avatarHash: r.avatarHash ?? null,
                                points: r.points,
                                feeds: r.feeds,
                                plays: r.plays,
                                cleans: r.cleans,
                                naps: r.naps,
                                talks: r.talks,
                                studies: r.studies,
                                interactions: r.interactions,
                            }));
                            png = await generateCaretakersImage(entries);
                            maxAge = 20;
                        } else {
                            return new Response('Missing or invalid type parameter', { status: 400 });
                        }

                        return new Response(new Uint8Array(png), {
                            headers: {
                                'Content-Type': 'image/png',
                                'Cache-Control': `public, max-age=${maxAge}`,
                            },
                        });
                    } catch (e) {
                        console.error('Activity image generation error:', e);
                        return new Response('Image generation failed', { status: 500 });
                    }
                },
            ),
        },
    },
});
