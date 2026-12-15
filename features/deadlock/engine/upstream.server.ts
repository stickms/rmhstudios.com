/**
 * The community Deadlock API (https://api.deadlock-api.com, open, no key) and Steam itself, read by the tracker's
 * worker and its lookups. Names, avatars, profile links and countries come from the Steam Web API
 * (`ISteamUser/GetPlayerSummaries`, with the site's `STEAM_API_KEY`) when the key is set: the community API's copy of
 * Steam profiles is a mirror that lags and misses accounts, so a member could show no picture. Without the key, or
 * for an account Steam does not answer for, the community API's copy stands in. Server-only.
 *
 * Every call is a fixed host the tracker chose, so plain `fetch` with a deadline is enough; the only caller-supplied
 * parts are numeric ids and an escaped search string or vanity name. Responses are read defensively: the API is a
 * community project, so a field that is missing or the wrong type becomes a zero or a null rather than an exception.
 */
import type { HeroAggregate } from './stats';
import type { DeadlockAssets, HeroAsset, ItemAsset, MatchDetails, MatchLine, RankAsset } from './types';
import { accountIdToSteam64, steam64ToAccountId } from './ids';
import { orFallback } from '@/lib/errors/settle';

const API = process.env.DEADLOCK_API_BASE_URL?.trim() || 'https://api.deadlock-api.com';
/** Identifies the client without saying who runs it. */
const HEADERS = { 'User-Agent': 'rmh-deadlock-tracker/1.0', Accept: 'application/json' };

export class UpstreamError extends Error {
  constructor(
    message: string,
    readonly status: number | null,
  ) {
    super(message);
    this.name = 'UpstreamError';
  }
}

async function getJson<T>(path: string, timeoutMs = 20_000): Promise<T> {
  let res: Response;
  try {
    res = await fetch(`${API}${path}`, { headers: HEADERS, signal: AbortSignal.timeout(timeoutMs) });
  } catch (err) {
    throw new UpstreamError(`deadlock-api unreachable: ${(err as Error).name}`, null);
  }
  if (res.status === 404) throw new UpstreamError('not found', 404);
  if (!res.ok) {
    if (res.body) await orFallback(res.body.cancel(), undefined, { source: 'deadlock:upstream-cancel' });
    throw new UpstreamError(`deadlock-api ${res.status}`, res.status);
  }
  return (await res.json()) as T;
}

type Row = Record<string, unknown>;
const num = (v: unknown, fallback = 0): number => (typeof v === 'number' && Number.isFinite(v) ? v : fallback);
const numOrNull = (v: unknown): number | null => (typeof v === 'number' && Number.isFinite(v) ? v : null);
const str = (v: unknown): string | null => (typeof v === 'string' && v.length > 0 ? v : null);
const rows = (v: unknown): Row[] => (Array.isArray(v) ? (v.filter((r) => r && typeof r === 'object') as Row[]) : []);
const ids = (accountIds: readonly number[]) => accountIds.map((id) => `account_ids=${id}`).join('&');

/** One `PlayerMatchHistoryEntry` as a match line. */
export function toMatchLine(r: Row): MatchLine | null {
  const matchId = num(r.match_id);
  if (!matchId) return null;
  const team = num(r.player_team);
  return {
    matchId,
    heroId: num(r.hero_id),
    startedAt: num(r.start_time),
    durationS: num(r.match_duration_s),
    gameMode: num(r.game_mode),
    matchMode: num(r.match_mode),
    team,
    won: num(r.match_result, -1) === team,
    kills: num(r.player_kills),
    deaths: num(r.player_deaths),
    assists: num(r.player_assists),
    netWorth: num(r.net_worth),
    lastHits: num(r.last_hits),
    denies: num(r.denies),
    heroLevel: num(r.hero_level),
    abandonedS: numOrNull(r.abandoned_time_s) || null,
    rankBadge: numOrNull(r.ranked_display_badge) || null,
    rankDelta: numOrNull(r.ranked_delta),
    details: null,
  };
}

export async function fetchMatchHistory(accountId: number): Promise<MatchLine[]> {
  const data = await getJson<unknown>(`/v1/players/${accountId}/match-history`, 45_000);
  return rows(data)
    .map(toMatchLine)
    .filter((m): m is MatchLine => m !== null);
}

