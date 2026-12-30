/** The packets of the crossing (docs/hosted-worlds.md). All start with `RMHX`; whatever does not is game traffic. */
import { createHmac, timingSafeEqual } from 'node:crypto';

const MAGIC = Buffer.from('RMHX');

export interface Packet {
  kind: string;
  rest: Buffer;
}

export function readPacket(bytes: Buffer): Packet | null {
  if (bytes.length < 5 || !bytes.subarray(0, 4).equals(MAGIC)) return null;
  return { kind: String.fromCharCode(bytes.readUInt8(4)), rest: bytes.subarray(5) };
}

export function packet(kind: string, rest: Buffer = Buffer.alloc(0)): Buffer {
  return Buffer.concat([MAGIC, Buffer.from(kind, 'latin1'), rest]);
}

/** A line's port, and the address of the other side as text. */
export function linePacket(kind: 'g' | 'l', port: number, address: string): Buffer {
  const text = Buffer.from(address, 'ascii');
  const head = Buffer.alloc(3);
  head.writeUInt16BE(port, 0);
  head.writeUInt8(text.length, 2);
  return packet(kind, Buffer.concat([head, text]));
}

/** What the site signed: who this is, in which world, under which host. */
export interface Pass {
  world: string;
  epoch: number;
  user: string;
  role: 'host' | 'guest';
}

export function readPass(token: Buffer, secret: string, now: number): Pass | null {
  const [text, mac] = token.toString('ascii').split('.');
  if (!text || !mac) return null;
  const want = createHmac('sha256', secret).update(text).digest();
  const got = Buffer.from(mac, 'base64url');
  if (got.length !== want.length || !timingSafeEqual(got, want)) return null;
  try {
    const { w, e, u, r, x } = JSON.parse(Buffer.from(text, 'base64url').toString('utf8')) as Record<string, unknown>;
    if (typeof w !== 'string' || typeof u !== 'string' || typeof e !== 'number' || typeof x !== 'number') return null;
    if ((r !== 'host' && r !== 'guest') || x * 1000 < now) return null;
    return { world: w, epoch: e, user: u, role: r };
  } catch {
    return null;
  }
}
