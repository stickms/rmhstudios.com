import { randomInt } from 'crypto';

export function generateRoomId(): string {
  const chars = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
  let id = '';
  for (let i = 0; i < 5; i++) {
    // A CSPRNG: room IDs and join codes are shown to players, and Math.random's outputs would leak its state.
    id += chars[randomInt(chars.length)];
  }
  return id;
}

export function getNextSeatIndex(room: {
  maxPlayers: number;
  players: ReadonlyMap<string, { seatIndex: number }>;
}): number {
  const taken = new Set(Array.from(room.players.values()).map((p) => p.seatIndex));
  for (let i = 0; i < room.maxPlayers; i++) {
    if (!taken.has(i)) return i;
  }
  return -1;
}
