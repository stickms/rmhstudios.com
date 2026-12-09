import React from 'react';
import satori from '@/lib/og/satori.server';
import { Resvg } from '@resvg/resvg-js';
import { OG_FONT_MONO, OG_FONT_SANS, satoriFontFaces } from '@/lib/og/fonts.server';
import { lruL1 } from '@/lib/cached.server';
import { readBytesCapped } from '@/lib/ssrf-guard.server';
import { discardStream } from '@/lib/http-body.server';

// ─── Fonts ───────────────────────────────────────────────────────────
// Geist (400/700/800) and Geist Mono (the timing/move figures), read from disk —
// see lib/og/fonts.server.ts. No network fetch, so nothing to cache or retry.

function loadFonts(): Promise<void> {
    satoriFontFaces({ weights: [400, 700, 800], mono: true });
    return Promise.resolve();
}

// ─── Avatar pre-fetch cache ──────────────────────────────────────────
// Satori fetches images via HTTP during render — slow for Discord CDN.
// Pre-fetch avatars as base64 data URIs so satori embeds them instantly.

// In-process on purpose: data URIs are render inputs for this process's satori calls, a miss is one CDN fetch, and
// nothing about them needs to cross processes. Bounded by entries and bytes, unlike the Map it replaced, which only
// evicted entries older than the TTL and so grew without limit inside any ten-minute window.
const avatarCache = lruL1('discord-activity-avatar', { maxEntries: 300, maxBytes: 8 * 1024 * 1024 });
const AVATAR_CACHE_MS = 10 * 60 * 1000; // 10 min
/** A 64px avatar is a few KB; anything past this is not one. */
const MAX_AVATAR_BYTES = 256 * 1024;
const AVATAR_FETCH_TIMEOUT_MS = 3_000;
/** A failed fetch is remembered briefly, so a bad avatar is not refetched on every render. */
const AVATAR_MISS_MS = 60 * 1000;
/** Drawn when an avatar cannot be fetched: a transparent pixel, so satori never goes to the network itself. */
const AVATAR_PLACEHOLDER =
    'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=';

/** A Discord snowflake (user id). */
export const DISCORD_ID_RE = /^\d{17,20}$/;
/** A Discord avatar hash (`a_` prefix for animated). */
export const DISCORD_AVATAR_HASH_RE = /^(a_)?[0-9a-f]{32}$/;

/**
 * The CDN URL of a Discord avatar. Both parts come from query strings, so each is checked before it goes into the
 * path: a user id that is not a snowflake, or a hash that is not one, falls back to a default avatar rather than
 * letting `?`, `/` or `..` reshape the URL (or `BigInt` throw on a non-number).
 */
function avatarUrl(userId: string, avatarHash: string | null): string {
    const validId = DISCORD_ID_RE.test(userId);
    if (avatarHash && validId && DISCORD_AVATAR_HASH_RE.test(avatarHash)) {
        return `https://cdn.discordapp.com/avatars/${userId}/${avatarHash}.png?size=64`;
    }
    const index = validId ? Number(BigInt(userId) >> 22n) % 6 : 0;
    return `https://cdn.discordapp.com/embed/avatars/${index}.png`;
}

/** Never hand satori a remote URL: it would fetch it again, unbounded, at render time. */
function rememberMiss(url: string): string {
    avatarCache.set(url, AVATAR_PLACEHOLDER, AVATAR_MISS_MS, AVATAR_PLACEHOLDER.length);
    return AVATAR_PLACEHOLDER;
}

