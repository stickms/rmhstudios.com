/**
 * The daily briefing: DeepSeek Flash writes up the RMH Stack's day in Deadlock as a release from the RMH PMC
 * Department of Propaganda, in the voice of the site's own RMH PMC blog posts (owner, 2026-12-15: "in a pete hegseth
 * style voice and demeanor, calling them 'warriors'", then "even more Pete Hegseth style like the blog posts we have"):
 * a bottom line up front, short headed sections, deadpan escalation and no apologies. The owner asked for the page to
 * carry no AI label. The model only sees figures computed here and is told to use nothing else, so the numbers in a
 * briefing are the tracker's own. Server-only.
 *
 * The worker rewrites today's briefing after a sync that brought new games (at most once an hour), and yesterday's once
 * more if a late game landed after it was written, so the briefing follows the day as it is played.
 */
import { prisma } from '@/lib/prisma.server';
import { aiChat, isAITextConfigured } from '@/lib/ai/text.server';
import { getAssets, heroName, rankName } from './assets.server';
import { DEFAULT_MODE_WEIGHTS, impactInput, modeImpactBoard, type ModeInputs, type ModeWeights } from './impact';
import { cleanBriefing } from './briefing-format';
import { dayKey, impactMode, isMatchmade, summarize } from './stats';
import { loadLines, readImpactWeights, trackerTimeZone } from './store.server';
import type { Briefing, DeadlockAssets, MatchLine } from './types';

const REWRITE_AFTER_MS = 60 * 60 * 1000;

export interface MemberFacts {
  name: string;
  matches: number;
  wins: number;
  losses: number;
  kills: number;
  deaths: number;
  assists: number;
  kda: number;
  soulsPerMin: number;
  heroes: string[];
  bestGame: string | null;
  worstGame: string | null;
  /** Rank after the day's last ranked game, and the ranked points the day won or lost. */
  rankAfter: string | null;
  rankPoints: number;
  mvps: number;
  /** The day's impact rating against the other members who played (`impact.ts`), 50 the day's average. */
  impact: number;
  /** The day's Street Brawl games (a short 4v4 mode), apart from the figures above, which are 6v6 only. */
  streetBrawl: { games: number; wins: number; losses: number; kills: number; deaths: number; assists: number } | null;
}

export interface BriefingFacts {
  day: string;
  lastMatchAt: number;
  matches: number;
  wins: number;
  losses: number;
  members: MemberFacts[];
  /** Street Brawl games the stack played, counted apart from `matches`. */
  streetBrawlGames: number;
  partyGames: { players: string[]; won: boolean; heroes: string[] }[];
  standouts: Record<string, string>;
}

type Line = MatchLine & { accountId: number };

const fmt = (n: number, d = 1) => (Math.round(n * 10 ** d) / 10 ** d).toString();
const kda = (m: MatchLine) => (m.kills + m.assists) / Math.max(1, m.deaths);

