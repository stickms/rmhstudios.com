import { readString, writeString } from '@/lib/core/persist';

/**
 * What the library pending page needs to know before the layout's loader answers, remembered from the last answer on
 * this device. Today: whether the member had any recent games, so the pending home page reserves the "Recent Games"
 * shelf only for a member who will get one (it used to draw eight covers for every member, and a member with no
 * recents then watched the whole shelf vanish and the catalog jump up ~300px).
 */
const RECENTS_KEY = 'rmh-games-has-recents';

export function rememberHasRecents(has: boolean): void {
  if (readString(RECENTS_KEY) !== (has ? '1' : '0')) writeString(RECENTS_KEY, has ? '1' : '0');
}

/** True unless the last answer on this device said the member has no recent games. */
export function expectRecents(): boolean {
  return readString(RECENTS_KEY) !== '0';
}

const FOLLOWS_KEY = 'rmh-games-follows-anyone';

/** Whether the member follows anyone whose play the Friends section can show (its last answer on this device). */
export function rememberFollowsAnyone(follows: boolean): void {
  if (readString(FOLLOWS_KEY) !== (follows ? '1' : '0')) writeString(FOLLOWS_KEY, follows ? '1' : '0');
}

/** True unless the last answer said the member follows nobody: the Friends section then draws no placeholder. */
export function expectFriends(): boolean {
  return readString(FOLLOWS_KEY) !== '0';
}