async function fetchAvatarDataUri(url: string): Promise<string> {
    const cached = avatarCache.get<string>(url);
    if (cached) return cached;

    try {
        const res = await fetch(url, {
            signal: AbortSignal.timeout(AVATAR_FETCH_TIMEOUT_MS),
            redirect: 'error',
        });
        if (!res.ok || !(res.headers.get('content-type') ?? '').startsWith('image/')) {
            await discardStream(res.body);
            return rememberMiss(url);
        }
        const buf = await readBytesCapped(res, MAX_AVATAR_BYTES, { deadlineMs: AVATAR_FETCH_TIMEOUT_MS });
        if (!buf || buf.byteLength === 0) return rememberMiss(url);
        const dataUri = `data:image/png;base64,${buf.toString('base64')}`;
        avatarCache.set(url, dataUri, AVATAR_CACHE_MS, dataUri.length);
        return dataUri;
    } catch {
        return rememberMiss(url);
    }
}

// ─── PNG render cache (LRU by URL params) ────────────────────────────

// In-process on purpose: rendered PNGs are this process's satori output, and a miss is one render. Bounded by entries
// and bytes, so unique query strings from the unauthenticated route cannot grow it.
const pngCache = lruL1('discord-activity-png', { maxEntries: 100, maxBytes: 32 * 1024 * 1024 });
const PNG_CACHE_TTL = 60 * 1000; // 1 min

function getCachedPng(key: string): Buffer | null {
    return pngCache.get<Buffer>(key) ?? null;
}

function setCachedPng(key: string, png: Buffer): void {
    pngCache.set(key, png, PNG_CACHE_TTL, png.length);
}

// ─── Render helper ───────────────────────────────────────────────────

async function renderToPng(element: React.ReactElement, width = 480, height = 240): Promise<Buffer> {
    await loadFonts();

    const svg = await satori(element, {
        width,
        height,
        fonts: satoriFontFaces({ weights: [400, 700, 800], mono: true }),
    });

    // Render at 2x resolution for crisp Discord embeds
    const resvg = new Resvg(svg, { fitTo: { mode: 'width' as const, value: width * 2 } });
    return Buffer.from(resvg.render().asPng());
}

// ─── Shared styles ───────────────────────────────────────────────────

const BG = '#2b2d31';
const SURFACE = '#1e1f22';
const TEXT = '#ffffff';
const MUTED = '#949ba4';
const AMBER = '#f59e0b';
const GREEN = '#34d399';

function Footer({ label }: { label: string }) {
    return (
        <div style={{ display: 'flex', alignItems: 'center', gap: 6, marginTop: 'auto' }}>
            <div style={{
                display: 'flex',
                width: 14, height: 14,
                borderRadius: 3,
                backgroundColor: AMBER,
            }} />
            <span style={{ fontSize: 11, color: MUTED }}>{label}</span>
        </div>
    );
}

function Avatar({ src, size = 56 }: { src: string; size?: number }) {
    return (
        <img
            src={src}
            alt=""
            width={size}
            height={size}
            style={{ borderRadius: '50%', border: `2px solid ${SURFACE}` }}
        />
    );
}

// ─── Daily Puzzle Image ──────────────────────────────────────────────

export async function generateDailyImage(
    userId: string,
    avatarHash: string | null,
    username: string,
    status: 'solving' | 'completed',
): Promise<Buffer> {
    const cacheKey = `daily:${userId}:${avatarHash}:${status}`;
    const cached = getCachedPng(cacheKey);
    if (cached) return cached;

    const avSrc = await fetchAvatarDataUri(avatarUrl(userId, avatarHash));
    const isCompleted = status === 'completed';

    const element = (
        <div style={{
            display: 'flex',
            flexDirection: 'column',
            width: '100%',
            height: '100%',
            backgroundColor: BG,
            padding: '28px 32px',
            fontFamily: OG_FONT_SANS,
            color: TEXT,
        }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 20, flex: 1 }}>
                <Avatar src={avSrc} size={72} />
                <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                    <span style={{ fontSize: 22, fontWeight: 700 }}>{username}</span>
                    <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                        {isCompleted && (
                            <div style={{
                                display: 'flex',
                                alignItems: 'center',
                                justifyContent: 'center',
                                width: 20, height: 20,
                                borderRadius: '50%',
                                backgroundColor: GREEN,
                                fontSize: 12,
                                color: '#000',
                                fontWeight: 700,
                            }}>✓</div>
                        )}
                        <span style={{
                            fontSize: 15,
                            color: isCompleted ? GREEN : MUTED,
                            fontWeight: isCompleted ? 600 : 400,
                        }}>
                            {isCompleted ? 'Completed today\'s puzzle!' : 'Solving today\'s puzzle...'}
                        </span>
                    </div>
                </div>
            </div>

            <Footer label="Lights Out · Daily Puzzle" />
        </div>
    );

    const png = await renderToPng(element);
    setCachedPng(cacheKey, png);
    return png;
}

