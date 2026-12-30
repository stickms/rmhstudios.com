import { createHmac } from 'node:crypto';
import { createSocket, type Socket } from 'node:dgram';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { Crossing } from '../crossing';
import { packet, readPacket, readPass } from '../packets';

const SECRET = 'a secret of at least thirty-two letters';
const HOME = '127.0.0.1';

function pass(over: Record<string, unknown> = {}, key = SECRET): Buffer {
  const payload = { w: 'world', e: 1, u: 'host-user', r: 'host', x: Math.floor(Date.now() / 1000) + 60, ...over };
  const text = Buffer.from(JSON.stringify(payload)).toString('base64url');
  return Buffer.from(`${text}.${createHmac('sha256', key).update(text).digest('base64url')}`);
}
const guestPass = (over: Record<string, unknown> = {}) => pass({ r: 'guest', u: 'guest-user', ...over });

/** A player's socket that keeps what it hears. */
class Player {
  heard: { bytes: Buffer; port: number }[] = [];
  private constructor(readonly socket: Socket) {
    socket.on('message', (bytes, from) => this.heard.push({ bytes, port: from.port }));
  }
  static async open(): Promise<Player> {
    const socket = createSocket('udp4');
    await new Promise<void>((done) => socket.bind(0, HOME, done));
    return new Player(socket);
  }
  get address() {
    return `${HOME}:${this.socket.address().port}`;
  }
  say(bytes: Buffer, port: number) {
    this.socket.send(bytes, port, HOME);
  }
  /** The next packet of a kind, or any that is no packet of the crossing for `null`. */
  async next(kind: string | null, within = 1500): Promise<{ rest: Buffer; port: number }> {
    const end = Date.now() + within;
    for (;;) {
      const at = this.heard.findIndex((h) => (readPacket(h.bytes)?.kind ?? null) === kind);
      if (at >= 0) {
        const [found] = this.heard.splice(at, 1);
        return { rest: readPacket(found!.bytes)?.rest ?? found!.bytes, port: found!.port };
      }
      if (Date.now() > end) throw new Error(`heard no ${kind}`);
      await new Promise((r) => setTimeout(r, 5));
    }
  }
  async silent(kind: string | null, during = 150) {
    await expect(this.next(kind, during)).rejects.toThrow('heard no');
  }
}

const read = ({ rest }: { rest: Buffer }) => ({
  port: rest.readUInt16BE(0),
  address: rest.subarray(3, 3 + rest.readUInt8(2)).toString(),
});

let crossing: Crossing;
let now: number;
let main: number;
const players: Player[] = [];
const player = async () => {
  const one = await Player.open();
  players.push(one);
  return one;
};

/** A stretch of free ports: the system names one, and the lines follow it. */
let stretch = 30_000 + (process.pid % 500) * 40;
beforeEach(async () => {
  now = Date.now();
  for (;;) {
    main = stretch;
    stretch += 10;
    crossing = new Crossing({
      secret: SECRET,
      host: HOME,
      port: main,
      firstLine: main + 1,
      lines: 4,
      lineBytes: 1000,
      now: () => now,
    });
    try {
      return await crossing.open();
    } catch {
      // Taken by somebody else. The next stretch.
    }
  }
});
afterEach(() => {
  crossing.close();
  for (const one of players.splice(0)) one.socket.close();
});

async function host(epoch = 1, user = 'host-user') {
  const control = await player();
  const game = await player();
  control.say(packet('H', pass({ e: epoch, u: user })), main);
  await control.next('h');
  game.say(packet('S', pass({ e: epoch, u: user })), main);
  await new Promise((r) => setTimeout(r, 30));
  return { control, game };
}

