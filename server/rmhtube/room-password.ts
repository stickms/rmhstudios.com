/**
 * Guesses at a password-locked watch room.
 *
 * The join check used to be `room.settings.password !== payload.password` behind only the per-socket
 * `rmhtube:room:join` bucket (10 a minute), which a new socket resets, and public locked rooms are listed by
 * browse. Every attempt now goes through the hubs' shared `PasswordGuard`
 * (server/socket-server/p2p/room-password.ts, also used by Hearthworks): attempts are counted per account and
 * room (survives reconnects), per socket and per room, and the compare is a salted scrypt hash checked with
 * `timingSafeEqual`, so its time says nothing about how much of a guess was right. A right password gives the
 * account its attempts back.
 *
 * Storage is unchanged here: the room's password is still kept as written (hashing it at rest needs the
 * settings panel to stop showing the current value, and the stored rows migrated).
 *
 * NOTE: server code imports `lib/` RELATIVELY — server/CLAUDE.md gotcha 7.
 */

import { makeLock, PasswordGuard, type GuessVerdict } from '../socket-server/p2p/room-password';

// Per account+room 5, per socket 10, per room 300 in 5 minutes. The room bucket is wider than Hearthworks'
// (120): it counts right answers too, and a watch room takes up to 50 members who each enter it once.
const guard = new PasswordGuard({
  perAccount: 5,
  perSocket: 10,
  perRoom: 300,
  windowMs: 5 * 60_000,
});

/** Try `candidate` against the room's password. Spends the counters before comparing. */
export function tryRoomPassword(
  password: string,
  candidate: string | undefined,
  who: {
    roomId: string;
    userId: string;
    socketId: string;
  },
): GuessVerdict {
  return guard.attempt(makeLock(password), typeof candidate === 'string' ? candidate : '', {
    roomCode: who.roomId,
    userId: who.userId,
    socketId: who.socketId,
  });
}

/** A socket disconnected: drop its counters (the per-account ones stay). */
export function forgetPasswordSocket(socketId: string): void {
  guard.forgetSocket(socketId);
}

/** A room closed: drop its room-wide counter. */
export function forgetPasswordRoom(roomId: string): void {
  guard.forgetRoom(roomId);
}

/** Test seam. */
export function resetRoomPasswordGuardForTests(): void {
  guard.reset();
}