// ─── Race Image ──────────────────────────────────────────────────────

interface RacePlayer {
    username: string;
    userId: string;
    avatar: string | null;
    status: string;
    moves: number;
    finishedAt: number | null;
}

export async function generateRaceImage(
    players: RacePlayer[],
    phase: string,
    round: number,
    raceMode: string,
    raceStartedAt: number | null,
): Promise<Buffer> {
    // Cache key: stable representation of the visual output
    const cacheKey = `race:${round}:${raceMode}:${phase}:${players.map(p => `${p.userId}:${p.status}:${p.moves}`).join(',')}`;
    const cached = getCachedPng(cacheKey);
    if (cached) return cached;

    const hasResults = round > 0 && players.some(p => p.status === 'solved');
    const isTimed = raceMode !== 'moves';

    const solved = players
        .filter(p => p.status === 'solved')
        .sort((a, b) =>
            isTimed
                ? ((a.finishedAt ?? 0) - (b.finishedAt ?? 0)) || (a.moves - b.moves)
                : (a.moves - b.moves) || ((a.finishedAt ?? 0) - (b.finishedAt ?? 0))
        );
    const dnf = players.filter(p => p.status === 'dnf');
    const ranked = [...solved, ...dnf].slice(0, 4);
    const displayPlayers = players.slice(0, 6);

    // Pre-fetch, in parallel, the avatars of the players actually drawn (at most 6), not of every player listed.
    const drawn = hasResults ? ranked : displayPlayers;
    const avatarUrls = [...new Set(drawn.map(p => avatarUrl(p.userId, p.avatar)))];
    const avatarDataUris = await Promise.all(avatarUrls.map(fetchAvatarDataUri));
    const avMap = new Map(avatarUrls.map((url, i) => [url, avatarDataUris[i]]));

    const getAv = (userId: string, avatar: string | null) => avMap.get(avatarUrl(userId, avatar)) ?? AVATAR_PLACEHOLDER;

    let element: React.ReactElement;

    if (hasResults) {
        const medalColors = ['#FFD700', '#C0C0C0', '#CD7F32']; // gold, silver, bronze

        element = (
            <div style={{
                display: 'flex',
                flexDirection: 'column',
                width: '100%',
                height: '100%',
                backgroundColor: BG,
                padding: '24px 32px',
                fontFamily: OG_FONT_SANS,
                color: TEXT,
            }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 16 }}>
                    <span style={{ fontSize: 18, fontWeight: 700 }}>Race Results</span>
                    <span style={{ fontSize: 13, color: MUTED }}>· Round {round} · {isTimed ? 'Timed' : 'Fewest Moves'}</span>
                </div>

                <div style={{ display: 'flex', flexDirection: 'column', gap: 6, flex: 1 }}>
                    {ranked.map((p, i) => {
                        const isSolved = p.status === 'solved';
                        const place = isSolved ? solved.indexOf(p) : -1;
                        const timeStr = isSolved && p.finishedAt && raceStartedAt
                            ? `${((p.finishedAt - raceStartedAt) / 1000).toFixed(1)}s`
                            : null;

                        return (
                            <div key={i} style={{
                                display: 'flex',
                                alignItems: 'center',
                                gap: 10,
                                padding: '6px 10px',
                                borderRadius: 8,
                                backgroundColor: SURFACE,
                            }}>
                                {isSolved ? (
                                    <div style={{
                                        display: 'flex',
                                        alignItems: 'center',
                                        justifyContent: 'center',
                                        width: 24,
                                        height: 24,
                                        borderRadius: '50%',
                                        backgroundColor: place < 3 ? medalColors[place] : SURFACE,
                                        border: place >= 3 ? `2px solid ${MUTED}` : 'none',
                                    }}>
                                        <span style={{
                                            fontSize: 12,
                                            fontWeight: 700,
                                            color: place < 3 ? '#000' : MUTED,
                                        }}>
                                            {place + 1}
                                        </span>
                                    </div>
                                ) : (
                                    <span style={{ fontSize: 14, width: 24, textAlign: 'center', color: MUTED }}>—</span>
                                )}
                                <Avatar src={getAv(p.userId, p.avatar)} size={28} />
                                <span style={{ fontSize: 14, fontWeight: 600, flex: 1 }}>{p.username}</span>
                                <span style={{ fontSize: 13, color: isSolved ? GREEN : '#ef4444', fontFamily: OG_FONT_MONO }}>
                                    {isSolved
                                        ? (isTimed && timeStr ? `${timeStr} · ${p.moves}m` : `${p.moves} move${p.moves !== 1 ? 's' : ''}`)
                                        : 'DNF'
                                    }
                                </span>
                            </div>
                        );
                    })}
                </div>

                <Footer label="Lights Out · Race Mode" />
            </div>
        );
    } else {
        element = (
            <div style={{
                display: 'flex',
                flexDirection: 'column',
                width: '100%',
                height: '100%',
                backgroundColor: BG,
                padding: '28px 32px',
                fontFamily: OG_FONT_SANS,
                color: TEXT,
            }}>
                <span style={{ fontSize: 18, fontWeight: 700, marginBottom: 4 }}>Race Lobby</span>
                <span style={{ fontSize: 13, color: MUTED, marginBottom: 20 }}>
                    {players.length} player{players.length !== 1 ? 's' : ''} · {isTimed ? 'Timed Race' : 'Fewest Moves'}
                </span>

                <div style={{ display: 'flex', alignItems: 'center', gap: 12, flex: 1 }}>
                    <div style={{ display: 'flex' }}>
                        {displayPlayers.map((p, i) => (
                            <div key={i} style={{
                                display: 'flex',
                                marginLeft: i > 0 ? -12 : 0,
                            }}>
                                <Avatar src={getAv(p.userId, p.avatar)} size={48} />
                            </div>
                        ))}
                        {players.length > 6 && (
                            <div style={{
                                display: 'flex',
                                alignItems: 'center',
                                justifyContent: 'center',
                                width: 48, height: 48,
                                borderRadius: '50%',
                                backgroundColor: SURFACE,
                                border: `2px solid ${BG}`,
                                marginLeft: -12,
                                fontSize: 14,
                                color: MUTED,
                                fontWeight: 600,
                            }}>+{players.length - 6}</div>
                        )}
                    </div>

                    <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
                        {displayPlayers.slice(0, 3).map((p, i) => (
                            <span key={i} style={{ fontSize: 13, color: MUTED }}>{p.username}</span>
                        ))}
                        {players.length > 3 && (
                            <span style={{ fontSize: 12, color: MUTED }}>+{players.length - 3} more</span>
                        )}
                    </div>
                </div>

                <Footer label="Lights Out · Race Mode" />
            </div>
        );
    }

    const png = await renderToPng(element);
    setCachedPng(cacheKey, png);
    return png;
}

