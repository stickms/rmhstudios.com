/**
 * Where "Join" goes for a game night's live game: the lobby link when a code is posted, else the game itself.
 * Pure and client-safe; shared by the platform board and the member-night panel (s17-10).
 */
import { lobbyLink, lobbyPathLink } from '@/lib/lobby-link';

/** Games whose lobby is a route; every other game takes `?lobby=`. */
const PATH_LOBBIES: Record<string, (href: string, code: string) => string> = {
  rmhbox: (href, code) => `${href}/${code}`,
  altair: (href, code) => `${href}/multiplayer/${code}`,
};

export function joinHref(p: { gameId: string; href: string; lobbyCode: string | null }): string {
  if (!p.lobbyCode) return p.href;
  const path = PATH_LOBBIES[p.gameId];
  return (path ? lobbyPathLink(path(p.href, p.lobbyCode)) : lobbyLink(p.lobbyCode, p.href)) || p.href;
}
