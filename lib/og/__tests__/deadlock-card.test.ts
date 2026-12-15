/**
 * The RMH Deadlock link-preview cards: what each draws (only what its page shows: the stack page's leader, a player's
 * all-time matchmade record, a match's two sides), their routes (a 404 for an id that is not one, as on the page), their
 * own version on every URL, and the palette they restate from the tracker's stylesheet.
 */
import { readFileSync } from 'node:fs';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ogCardPath } from '@/lib/seo';
import { DEADLOCK_CARD_VERSION, OG_CARD_VERSION, staticCardImageFor } from '@/lib/og/static-card-index';
import { summarize } from '@features/deadlock/engine/stats';
import { DEFAULT_MODE_WEIGHTS, impactInput, type ModeInputs } from '@features/deadlock/engine/impact';
import type {
  MatchBoard,
  MatchLine,
  PlayerReport,
  StackMemberCard,
  StackOverview,
  Summary,
  WindowKey,
} from '@features/deadlock/engine/types';

const h = vi.hoisted(() => ({
  report: null as unknown,
  board: null as unknown,
  fail: false,
}));
vi.mock('@/lib/prisma.server', () => ({ prisma: {} }));
vi.mock('@features/deadlock/engine/read.server', () => ({
  getPlayerReport: vi.fn(async () => {
    if (h.fail) throw new Error('upstream down');
    return h.report;
  }),
  getMatchBoard: vi.fn(async () => h.board),
  getStackOverview: vi.fn(async () => {
    throw new Error('not used');
  }),
}));

const card = await import('@/lib/og/deadlock-card.server');
const { route: playerRoute } = await import('@/lib/og/api/og.deadlock-player.$accountId.server');
const { route: matchRoute } = await import('@/lib/og/api/og.deadlock-match.$matchId.server');

const NOW = Date.UTC(2026, 11, 15, 18) / 1000;

function line(over: Partial<MatchLine> & { matchId: number }): MatchLine {
  return {
    heroId: 13,
    startedAt: NOW - 3600,
    durationS: 1800,
    gameMode: 1,
    matchMode: 1,
    team: 0,
    won: true,
    kills: 5,
    deaths: 2,
    assists: 10,
    netWorth: 30_000,
    lastHits: 150,
    denies: 5,
    heroLevel: 25,
    abandonedS: null,
    rankBadge: null,
    rankDelta: null,
    details: null,
    ...over,
  };
}

const EMPTY = summarize([]);
const windows = (s: Partial<Record<WindowKey, Summary>>): Record<WindowKey, Summary> => ({
  today: EMPTY,
  week: EMPTY,
  month: EMPTY,
  all: EMPTY,
  ...s,
});

function member(id: number, name: string, w: Partial<Record<WindowKey, Summary>>, heroId = 13): StackMemberCard {
  return {
    identity: {
      accountId: id,
      name,
      personaName: name,
      avatar: null,
      profileUrl: null,
      countryCode: null,
      rankBadge: 0,
      isStack: true,
      lastSyncedAt: null,
      lastSyncError: null,
    },
    windows: windows(w),
    form: [],
    topHeroes: [{ heroId, matches: 10, winRate: 0.5 }],
    lastMatchAt: null,
    rankWeekAgo: null,
    // The fixture's games are unranked 6v6 (`line`), so each window's summary is impact's unranked input.
    impact: Object.fromEntries(
      (Object.entries(windows(w)) as [WindowKey, Summary][]).map(([k, s]) => [
        k,
        s.matches ? { unranked: impactInput(s) } : {},
      ]),
    ) as Record<WindowKey, ModeInputs>,
    sortOrder: 0,
  };
}

function overview(members: StackMemberCard[]): StackOverview {
  const all = members.flatMap((m) => [m.windows]);
  const pick = (k: WindowKey) => (all.length ? all[0]![k] : EMPTY);
  return {
    members,
    totals: { today: pick('today'), week: pick('week'), month: pick('month'), all: pick('all') },
    feed: [],
    duos: [],
    partyMatches: 0,
    partyWins: 0,
    briefing: null,
    briefings: [],
    impactWeights: { ...DEFAULT_MODE_WEIGHTS },
    timeZone: 'America/New_York',
    generatedAt: NOW,
  };
}