// ─── Daily Leaderboard Image (for bot channel embeds) ────────────────

export interface LeaderboardParticipant {
    discordId: string;
    username: string;
    status: string;
    moves: number | null;
    ratingEmoji: string | null;
    ratingLabel: string | null;
}

export async function generateLeaderboardImage(
    dateKey: string,
    shapeLabel: string,
    participants: LeaderboardParticipant[],
    isRecap?: boolean,
): Promise<Buffer> {
    const cacheKey = `lb:${dateKey}:${isRecap ? 'r' : 'l'}:${participants.map(p => `${p.discordId}:${p.status}:${p.moves}`).join(',')}`;
    const cached = getCachedPng(cacheKey);
    if (cached) return cached;

    const completed = participants
        .filter(p => p.status === 'completed')
        .sort((a, b) => (a.moves ?? 999) - (b.moves ?? 999));
    const playing = participants.filter(p => p.status === 'playing');
    const display = [...completed, ...playing].slice(0, 6);

    // Pre-fetch all avatars in parallel
    const avUrls = display.map(p => avatarUrl(p.discordId, null));
    const avDataUris = await Promise.all(avUrls.map(fetchAvatarDataUri));

    const medals = ['\u{1F947}', '\u{1F948}', '\u{1F949}'];
    const rowHeight = 40;
    const headerHeight = 80;
    const footerHeight = 32;
    const imgPadding = 48;
    const imgHeight = Math.max(240, headerHeight + display.length * rowHeight + footerHeight + imgPadding);

    const element = (
        <div style={{
            display: 'flex',
            flexDirection: 'column',
            width: '100%',
            height: '100%',
            backgroundColor: BG,
            padding: '24px 32px',
            fontFamily: OG_FONT_SANS,
            color: TEXT,
        }}>
            {/* Header */}
            <div style={{ display: 'flex', flexDirection: 'column', gap: 2, marginBottom: 16 }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                    <span style={{ fontSize: 18, fontWeight: 700 }}>
                        {isRecap ? 'Daily Recap' : 'Daily Puzzle'}
                    </span>
                    <span style={{ fontSize: 13, color: MUTED }}>{dateKey}</span>
                </div>
                <span style={{ fontSize: 13, color: MUTED }}>
                    {shapeLabel}
                    {' · '}{participants.length} player{participants.length !== 1 ? 's' : ''}
                </span>
            </div>

            {/* Participant rows */}
            <div style={{ display: 'flex', flexDirection: 'column', gap: 4, flex: 1 }}>
                {display.map((p, i) => {
                    const isCompleted = p.status === 'completed';
                    const rank = isCompleted ? completed.indexOf(p) : -1;
                    const medal = rank >= 0 && rank < 3 ? medals[rank] : (rank >= 0 ? `#${rank + 1}` : '');

                    return (
                        <div key={i} style={{
                            display: 'flex',
                            alignItems: 'center',
                            gap: 10,
                            padding: '6px 10px',
                            borderRadius: 8,
                            backgroundColor: SURFACE,
                        }}>
                            <span style={{ fontSize: 14, width: 24, textAlign: 'center' }}>
                                {medal || '\u{1F3AE}'}
                            </span>
                            <Avatar src={avDataUris[i]} size={26} />
                            <span style={{ fontSize: 13, fontWeight: 600, flex: 1 }}>{p.username}</span>
                            <span style={{
                                fontSize: 12,
                                color: isCompleted ? GREEN : MUTED,
                            }}>
                                {isCompleted
                                    ? `${p.moves} move${p.moves !== 1 ? 's' : ''}${p.ratingLabel ? ` · ${p.ratingLabel}` : ''}`
                                    : 'solving...'
                                }
                            </span>
                        </div>
                    );
                })}
                {participants.length > 6 && (
                    <span style={{ fontSize: 11, color: MUTED, paddingLeft: 10, marginTop: 2 }}>
                        +{participants.length - 6} more
                    </span>
                )}
            </div>

            <Footer label="Lights Out · rmhstudios.com" />
        </div>
    );

    const png = await renderToPng(element, 520, imgHeight);
    setCachedPng(cacheKey, png);
    return png;
}

// ─── Alex Caretakers Leaderboard Image ───────────────────────────────

export interface CaretakerEntry {
    userId: string;
    username: string;
    avatarHash: string | null;
    points: number;
    feeds: number;
    plays: number;
    cleans: number;
    naps: number;
    talks: number;
    studies: number;
    interactions: number;
}

// ─── rmhstudios.com design tokens ────────────────────────────────────
// Monochrome black/white palette to match the base site: deep blacks with
// near-white text and grayscale accents (no purple).
const RMH = {
    bg: '#000000',
    surface: '#101012', // near-black card
    surfaceTop: '#17171a', // slightly lifted card for the #1 row
    border: '#2a2a2e',
    borderTop: '#4a4a52',
    text: '#f4f4f6',
    muted: '#9a9ba4',
    dim: '#6a6b74',
    accent: '#f4f4f6', // white accent (replaces the old purple)
    track: '#26262b',
    fill: '#e8e8ec', // progress-bar / highlight fill
    gold: '#f4f4f6', // #1 — pure white pill
    silver: '#c4c4cc', // #2 — light gray pill
    bronze: '#8f8f98', // #3 — mid gray pill
};

// A compact "12 fed · 9 studied · 8 played" tally of a caretaker's top actions.
function caretakerTally(c: CaretakerEntry): string {
    const parts: Array<{ n: number; label: string }> = [
        { n: c.feeds, label: 'fed' },
        { n: c.studies, label: 'studied' },
        { n: c.plays, label: 'played' },
        { n: c.cleans, label: 'cleaned' },
        { n: c.naps, label: 'napped' },
        { n: c.talks, label: 'chatted' },
        { n: c.interactions, label: 'joined in' },
    ];
    const top = parts.filter(p => p.n > 0).sort((a, b) => b.n - a.n).slice(0, 3);
    if (top.length === 0) return 'just getting started';
    return top.map(p => `${p.n} ${p.label}`).join('  ·  ');
}

// A numbered rank badge — white/gray filled pills for the podium (no emoji, so
// it renders reliably), a muted outlined "#N" pill otherwise.
function RankBadge({ rank }: { rank: number }) {
    const medal = rank <= 3 ? [RMH.gold, RMH.silver, RMH.bronze][rank - 1] : null;
    return (
        <div style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            width: 32,
            height: 32,
            borderRadius: 16,
            backgroundColor: medal ?? 'transparent',
            border: medal ? 'none' : `1.5px solid ${RMH.border}`,
        }}>
            <span style={{ fontSize: medal ? 15 : 13, fontWeight: 800, color: medal ? '#000000' : RMH.muted }}>
                {rank}
            </span>
        </div>
    );
}