/** The figures for one day. Pure apart from the asset lookup it is handed. */
export function buildFacts(
  day: string,
  lines: readonly Line[],
  names: ReadonlyMap<number, string>,
  assets: DeadlockAssets,
  weights: ModeWeights = DEFAULT_MODE_WEIGHTS,
): BriefingFacts | null {
  const today = lines.filter(isMatchmade);
  const brawl = lines.filter((m) => impactMode(m) === 'brawl');
  if (!today.length && !brawl.length) return null;
  const members: MemberFacts[] = [];
  const inputs = new Map<MemberFacts, ModeInputs>();
  for (const [accountId, name] of names) {
    const mine = today.filter((m) => m.accountId === accountId).sort((a, b) => a.startedAt - b.startedAt);
    const myBrawl = brawl.filter((m) => m.accountId === accountId);
    if (!mine.length && !myBrawl.length) continue;
    const s = summarize(mine);
    const b = myBrawl.length ? summarize(myBrawl) : null;
    const best = [...mine].sort((x, y) => kda(y) - kda(x))[0];
    const worst = [...mine].sort((x, y) => kda(x) - kda(y))[0];
    const describe = (m: MatchLine) =>
      `${heroName(assets, m.heroId)} ${m.kills}/${m.deaths}/${m.assists}, ${m.won ? 'won' : 'lost'}`;
    const ranked = mine.filter((m) => m.rankBadge);
    const facts: MemberFacts = {
      name,
      matches: s.matches,
      wins: s.wins,
      losses: s.losses,
      kills: s.kills,
      deaths: s.deaths,
      assists: s.assists,
      kda: Number(fmt(s.kda, 2)),
      soulsPerMin: Math.round(s.soulsPerMin),
      heroes: [...new Set(mine.map((m) => heroName(assets, m.heroId)))],
      bestGame: best ? describe(best) : null,
      worstGame: worst && mine.length > 1 ? describe(worst) : null,
      rankAfter: ranked.length ? rankName(assets, ranked[ranked.length - 1]!.rankBadge!) : null,
      rankPoints: s.rankDelta,
      mvps: s.mvps,
      impact: 50,
      streetBrawl: b
        ? { games: b.matches, wins: b.wins, losses: b.losses, kills: b.kills, deaths: b.deaths, assists: b.assists }
        : null,
    };
    members.push(facts);
    const byMode: ModeInputs = {};
    for (const mode of ['ranked', 'unranked', 'brawl'] as const) {
      const ofMode = (mode === 'brawl' ? myBrawl : mine).filter((m) => impactMode(m) === mode);
      if (ofMode.length) byMode[mode] = impactInput(summarize(ofMode));
    }
    inputs.set(facts, byMode);
  }
  const impact = modeImpactBoard(members, (f) => inputs.get(f)!, weights, 1);
  for (const line of impact) line.item.impact = line.rating;

  // Games two or more members played on the same side.
  const byMatch = new Map<number, Line[]>();
  for (const m of today) byMatch.set(m.matchId, [...(byMatch.get(m.matchId) ?? []), m]);
  const partyGames: BriefingFacts['partyGames'] = [];
  for (const group of byMatch.values()) {
    const sides = new Map<number, Line[]>();
    for (const m of group) sides.set(m.team, [...(sides.get(m.team) ?? []), m]);
    for (const side of sides.values()) {
      if (side.length < 2) continue;
      partyGames.push({
        players: side.map((m) => names.get(m.accountId) ?? String(m.accountId)),
        won: side[0]!.won,
        heroes: side.map((m) => heroName(assets, m.heroId)),
      });
    }
  }

  const standouts: Record<string, string> = {};
  // The day's leader, as the stack page's headline names it.
  if (impact.length > 1) {
    standouts[
      'led the day by impact (kills, assists, deaths, souls, damage, healing, objectives and wins together; ranked games count most, Street Brawl least)'
    ] = `${impact[0]!.item.name} (impact ${impact[0]!.rating})`;
  }
  const top = (pick: (f: MemberFacts) => number, min = 1) =>
    [...members].filter((f) => f.matches >= min).sort((a, b) => pick(b) - pick(a))[0];
  const most = (label: string, f: MemberFacts | undefined, value: (f: MemberFacts) => string) => {
    if (f) standouts[label] = `${f.name} (${value(f)})`;
  };
  most(
    'most kills',
    top((f) => f.kills),
    (f) => `${f.kills}`,
  );
  most(
    'most deaths',
    top((f) => f.deaths),
    (f) => `${f.deaths}`,
  );
  most(
    'most assists',
    top((f) => f.assists),
    (f) => `${f.assists}`,
  );
  most(
    'best KDA, 2+ games',
    top((f) => f.kda, 2),
    (f) => `${f.kda}`,
  );
  most(
    'most games',
    top((f) => f.matches),
    (f) => `${f.matches}`,
  );
  most(
    'most souls per minute',
    top((f) => f.soulsPerMin),
    (f) => `${f.soulsPerMin}`,
  );
  if (members.length > 1) {
    const worst = [...members].sort((a, b) => a.kda - b.kda)[0];
    most('lowest KDA', worst, (f) => `${f.kda}`);
  }

  const wins = members.reduce((n, f) => n + f.wins, 0);
  const losses = members.reduce((n, f) => n + f.losses, 0);
  return {
    day,
    lastMatchAt: Math.max(...today.map((m) => m.startedAt), ...brawl.map((m) => m.startedAt)),
    matches: byMatch.size,
    wins,
    losses,
    members,
    streetBrawlGames: new Set(brawl.map((m) => m.matchId)).size,
    partyGames,
    standouts,
  };
}

