/**
 * The Steam Web API and Steam's public profile pages, for any feature that needs to know who a Steam account is.
 * Server-only. Pure id parsing is `./ids` (client-safe); sign-in with Steam is `lib/auth/steam.server.ts`.
 *
 * - `getPlayerSummaries`: names, avatars, profile links and countries, up to 100 accounts a call (`STEAM_API_KEY`).
 * - `resolveVanityUrl`: a custom profile name to its account, with the key, else from the public profile XML.
 * - `resolveSteamAccount`: anything a person pastes (every id form, links, a custom name) to one account id.
 *
 * The key travels in the query string, so no URL is ever logged, thrown or returned: errors name the method and the
 * status only. Requests go only to `api.steampowered.com` and `steamcommunity.com`; the one user-supplied part, a
 * custom profile name, is held to Steam's own pattern (`VANITY_RE`) before it is put in a path.
 */
import { orFallback } from '@/lib/errors/settle';
import { accountIdToSteam64, parseSteamId, steam64ToAccountId, VANITY_RE, type SteamIdForm } from './ids';

const STEAM_API = 'https://api.steampowered.com';
/** Identifies the client without saying who runs it. */
const USER_AGENT = 'rmh-steam/1.0';
const TIMEOUT_MS = 10_000;

export class SteamApiError extends Error {
  constructor(
    message: string,
    readonly status: number | null,
  ) {
    super(message);
    this.name = 'SteamApiError';
  }
}

/** The site's Steam Web API key, or undefined when it has none. */
export function steamApiKey(): string | undefined {
  return process.env.STEAM_API_KEY?.trim() || undefined;
}

type Row = Record<string, unknown>;
const str = (v: unknown): string | null => (typeof v === 'string' && v.length > 0 ? v : null);
const rows = (v: unknown): Row[] => (Array.isArray(v) ? (v.filter((r) => r && typeof r === 'object') as Row[]) : []);

/** Read one Steam Web API method. The key is in the URL, so nothing here logs or rethrows the URL. */
async function steamJson(method: string, params: Record<string, string>, key: string): Promise<unknown> {
  const url = new URL(`${STEAM_API}/${method}`);
  url.searchParams.set('key', key);
  for (const [k, v] of Object.entries(params)) url.searchParams.set(k, v);
  let res: Response;
  try {
    res = await fetch(url, {
      headers: { 'User-Agent': USER_AGENT, Accept: 'application/json' },
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
  } catch (err) {
    throw new SteamApiError(`steam web api unreachable: ${(err as Error).name}`, null);
  }
  if (!res.ok) {
    if (res.body) await orFallback(res.body.cancel(), undefined, { source: 'steam:cancel' });
    throw new SteamApiError(`steam web api ${res.status}`, res.status);
  }
  return res.json();
}

export interface SteamPlayerSummary {
  accountId: number;
  steamId64: string;
  personaName: string | null;
  /** The largest avatar Steam gives (184 px), else a smaller one. */
  avatar: string | null;
  profileUrl: string | null;
  countryCode: string | null;
  /** 1 private, 3 public: a private profile still has a name and picture. */
  visibility: number | null;
}

/**
 * `GetPlayerSummaries` by account id, 100 at a time. Throws `SteamApiError` without a key or when Steam fails; an
 * account Steam does not know is absent from the map.
 */
export async function getPlayerSummaries(accountIds: readonly number[]): Promise<Map<number, SteamPlayerSummary>> {
  const key = steamApiKey();
  if (!key) throw new SteamApiError('no steam api key', null);
  const out = new Map<number, SteamPlayerSummary>();
  for (let i = 0; i < accountIds.length; i += 100) {
    const chunk = accountIds.slice(i, i + 100);
    const data = (await steamJson(
      'ISteamUser/GetPlayerSummaries/v2/',
      { steamids: chunk.map(accountIdToSteam64).join(',') },
      key,
    )) as { response?: { players?: unknown } };
    for (const r of rows(data.response?.players)) {
      const steamId64 = String(r.steamid ?? '');
      const accountId = steam64ToAccountId(steamId64);
      if (!accountId) continue;
      out.set(accountId, {
        accountId,
        steamId64,
        personaName: str(r.personaname),
        avatar: str(r.avatarfull) ?? str(r.avatarmedium) ?? str(r.avatar),
        profileUrl: str(r.profileurl),
        countryCode: str(r.loccountrycode),
        visibility: typeof r.communityvisibilitystate === 'number' ? r.communityvisibilitystate : null,
      });
    }
  }
  return out;
}

/**
 * A custom profile name (`steamcommunity.com/id/<name>`) to its account id, or null when no profile has it. Asks the
 * Web API with the key; without one, or when the API is down, reads the profile's public XML.
 */
export async function resolveVanityUrl(vanity: string): Promise<number | null> {
  if (!VANITY_RE.test(vanity)) return null;
  const key = steamApiKey();
  if (key) {
    const data = (await orFallback(steamJson('ISteamUser/ResolveVanityURL/v1/', { vanityurl: vanity }, key), null, {
      source: 'steam:vanity',
    })) as { response?: { success?: number; steamid?: string } } | null;
    if (data?.response?.success === 1 && data.response.steamid) return steam64ToAccountId(data.response.steamid);
    if (data?.response?.success === 42) return null; // Steam's "no match"
  }
  try {
    const res = await fetch(`https://steamcommunity.com/id/${encodeURIComponent(vanity)}/?xml=1`, {
      headers: { 'User-Agent': USER_AGENT },
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
    if (!res.ok) return null;
    const xml = (await res.text()).slice(0, 20_000);
    const id64 = xml.match(/<steamID64>(\d{17})<\/steamID64>/)?.[1];
    return id64 ? steam64ToAccountId(id64) : null;
  } catch (err) {
    console.warn('[steam] profile xml unreachable:', (err as Error).name);
    return null;
  }
}

export interface ResolvedSteamAccount {
  accountId: number;
  steamId64: string;
  /** How the input named the account: one of the id forms, or a custom profile name Steam resolved. */
  via: SteamIdForm | 'vanity';
}

/**
 * Anything a person pastes to one account: every id form and link `parseSteamId` reads, a custom profile link, and,
 * unless `bareNames` is false, a bare word tried as a custom profile name. Null when nothing matches.
 */
export async function resolveSteamAccount(
  input: string,
  opts: { bareNames?: boolean } = {},
): Promise<ResolvedSteamAccount | null> {
  const parsed = parseSteamId(input);
  if (parsed.kind === 'account') {
    return { accountId: parsed.accountId, steamId64: accountIdToSteam64(parsed.accountId), via: parsed.via };
  }
  const vanity =
    parsed.kind === 'vanity'
      ? parsed.vanity
      : parsed.kind === 'name' && opts.bareNames !== false
        ? parsed.vanity
        : null;
  if (!vanity) return null;
  const accountId = await resolveVanityUrl(vanity);
  return accountId ? { accountId, steamId64: accountIdToSteam64(accountId), via: 'vanity' } : null;
}