export async function generateCaretakersImage(entries: CaretakerEntry[]): Promise<Buffer> {
    const display = entries.slice(0, 10);
    const cacheKey = `care:v4:${display.map(c => `${c.userId}:${c.points}:${c.avatarHash ?? ''}`).join(',')}`;
    const cached = getCachedPng(cacheKey);
    if (cached) return cached;

    // Pre-fetch avatars in parallel as data URIs (mirrors the daily leaderboard).
    const avDataUris = await Promise.all(
        display.map(c => fetchAvatarDataUri(avatarUrl(c.userId, c.avatarHash))),
    );

    const topPoints = Math.max(1, ...display.map(c => c.points));

    // Generous vertical budget per row so nothing clips or overlaps.
    const width = 640;
    const rowHeight = 72;
    const rowGap = 8;
    const headerHeight = 96;
    const footerHeight = 40;
    const imgPadding = 56;
    const imgHeight = Math.max(
        240,
        headerHeight + display.length * rowHeight + Math.max(0, display.length - 1) * rowGap + footerHeight + imgPadding,
    );

    const element = (
        <div style={{
            display: 'flex',
            flexDirection: 'column',
            width: '100%',
            height: '100%',
            backgroundColor: RMH.bg,
            padding: '28px 32px',
            fontFamily: OG_FONT_SANS,
            color: RMH.text,
            letterSpacing: '-0.02em',
        }}>
            {/* Header */}
            <div style={{ display: 'flex', flexDirection: 'column', gap: 4, marginBottom: 20 }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: 11 }}>
                    <div style={{ display: 'flex', width: 4, height: 24, borderRadius: 2, backgroundColor: RMH.accent }} />
                    <span style={{ fontSize: 23, fontWeight: 800 }}>Alex&apos;s Top Caretakers</span>
                </div>
                <span style={{ fontSize: 13, color: RMH.muted, paddingLeft: 15 }}>
                    raising Alex together · {entries.length} caretaker{entries.length !== 1 ? 's' : ''}
                </span>
            </div>

            {/* Ranked rows */}
            <div style={{ display: 'flex', flexDirection: 'column', gap: rowGap, flex: 1 }}>
                {display.map((c, i) => {
                    const rank = i + 1;
                    const isTop = rank === 1;
                    const barPct = Math.max(5, Math.round((c.points / topPoints) * 100));
                    return (
                        <div key={c.userId} style={{
                            display: 'flex',
                            alignItems: 'center',
                            gap: 15,
                            padding: '11px 16px',
                            borderRadius: 12,
                            backgroundColor: isTop ? RMH.surfaceTop : RMH.surface,
                            border: `1px solid ${isTop ? RMH.borderTop : RMH.border}`,
                        }}>
                            <RankBadge rank={rank} />
                            <img
                                src={avDataUris[i]}
                                alt=""
                                width={46}
                                height={46}
                                style={{ borderRadius: '50%', border: `2px solid ${isTop ? RMH.borderTop : RMH.border}` }}
                            />
                            {/* Name + progress + tally. minWidth:0 lets the name
                                truncate instead of pushing into the points column. */}
                            <div style={{ display: 'flex', flexDirection: 'column', flex: 1, minWidth: 0, gap: 6 }}>
                                <span style={{
                                    fontSize: 16,
                                    fontWeight: 700,
                                    whiteSpace: 'nowrap',
                                    overflow: 'hidden',
                                    textOverflow: 'ellipsis',
                                }}>{c.username}</span>
                                <div style={{ display: 'flex', width: '100%', height: 6, borderRadius: 3, backgroundColor: RMH.track }}>
                                    <div style={{ display: 'flex', width: `${barPct}%`, height: 6, borderRadius: 3, backgroundColor: RMH.fill }} />
                                </div>
                                <span style={{
                                    fontSize: 11,
                                    color: RMH.dim,
                                    whiteSpace: 'nowrap',
                                    overflow: 'hidden',
                                    textOverflow: 'ellipsis',
                                }}>{caretakerTally(c)}</span>
                            </div>
                            {/* Fixed-width points column so it never collides with the name. */}
                            <div style={{
                                display: 'flex',
                                flexDirection: 'column',
                                alignItems: 'flex-end',
                                justifyContent: 'center',
                                width: 68,
                                flexShrink: 0,
                            }}>
                                <span style={{ fontSize: 23, fontWeight: 800, color: RMH.text }}>{c.points}</span>
                                <span style={{ fontSize: 10, color: RMH.dim, textTransform: 'uppercase', letterSpacing: '0.06em' }}>points</span>
                            </div>
                        </div>
                    );
                })}
            </div>

            {/* Footer */}
            <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginTop: 16 }}>
                <div style={{ display: 'flex', width: 12, height: 12, borderRadius: 3, backgroundColor: RMH.accent }} />
                <span style={{ fontSize: 11, color: RMH.muted }}>Alex the Tamagotchi · rmhstudios.com</span>
            </div>
        </div>
    );

    const png = await renderToPng(element, width, imgHeight);
    setCachedPng(cacheKey, png);
    return png;
}
