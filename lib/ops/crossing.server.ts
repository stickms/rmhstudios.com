/**
 * Asks the crossing of the hosted worlds (`web-rs/crates/crossing`, docs/hosted-worlds.md) for its numbers, for the
 * minute's metrics. It runs on the machine's own network, so a container reaches it at the host's address. It answers
 * over UDP, to a note signed with its key and only to an address of a private network.
 */

import { createSocket } from 'node:dgram';
import { randomBytes } from 'node:crypto';
import { crossingKey, signNote } from '../worlds/tickets.server';

export interface CrossingStats {
  /** Worlds hosted, lines in use and lines free, right now. */
  hosts: number;
  lines: number;
  free: number;
  /** Counted since the crossing started. */
  bytes: number;
  packets: number;
  dropped: number;
}

/** "RMHX", the kind, the nonce, then six 64-bit numbers. */
const ANSWER_LENGTH = 4 + 1 + 8 + 6 * 8;

function read(packet: Buffer, nonce: Buffer): CrossingStats | null {
  if (packet.length !== ANSWER_LENGTH || packet.toString('latin1', 0, 5) !== 'RMHXs') return null;
  if (!packet.subarray(5, 13).equals(nonce)) return null;
  const [hosts, lines, free, bytes, packets, dropped] = Array.from({ length: 6 }, (_, i) =>
    Number(packet.readBigUInt64BE(13 + i * 8)),
  ) as [number, number, number, number, number, number];
  return { hosts, lines, free, bytes, packets, dropped };
}

/** Null where no crossing is set up, and when it does not answer. Never throws. */
export async function askCrossing({
  env = process.env,
  now = Date.now(),
  timeoutMs = 2000,
}: { env?: Record<string, string | undefined>; now?: number; timeoutMs?: number } = {}): Promise<CrossingStats | null> {
  const key = crossingKey(env);
  if (!env.CROSSING_HOST || !key) return null;
  const nonce = randomBytes(8);
  const note = signNote({ w: '', e: 0, u: '', r: 'stats', x: Math.floor(now / 1000) + 60 }, key);
  const packet = Buffer.concat([Buffer.from('RMHXS'), nonce, Buffer.from(note)]);

  return new Promise((resolve) => {
    // Not connected: the answer may come from another of the host's addresses than the one asked.
    const socket = createSocket('udp4');
    let done = false;
    const finish = (stats: CrossingStats | null) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      socket.close();
      resolve(stats);
    };
    const timer = setTimeout(() => finish(null), timeoutMs);
    socket.on('error', () => finish(null));
    socket.on('message', (answer) => {
      const stats = read(answer, nonce);
      if (stats) finish(stats);
    });
    try {
      socket.send(
        packet,
        Number(env.CROSSING_PORT) || 24600,
        env.CROSSING_INTERNAL_HOST || 'host.docker.internal',
        (error) => {
          if (error) finish(null);
        },
      );
    } catch {
      finish(null);
    }
  });
}