const SYSTEM = [
  'You are the RMH PMC Department of Propaganda. You write the daily Deadlock briefing on the RMH Stack, a group of',
  'friends who play Valve’s game Deadlock together, in the house style of the RMH PMC blog: a Pete Hegseth press',
  'briefing turned up to eleven. Fired-up, unapologetic, absolutely certain. Short declarative sentences. Fragments for',
  'effect ("Not wounded. Not arrested. Killed." becomes "Not traded. Not split. Taken."). Deadpan escalation: state the',
  'absurd as policy. The players are "warriors" or "warfighters"; the enemy team is "the enemy" or "the opposition".',
  'Stock lines to use, at most two or three a briefing: "maximum lethality, not tepid legality", "the warrior ethos",',
  '"no committees", "no apologies", "we do not do listening sessions", "accountability", "the standard", "this is the',
  'only accurate account of today". A loss is never a loss in the record: it is "a lesson", "a learning environment for',
  'the enemy" or "under review for its wording, not its spirit". Deaths are owned, loudly, then reframed as commitment.',
  'A bad game gets tough love ("Nine deaths is not the standard."); a great one gets lavish, absurd praise. The blog’s',
  'favourite move is a list that starts "Here is what we know about them" and justifies something ridiculous with four',
  'short bullet points; use it once, about the enemy team or a feed.',
  'Format, exactly: start with the line "## The bottom line", then 3 to 5 lines starting with "- " (one short claim',
  'each, the record first). Then 2 or 3 sections, each a line starting with "## " and a short title (for example',
  '"## The record", "## On the deaths", "## What happens now", "## To the warriors"), each followed by one or two short',
  'paragraphs or a "- " list. End with a one-line sign-off paragraph. Separate blocks with a blank line. No other',
  'markdown: no bold, no italics, no numbered lists, no emoji, no title line, no date line.',
  'Rules: use ONLY the figures in the facts JSON; never invent a number, hero, player, match or event. Refer to players',
  'by the names given. Keep every word about these games: no real-world politics, policy, news, wars, weapons, or real',
  'people other than the players, and never claim to be or quote any real person. No slurs, nothing hateful, nothing',
  'about real violence, PG-13 at most. 220 to 380 words.',
  'The figures are 6v6 games; "streetBrawl" is the short 4v4 Street Brawl mode, counted apart: a side show worth a',
  'line at most, never mixed into the 6v6 record.',
].join(' ');

export async function writeBriefingText(facts: BriefingFacts): Promise<string> {
  const text = await aiChat(SYSTEM, `Facts for ${facts.day}:\n${JSON.stringify(facts)}`, 900, 0.95);
  return cleanBriefing(text);
}

/** Write (or rewrite) the briefing for one day. Returns false when there is nothing to write about. */
export async function writeBriefing(day: string): Promise<boolean> {
  if (!isAITextConfigured()) return false;
  const tz = trackerTimeZone();
  // bounded: the RMH Stack, a list an admin keeps by hand (a handful of members)
  const members = await prisma.deadlockStackMember.findMany({
    select: { accountId: true, displayName: true, player: { select: { personaName: true } } },
  });
  if (!members.length) return false;
  const names = new Map(
    members.map((m) => [m.accountId, m.displayName ?? m.player.personaName ?? `Player ${m.accountId}`]),
  );
  // Two days back covers any day in the window whatever the offset.
  const since = Math.floor(Date.now() / 1000) - 3 * 86_400;
  const lines = (await loadLines([...names.keys()], since)).filter((m) => dayKey(m.startedAt, tz) === day);
  const [assets, weights] = await Promise.all([getAssets(), readImpactWeights()]);
  const facts = buildFacts(day, lines, names, assets, weights);
  if (!facts) return false;
  const body = await writeBriefingText(facts);
  if (!body) return false;
  const date = new Date(`${day}T00:00:00Z`);
  await prisma.deadlockBriefing.upsert({
    where: { day: date },
    create: { day: date, body, facts: facts as object },
    update: { body, facts: facts as object },
  });
  return true;
}

/**
 * After a sync: rewrite today's briefing if games were played since it was written (and it is over an hour old), and
 * yesterday's if a game started before midnight landed after it.
 */
export async function refreshBriefings(): Promise<string[]> {
  if (!isAITextConfigured()) return [];
  const tz = trackerTimeZone();
  const now = Math.floor(Date.now() / 1000);
  const days = [dayKey(now - 86_400, tz), dayKey(now, tz)];
  // bounded: the RMH Stack, a list an admin keeps by hand (a handful of members)
  const ids = (await prisma.deadlockStackMember.findMany({ select: { accountId: true } })).map((m) => m.accountId);
  if (!ids.length) return [];
  const lines = (await loadLines(ids, now - 3 * 86_400)).filter((m) => impactMode(m) !== null);
  const written: string[] = [];
  for (const day of days) {
    const dayLines = lines.filter((m) => dayKey(m.startedAt, tz) === day);
    if (!dayLines.length) continue;
    const latest = Math.max(...dayLines.map((m) => m.startedAt));
    const existing = await prisma.deadlockBriefing.findUnique({
      where: { day: new Date(`${day}T00:00:00Z`) },
      select: { facts: true, updatedAt: true },
    });
    const writtenThrough = (existing?.facts as { lastMatchAt?: number } | null)?.lastMatchAt ?? 0;
    const fresh =
      !existing || (latest > writtenThrough && Date.now() - existing.updatedAt.getTime() > REWRITE_AFTER_MS);
    if (!fresh) continue;
    try {
      if (await writeBriefing(day)) written.push(day);
    } catch (err) {
      console.warn('[deadlock] briefing failed', day, (err as Error).message);
    }
  }
  return written;
}

export async function recentBriefings(limit = 14): Promise<Briefing[]> {
  const rows = await prisma.deadlockBriefing.findMany({ orderBy: { day: 'desc' }, take: limit });
  return rows.map((r) => ({ day: r.day.toISOString().slice(0, 10), body: r.body, updatedAt: r.updatedAt.getTime() }));
}
