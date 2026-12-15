/**
 * Steam identifiers in, a Deadlock account id out. Client-safe and pure.
 *
 * Deadlock (and the API the tracker reads) keys a player by the 32-bit Steam account id, the `N` of a SteamID3
 * `[U:1:N]`. People paste every other form too: a SteamID64 (`7656119…`), a profile link, or a custom (vanity) link.
 */

/** SteamID64 of account id 0 (individual account, public universe). */
export const STEAM64_BASE = 76561197960265728n;
const MAX_ACCOUNT_ID = 4294967295;

export type ParsedSteamInput =
  | { kind: 'account'; accountId: number }
  | { kind: 'vanity'; vanity: string }
  | { kind: 'name'; query: string }
  | { kind: 'empty' };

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

/**
 * Read whatever was typed into the lookup box. Numbers are an account id or a SteamID64, links are read for either,
 * `[U:1:N]` is a SteamID3, `/id/<name>` is a vanity link, and anything else is a name to search for.
 */
export function parseSteamInput(raw: string): ParsedSteamInput {
  const input = raw.trim();
  if (!input) return { kind: 'empty' };

  const id3 = input.match(/^\[?U:1:(\d{1,10})\]?$/i);
  if (id3) {
    const n = Number(id3[1]);
    return isAccountId(n) ? { kind: 'account', accountId: n } : { kind: 'name', query: input };
  }

  const profile = input.match(/steamcommunity\.com\/profiles\/(\d{17})/i);
  if (profile) {
    const n = steam64ToAccountId(profile[1]!);
    if (n) return { kind: 'account', accountId: n };
  }

  const vanity = input.match(/steamcommunity\.com\/id\/([A-Za-z0-9_-]{2,32})/i);
  if (vanity) return { kind: 'vanity', vanity: vanity[1]! };

  // A tracker link of ours or anyone's that ends in the account id (…/deadlock/player/123456).
  const trailing = input.match(/\/(\d{1,17})\/?$/);
  if (/^https?:\/\//i.test(input) && trailing) return parseSteamInput(trailing[1]!);

  if (/^\d{17}$/.test(input)) {
    const n = steam64ToAccountId(input);
    if (n) return { kind: 'account', accountId: n };
  }
  if (/^\d{1,10}$/.test(input)) {
    const n = Number(input);
    if (isAccountId(n)) return { kind: 'account', accountId: n };
  }
  return { kind: 'name', query: input.slice(0, 64) };
}