export async function fetchRanks(accountIds: readonly number[]): Promise<Map<number, number>> {
  const out = new Map<number, number>();
  if (!accountIds.length) return out;
  for (const r of rows(await getJson<unknown>(`/v1/players/rank?${ids(accountIds)}`))) {
    out.set(num(r.account_id), num(r.badge));
  }
  return out;
}

export interface SteamProfile {
  accountId: number;
  personaName: string | null;
  avatar: string | null;
  profileUrl: string | null;
  countryCode: string | null;
  matchesLast30d: number | null;
}

function toProfile(r: Row): SteamProfile {
  return {
    accountId: num(r.account_id),
    personaName: str(r.personaname),
    avatar: str(r.avatarfull) ?? str(r.avatarmedium) ?? str(r.avatar),
    profileUrl: str(r.profileurl),
    countryCode: str(r.countrycode),
    matchesLast30d: numOrNull(r.matches_played_last_30d),
  };
}

/** The Steam Web API key (the one Steam sign-in uses), or undefined when the site has none. */
const steamKey = (): string | undefined => process.env.STEAM_API_KEY?.trim() || undefined;
const STEAM_API = 'https://api.steampowered.com';

/** Read one Steam Web API method. The key is in the URL, so nothing here logs or rethrows the URL. */
async function steamJson(method: string, params: Record<string, string>, key: string): Promise<unknown> {
  const url = new URL(`${STEAM_API}/${method}`);
  url.searchParams.set('key', key);
  for (const [k, v] of Object.entries(params)) url.searchParams.set(k, v);
  let res: Response;
  try {
    res = await fetch(url, { headers: HEADERS, signal: AbortSignal.timeout(10_000) });
  } catch (err) {
    throw new UpstreamError(`steam web api unreachable: ${(err as Error).name}`, null);
  }
  if (!res.ok) {
    if (res.body) await orFallback(res.body.cancel(), undefined, { source: 'deadlock:steam-cancel' });
    throw new UpstreamError(`steam web api ${res.status}`, res.status);
  }
  return res.json();
}

/** `GetPlayerSummaries` for up to 100 accounts at a time. Private profiles still give a name and picture. */
async function steamSummaries(accountIds: readonly number[], key: string): Promise<Map<number, SteamProfile>> {
  const out = new Map<number, SteamProfile>();
  for (let i = 0; i < accountIds.length; i += 100) {
    const chunk = accountIds.slice(i, i + 100);
    const data = (await steamJson(
      'ISteamUser/GetPlayerSummaries/v2/',
      { steamids: chunk.map(accountIdToSteam64).join(',') },
      key,
    )) as { response?: { players?: unknown } };
    for (const r of rows(data.response?.players)) {
      const id = steam64ToAccountId(String(r.steamid ?? ''));
      if (!id) continue;
      out.set(id, {
        accountId: id,
        personaName: str(r.personaname),
        avatar: str(r.avatarfull) ?? str(r.avatarmedium) ?? str(r.avatar),
        profileUrl: str(r.profileurl),
        countryCode: str(r.loccountrycode),
        matchesLast30d: null,
      });
    }
  }
  return out;
}

async function communityProfiles(accountIds: readonly number[]): Promise<Map<number, SteamProfile>> {
  const out = new Map<number, SteamProfile>();
  for (let i = 0; i < accountIds.length; i += 100) {
    const chunk = accountIds.slice(i, i + 100);
    for (const r of rows(await getJson<unknown>(`/v1/players/steam?${ids(chunk)}`))) {
      const p = toProfile(r);
      out.set(p.accountId, p);
    }
  }
  return out;
}

/**
 * Steam profiles by account id: Steam's own answer when the key is set, the community API's copy for whatever Steam
 * did not answer (or for everything, without a key or while Steam is down).
 */
export async function fetchSteamProfiles(accountIds: readonly number[]): Promise<Map<number, SteamProfile>> {
  const key = steamKey();
  const steam = key
    ? await orFallback(steamSummaries(accountIds, key), new Map<number, SteamProfile>(), {
        source: 'deadlock:steam-summaries',
      })
    : new Map<number, SteamProfile>();
  const missing = accountIds.filter((id) => !steam.get(id)?.avatar);
  if (!missing.length) return steam;
  const community = steam.size
    ? await orFallback(communityProfiles(missing), new Map<number, SteamProfile>(), {
        source: 'deadlock:community-profiles',
      })
    : await communityProfiles(missing);
  for (const [id, p] of community) {
    const own = steam.get(id);
    steam.set(id, own ? { ...p, ...own, avatar: own.avatar ?? p.avatar, matchesLast30d: p.matchesLast30d } : p);
  }
  return steam;
}

