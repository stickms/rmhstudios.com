/**
 * Steam identifiers: every form people paste, read to one 32-bit account id. Client-safe and pure; the server half
 * (custom profile names, profiles from the Steam Web API) is `web-api.server.ts` beside this file.
 *
 * One account has many spellings. The account id `N` is the number Steam and its games key a player by:
 *
 *   N                                    the account id itself, also Steam's "friend code" in Add a Friend
 *   7656119xxxxxxxxxx                    SteamID64 = N + 76561197960265728 (individual account, public universe)
 *   [U:1:N] or U:1:N                     SteamID3
 *   STEAM_X:Y:Z                          legacy SteamID2, where N = 2Z + Y (X is the universe and is ignored)
 *   steamcommunity.com/profiles/<id64>   a profile link (also `steam://url/SteamIDPage/<id64>`)
 *   steamcommunity.com/miniprofile/N     the hover card's link
 *   s.team/p/xxxx-xxxx                   a quick-invite link: N in hex, written with the letters `bcdfghjkmnpqrtvw`
 *   steamcommunity.com/id/<name>         a custom (vanity) link: only Steam can turn <name> into an id
 *
 * A bare word could be a custom profile name or a display name; `parseSteamId` says which it might be and leaves the
 * asking to the server.
 */

/** SteamID64 of account id 0 (individual account, public universe). */
export const STEAM64_BASE = 76561197960265728n;
export const MAX_ACCOUNT_ID = 4294967295;
/** Steam's own rule for a custom profile name: 2 to 32 letters, digits, `_` or `-`. */
export const VANITY_RE = /^[A-Za-z0-9_-]{2,32}$/;
const INVITE_ALPHABET = 'bcdfghjkmnpqrtvw';

export type ParsedSteamId =
  /** A definite account: `via` names the form it was written in. */
  | { kind: 'account'; accountId: number; via: SteamIdForm }
  /** A custom profile link: needs Steam to resolve. */
  | { kind: 'vanity'; vanity: string }
  /** Free text. `vanity` is set when it could also be a custom profile name, worth asking Steam about. */
  | { kind: 'name'; query: string; vanity: string | null }
  | { kind: 'empty' };

export type SteamIdForm = 'account' | 'steam64' | 'steam3' | 'steam2' | 'profile-link' | 'invite-link';

export function isAccountId(n: number): boolean {
  return Number.isInteger(n) && n > 0 && n <= MAX_ACCOUNT_ID;
}

/** SteamID64 (as a decimal string) to the account id, or null when it is not an individual account's id. */
export function steam64ToAccountId(id64: string): number | null {
  if (!/^\d{17}$/.test(id64)) return null;
  const n = BigInt(id64) - STEAM64_BASE;
  if (n <= 0n || n > BigInt(MAX_ACCOUNT_ID)) return null;
  return Number(n);
}

export function accountIdToSteam64(accountId: number): string {
  return (BigInt(accountId) + STEAM64_BASE).toString();
}

export function accountIdToSteam3(accountId: number): string {
  return `[U:1:${accountId}]`;
}

/** The legacy SteamID2 spelling, universe 1 (`STEAM_1:Y:Z`). */
export function accountIdToSteam2(accountId: number): string {
  return `STEAM_1:${accountId % 2}:${Math.floor(accountId / 2)}`;
}

export function profileUrlFor(accountId: number): string {
  return `https://steamcommunity.com/profiles/${accountIdToSteam64(accountId)}`;
}

/** A quick-invite code (`s.team/p/<code>`) to the account id: hex digits written with Steam's sixteen letters. */
export function inviteCodeToAccountId(code: string): number | null {
  const letters = code.toLowerCase().replace(/-/g, '');
  if (!/^[bcdfghjkmnpqrtvw]{1,8}$/.test(letters)) return null;
  let n = 0;
  for (const ch of letters) n = n * 16 + INVITE_ALPHABET.indexOf(ch);
  return isAccountId(n) ? n : null;
}

export function accountIdToInviteCode(accountId: number): string {
  const letters = accountId
    .toString(16)
    .split('')
    .map((d) => INVITE_ALPHABET[parseInt(d, 16)])
    .join('');
  return letters.length > 4 ? `${letters.slice(0, letters.length - 4)}-${letters.slice(-4)}` : letters;
}

function account(n: number | null, via: SteamIdForm): ParsedSteamId | null {
  return n !== null && isAccountId(n) ? { kind: 'account', accountId: n, via } : null;
}

/**
 * Read whatever was typed or pasted. Links, ids in any of the forms above, a custom profile link, or free text (a
 * name to search for, which may also be a custom profile name).
 */
export function parseSteamId(raw: string): ParsedSteamId {
  const input = raw.trim();
  if (!input) return { kind: 'empty' };

  const id3 = input.match(/^\[?U:1:(\d{1,10})\]?$/i);
  if (id3) return account(Number(id3[1]), 'steam3') ?? { kind: 'name', query: input.slice(0, 64), vanity: null };

  const id2 = input.match(/^STEAM_[0-5]:([01]):(\d{1,10})$/i);
  if (id2) {
    return (
      account(Number(id2[2]) * 2 + Number(id2[1]), 'steam2') ?? {
        kind: 'name',
        query: input.slice(0, 64),
        vanity: null,
      }
    );
  }

  const profile = input.match(/(?:steamcommunity\.com\/profiles|SteamIDPage)\/(\d{17})(?:[/?#]|$)/i);
  if (profile) {
    const hit = account(steam64ToAccountId(profile[1]!), 'profile-link');
    if (hit) return hit;
  }

  const mini = input.match(/steamcommunity\.com\/miniprofile\/(\d{1,10})(?:[/?#]|$)/i);
  if (mini) {
    const hit = account(Number(mini[1]), 'profile-link');
    if (hit) return hit;
  }

  const invite = input.match(/s\.team\/p\/([a-z-]{1,12})(?:[/?#]|$)/i);
  if (invite) {
    const hit = account(inviteCodeToAccountId(invite[1]!), 'invite-link');
    if (hit) return hit;
  }

  const vanity = input.match(/steamcommunity\.com\/id\/([A-Za-z0-9_-]{2,32})(?:[/?#]|$)/i);
  if (vanity) return { kind: 'vanity', vanity: vanity[1]! };

  // Anyone's link that ends in an id (a tracker's /player/123456): read the id.
  const trailing = input.match(/\/(\d{1,17})\/?$/);
  if (/^https?:\/\//i.test(input) && trailing) return parseSteamId(trailing[1]!);

  if (/^\d{17}$/.test(input)) {
    const hit = account(steam64ToAccountId(input), 'steam64');
    if (hit) return hit;
  }
  if (/^\d{1,10}$/.test(input)) {
    const hit = account(Number(input), 'account');
    if (hit) return hit;
  }
  const query = input.slice(0, 64);
  return { kind: 'name', query, vanity: VANITY_RE.test(input) ? input : null };
}