describe('the crossing', () => {
  it('tells both sides where the other is and carries their packets on the line', async () => {
    const { control, game } = await host();
    const guest = await player();
    guest.say(packet('G', guestPass()), main);
    const line = read(await guest.next('g'));
    expect(line.address).toBe(game.address);
    expect(read(await control.next('l'))).toEqual({ port: line.port, address: guest.address });

    game.say(packet('B', pass()), line.port);
    guest.say(packet('B', guestPass()), line.port);
    await new Promise((r) => setTimeout(r, 30));
    guest.say(Buffer.from('knock'), line.port);
    const heard = await game.next(null);
    expect(heard.rest.toString()).toBe('knock');
    // The host sees the guest under the line's own port, so two guests are never one.
    expect(heard.port).toBe(line.port);
    game.say(Buffer.from('come in'), line.port);
    expect((await guest.next(null)).rest.toString()).toBe('come in');
  });

  it('gives the same line to a guest that asks again, and another to another guest', async () => {
    await host();
    const [a, b] = [await player(), await player()];
    a.say(packet('G', guestPass()), main);
    const first = read(await a.next('g')).port;
    a.say(packet('G', guestPass()), main);
    expect(read(await a.next('g')).port).toBe(first);
    b.say(packet('G', guestPass({ u: 'other' })), main);
    expect(read(await b.next('g')).port).not.toBe(first);
  });

  it('answers wait while no host of that epoch has called', async () => {
    const guest = await player();
    guest.say(packet('G', guestPass()), main);
    await guest.next('w');
    await host(2);
    guest.say(packet('G', guestPass()), main);
    await guest.next('w');
  });

  it('is silent to tokens that are forged, over, or of the wrong kind', async () => {
    const one = await player();
    one.say(packet('H', pass({}, 'another secret of thirty-two letters')), main);
    one.say(packet('H', pass({ x: 1 })), main);
    one.say(packet('H', guestPass()), main);
    one.say(packet('H', Buffer.from('rubbish')), main);
    one.say(Buffer.from('hello'), main);
    await one.silent('h');
    expect(crossing.counts.hosts).toBe(0);
  });

  it('listens to the newest host only', async () => {
    await host(1);
    const next = await host(2, 'next-user');
    const old = await player();
    old.say(packet('H', pass({ e: 1 })), main);
    await old.silent('h');
    const guest = await player();
    guest.say(packet('G', guestPass({ e: 2 })), main);
    expect(read(await guest.next('g')).address).toBe(next.game.address);
  });

  it('leaves the old host his lines, so that he can say who comes after him', async () => {
    const { game } = await host(1);
    const guest = await player();
    guest.say(packet('G', guestPass()), main);
    const line = read(await guest.next('g'));
    game.say(packet('B', pass()), line.port);
    guest.say(packet('B', guestPass()), line.port);
    await new Promise((r) => setTimeout(r, 30));
    await host(2, 'next-user');
    game.say(Buffer.from('go to the next one'), line.port);
    expect((await guest.next(null)).rest.toString()).toBe('go to the next one');
  });

  it('passes nothing for a stranger on a line', async () => {
    const { game } = await host();
    const [guest, stranger] = [await player(), await player()];
    guest.say(packet('G', guestPass()), main);
    const { port } = read(await guest.next('g'));
    game.say(packet('B', pass()), port);
    guest.say(packet('B', guestPass()), port);
    stranger.say(packet('B', guestPass({ u: 'stranger' })), port);
    await new Promise((r) => setTimeout(r, 30));
    stranger.say(Buffer.from('let me in'), port);
    await game.silent(null);
  });

  it('carries no more than its share', async () => {
    const { game } = await host();
    const guest = await player();
    guest.say(packet('G', guestPass()), main);
    const { port } = read(await guest.next('g'));
    game.say(packet('B', pass()), port);
    guest.say(packet('B', guestPass()), port);
    await new Promise((r) => setTimeout(r, 30));
    for (let i = 0; i < 4; i++) guest.say(Buffer.alloc(400, 1), port);
    await new Promise((r) => setTimeout(r, 50));
    expect(crossing.counts).toMatchObject({ bytes: 800, dropped: 2 });
  });

  it('lets go of quiet lines and hosts, and gives the port away last', async () => {
    await host();
    const guest = await player();
    guest.say(packet('G', guestPass()), main);
    const { port } = read(await guest.next('g'));
    expect(crossing.counts).toMatchObject({ hosts: 1, lines: 1, free: 3 });
    now += 61_000;
    crossing.sweep();
    expect(crossing.counts).toMatchObject({ hosts: 0, lines: 0, free: 4 });
    expect(port).toBe(main + 1);
  });

  it('keeps one player to three lines', async () => {
    await host();
    for (let i = 0; i < 4; i++) {
      const guest = await player();
      guest.say(packet('G', guestPass()), main);
      await guest.next('g');
      now += 10;
    }
    expect(crossing.counts.lines).toBe(3);
  });
});

describe('readPass', () => {
  it('reads what the site signs', () => {
    expect(readPass(pass(), SECRET, Date.now())).toEqual({ world: 'world', epoch: 1, user: 'host-user', role: 'host' });
    expect(readPass(pass({ r: 'king' }), SECRET, Date.now())).toBeNull();
  });
});