export async function searchSteam(query: string, limit = 12): Promise<SteamProfile[]> {
  const q = encodeURIComponent(query.slice(0, 64));
  const data = await getJson<unknown>(
    `/v1/players/steam-search?search_query=${q}&limit=${limit}&min_matches_played_last_30d=0`,
  );
  return rows(data).map(toProfile);
}

export async function fetchHeroStats(accountIds: readonly number[]): Promise<Map<number, HeroAggregate[]>> {
  const out = new Map<number, HeroAggregate[]>();
  if (!accountIds.length) return out;
  for (const r of rows(await getJson<unknown>(`/v1/players/hero-stats?${ids(accountIds)}`, 45_000))) {
    const id = num(r.account_id);
    const list = out.get(id) ?? [];
    list.push({
      heroId: num(r.hero_id),
      damagePerMin: num(r.damage_per_min),
      accuracy: num(r.accuracy),
      critRate: num(r.crit_shot_rate),
      objDamagePerMin: num(r.obj_damage_per_min),
      damageMitigatedPerMin: num(r.damage_mitigated_per_min),
    });
    out.set(id, list);
  }
  return out;
}

export interface MateAggregate {
  mateId: number;
  matches: number;
  wins: number;
}

export async function fetchMateStats(accountId: number, limit = 12): Promise<MateAggregate[]> {
  const data = await getJson<unknown>(`/v1/players/${accountId}/mate-stats?min_matches_played=3`, 45_000);
  return rows(data)
    .map((r) => ({ mateId: num(r.mate_id), matches: num(r.matches_played), wins: num(r.wins) }))
    .filter((m) => m.mateId > 0)
    .sort((a, b) => b.matches - a.matches)
    .slice(0, limit);
}

/** A custom profile link's name to its account id: the Steam Web API with the key, Steam's public profile XML without. */
export async function resolveVanity(vanity: string): Promise<number | null> {
  if (!/^[A-Za-z0-9_-]{2,32}$/.test(vanity)) return null;
  const key = steamKey();
  if (key) {
    const data = (await orFallback(steamJson('ISteamUser/ResolveVanityURL/v1/', { vanityurl: vanity }, key), null, {
      source: 'deadlock:steam-vanity',
    })) as { response?: { success?: number; steamid?: string } } | null;
    if (data?.response?.success === 1 && data.response.steamid) return steam64ToAccountId(data.response.steamid);
    if (data?.response?.success === 42) return null; // Steam's "no match"
  }
  try {
    const res = await fetch(`https://steamcommunity.com/id/${vanity}/?xml=1`, {
      headers: { 'User-Agent': HEADERS['User-Agent'] },
      signal: AbortSignal.timeout(10_000),
    });
    if (!res.ok) return null;
    const xml = (await res.text()).slice(0, 20_000);
    const id64 = xml.match(/<steamID64>(\d{17})<\/steamID64>/)?.[1];
    return id64 ? steam64ToAccountId(id64) : null;
  } catch {
    return null;
  }
}

/* ------------------------------------------------------------------ */
/*  Match metadata                                                     */
/* ------------------------------------------------------------------ */

export interface MetadataPlayer {
  accountId: number;
  team: number;
  heroId: number;
  level: number;
  kills: number;
  deaths: number;
  assists: number;
  netWorth: number;
  lastHits: number;
  denies: number;
  abandoned: boolean;
  details: MatchDetails;
}

export interface MatchMetadata {
  matchId: number;
  startedAt: number;
  durationS: number;
  gameMode: number;
  matchMode: number;
  winningTeam: number;
  teamBadges: [number | null, number | null];
  players: MetadataPlayer[];
}