const FALLBACK = { title: 'The RMH Stack, game by game.', subtitle: 'Every member, every game.' };

beforeEach(() => {
  h.report = null;
  h.board = null;
  h.fail = false;
});

describe('the Deadlock cards’ URLs', () => {
  it('carry the tracker’s own version, the stack card included', () => {
    expect(ogCardPath('deadlock-player', '399289886')).toBe(
      `/api/og/deadlock-player/399289886?v=${DEADLOCK_CARD_VERSION}`,
    );
    expect(ogCardPath('deadlock-match', '154672750')).toBe(
      `/api/og/deadlock-match/154672750?v=${DEADLOCK_CARD_VERSION}`,
    );
    expect(staticCardImageFor('deadlock')).toBe(`/api/og/section/deadlock?v=${DEADLOCK_CARD_VERSION}`);
    expect(DEADLOCK_CARD_VERSION).not.toBe(OG_CARD_VERSION);
  });

  it('are what the player and match pages put in their heads', () => {
    expect(readFileSync('app/routes/deadlock/player.$accountId.tsx', 'utf8')).toContain("kind: 'deadlock-player'");
    expect(readFileSync('app/routes/deadlock/match.$matchId.tsx', 'utf8')).toContain("kind: 'deadlock-match'");
  });
});

describe('the stack card', () => {
  const won = summarize([line({ matchId: 1, kills: 12 }), line({ matchId: 2, kills: 9 })]);
  const lost = summarize([line({ matchId: 1, won: false, kills: 2, deaths: 9 })]);

  it('names today’s leader by impact, as the stack page does', () => {
    const m = card.stackCardModel(
      overview([member(1, 'Ana', { today: won }), member(2, 'Bo', { today: lost })]),
      FALLBACK,
    );
    expect(m.title).toBe('Ana led the stack today');
    // The figure names the kind of game it came from, as the stack page words it.
    expect(m.line).toMatch(/^[\d.,%]+ [^,.]+ in unranked/);
    expect(m.figures.map((f) => f.label)).toEqual(['Win rate', 'KDA', 'Souls a minute', 'Games']);
    expect(m.heroId).toBe(13);
    expect(m.caption).toBe('Haze');
  });

  it('falls back to the week, then to the page’s own copy with no portrait', () => {
    const week = summarize([1, 2, 3].map((i) => line({ matchId: i })));
    expect(card.stackCardModel(overview([member(1, 'Ana', { week })]), FALLBACK).title).toBe('Ana leads the week');
    const quiet = card.stackCardModel(overview([member(1, 'Ana', {})]), FALLBACK);
    expect(quiet.title).toBe(FALLBACK.title);
    expect(quiet.heroId).toBeNull();
    expect(quiet.backdropId).toBe(13);
    expect(quiet.figures).toEqual([]);
  });
});