export function parseMetadata(raw: unknown): MatchMetadata | null {
  const info = (raw as { match_info?: Row } | null)?.match_info;
  if (!info || typeof info !== 'object') return null;
  const teamBadges: [number | null, number | null] = [
    numOrNull(info.average_badge_team0) || null,
    numOrNull(info.average_badge_team1) || null,
  ];
  const players = rows(info.players).map((p): MetadataPlayer => {
    const team = num(p.team);
    const stats = rows(p.stats);
    const last = stats[stats.length - 1] ?? {};
    const items = rows(p.items)
      .filter((it) => num(it.sold_time_s) === 0 && num(it.item_id) > 0)
      .map((it) => num(it.item_id));
    const mvp = numOrNull(p.mvp_rank);
    return {
      accountId: num(p.account_id),
      team,
      heroId: num(p.hero_id),
      level: num(p.level),
      kills: num(p.kills),
      deaths: num(p.deaths),
      assists: num(p.assists),
      netWorth: num(p.net_worth),
      lastHits: num(p.last_hits),
      denies: num(p.denies),
      abandoned: num(p.abandon_match_time_s) > 0,
      details: {
        playerDamage: num(last.player_damage),
        damageTaken: num(last.player_damage_taken),
        healing: num(last.player_healing),
        objDamage: num(last.boss_damage),
        creepDamage: num(last.creep_damage),
        neutralDamage: num(last.neutral_damage),
        shotsHit: num(last.shots_hit),
        shotsMissed: num(last.shots_missed),
        heroBulletsHit: num(last.hero_bullets_hit),
        heroBulletsCrit: num(last.hero_bullets_hit_crit),
        mvpRank: mvp && mvp > 0 ? mvp : null,
        // Upgrades are bought in steps; the same id appears once per step. Keep one of each, in purchase order.
        items: [...new Set(items)],
        teamBadge: teamBadges[team === 1 ? 1 : 0] ?? null,
      },
    };
  });
  return {
    matchId: num(info.match_id),
    startedAt: num(info.start_time),
    durationS: num(info.duration_s),
    gameMode: num(info.game_mode),
    matchMode: num(info.match_mode),
    winningTeam: num(info.winning_team),
    teamBadges,
    players,
  };
}

export async function fetchMatchMetadata(matchId: number): Promise<MatchMetadata | null> {
  return parseMetadata(await getJson<unknown>(`/v1/matches/${matchId}/metadata`, 45_000));
}

/* ------------------------------------------------------------------ */
/*  Assets (heroes, ranks, items)                                      */
/* ------------------------------------------------------------------ */

/** Raw upstream picture URLs; `assets.server.ts` turns them into the tracker's own proxied URLs. */
export async function fetchAssets(): Promise<DeadlockAssets> {
  const [heroesRaw, ranksRaw, itemsRaw] = await Promise.all([
    getJson<unknown>('/v1/assets/heroes?only_active=true', 30_000),
    getJson<unknown>('/v1/assets/ranks', 30_000),
    getJson<unknown>('/v1/assets/items/by-type/upgrade', 45_000),
  ]);
  const heroes: Record<number, HeroAsset> = {};
  for (const h of rows(heroesRaw)) {
    const images = (h.images ?? {}) as Row;
    const id = num(h.id);
    if (!id) continue;
    heroes[id] = {
      id,
      name: str(h.name) ?? `Hero ${id}`,
      small: str(images.icon_image_small_webp) ?? str(images.icon_image_small),
      card: str(images.icon_hero_card_webp) ?? str(images.icon_hero_card),
      bg: null,
      nameArt: null,
    };
  }
  const ranks: RankAsset[] = rows(ranksRaw)
    .map((r) => {
      const images = (r.images ?? {}) as Row;
      return {
        tier: num(r.tier),
        name: str(r.name) ?? `Tier ${num(r.tier)}`,
        color: str(r.color) ?? '#7c7c7c',
        images: [0, 1, 2, 3, 4, 5, 6].map((sub) =>
          sub === 0
            ? (str(images.large_webp) ?? str(images.large))
            : (str(images[`large_subrank${sub}_webp`]) ?? str(images[`large_subrank${sub}`])),
        ),
      };
    })
    .sort((a, b) => a.tier - b.tier);
  const items: Record<number, ItemAsset> = {};
  for (const it of rows(itemsRaw)) {
    const id = num(it.id);
    if (!id) continue;
    items[id] = {
      id,
      name: str(it.name) ?? '',
      image: str(it.shop_image_webp) ?? str(it.image_webp) ?? str(it.image),
      slot: str(it.item_slot_type),
      tier: numOrNull(it.item_tier),
      cost: numOrNull(it.cost),
    };
  }
  return { heroes, ranks, items };
}