describe('the player card', () => {
  const report = (over: Partial<PlayerReport> = {}): PlayerReport => {
    const lines = [line({ matchId: 1 }), line({ matchId: 2, won: false })];
    return {
      identity: {
        accountId: 399289886,
        name: 'C9 avg',
        personaName: 'C9 avg',
        avatar: null,
        profileUrl: null,
        countryCode: null,
        rankBadge: 116,
        isStack: true,
        lastSyncedAt: null,
        lastSyncError: null,
      },
      windows: windows({ all: summarize(lines) }),
      ranked: EMPTY,
      heroes: [],
      activity: [],
      hourOfWeek: [],
      rankHistory: [],
      form: [true, false],
      mates: [],
      matches: lines,
      totalMatches: 2,
      live: false,
      generatedAt: NOW,
      ...over,
    };
  };

  it('shows the page’s all-time matchmade record, rank and form', () => {
    const m = card.playerCardModel(report());
    expect(m.kicker).toBe('RMH Stack');
    expect(m.rank).toBe('Eternus 6');
    expect(m.figures.map((f) => [f.label, f.value])).toEqual([
      ['Win rate', '50.0%'],
      ['KDA', '7.50'],
      ['Souls a minute', '1,000'],
      ['Games', '2'],
    ]);
    expect(m.form).toEqual([true, false]);
  });

  it('says so when there is nothing to count, and names an account off the stack a player record', () => {
    const r = report({ windows: windows({}), form: [] });
    r.identity = { ...r.identity, isStack: false, rankBadge: 0 };
    const m = card.playerCardModel(r);
    expect(m.empty).toBe(true);
    expect(m.figures).toEqual([]);
    expect(m.kicker).toBe('Player record');
    expect(m.rank).toBeNull();
  });

  it('is a 404 for an id that is not an account, or one nobody knows', async () => {
    const get = (accountId: string) =>
      playerRoute.handlers.GET!({
        request: new Request(`https://rmhstudios.com/api/og/deadlock-player/${accountId}`, {
          headers: { 'cf-connecting-ip': `${Math.random()}` },
        }),
        params: { accountId },
      });
    expect((await get('abc')).status).toBe(404);
    expect((await get('0')).status).toBe(404);
    expect((await get('399289886')).status).toBe(404);
    h.fail = true;
    const down = await get('399289886');
    expect(down.status).toBe(302);
    expect(down.headers.get('location')).toBe(staticCardImageFor('deadlock'));
  });
});

describe('the match card', () => {
  const board = (): MatchBoard => ({
    matchId: 154672750,
    startedAt: NOW,
    durationS: 1821,
    matchMode: 1,
    gameMode: 1,
    winningTeam: 1,
    teamBadges: [null, null],
    players: Array.from({ length: 12 }, (_, i) => ({
      accountId: 100 + i,
      name: i === 0 ? 'imduckies' : null,
      isStack: i === 0,
      team: i % 2,
      heroId: 13,
      level: 30,
      kills: i,
      deaths: 3,
      assists: 4,
      netWorth: 20_000 + i * 1000,
      lastHits: 100,
      denies: 4,
      playerDamage: 0,
      objDamage: 0,
      healing: 0,
      damageTaken: 0,
      accuracy: 0,
      mvpRank: i === 11 ? 1 : null,
      items: [],
      abandoned: false,
    })),
  });

  it('names the winning side and the stack’s result, and lists each side by souls', () => {
    const m = card.matchCardModel(board());
    expect(m.title).toBe('The Archmother took it');
    expect(m.line).toBe('Match 154672750. Unranked, 30:21 long.');
    expect(m.stackLine).toBe('The stack fell in this one.');
    expect(m.teams[0]!.players).toHaveLength(6);
    expect(m.teams[1]!.players[0]).toMatchObject({ name: 'Account 111', mvp: true, souls: '31K' });
    expect(m.teams[0]!.players.at(-1)).toMatchObject({ name: 'imduckies', isStack: true });
  });

  it('is a 404 for an id that is not a match', async () => {
    const res = await matchRoute.handlers.GET!({
      request: new Request('https://rmhstudios.com/api/og/deadlock-match/x', {
        headers: { 'cf-connecting-ip': `${Math.random()}` },
      }),
      params: { matchId: 'x' },
    });
    expect(res.status).toBe(404);
  });

  it('renders a 1200 by 630 PNG', async () => {
    const png = await card.renderDeadlockMatchCard(board());
    expect(png.subarray(1, 4).toString()).toBe('PNG');
    expect(png.readUInt32BE(16)).toBe(1200);
    expect(png.readUInt32BE(20)).toBe(630);
  }, 30000);
});

describe('the palette', () => {
  it('restates deadlock.css', () => {
    const css = readFileSync('features/deadlock/ui/deadlock.css', 'utf8');
    for (const [name, hex] of Object.entries(card.DEADLOCK_PALETTE)) {
      expect(css, name).toContain(`--dl-${name}: ${hex};`);
    }
  });
});
