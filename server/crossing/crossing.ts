/**
 * The crossing: lets two players behind home routers reach each other, and carries their packets when they cannot
 * (docs/hosted-worlds.md). It knows no world and reads no game: the site signs who may come, and from then on it moves
 * packets between two addresses.
 *
 * It can not be used to flood others. It answers a stranger only to a token the site signed, never with more bytes
 * than came in, and passes game traffic only between two addresses that each showed such a token on that very port.
 */
import { createSocket, type RemoteInfo, type Socket } from 'node:dgram';
import { linePacket, packet, type Pass, readPacket, readPass } from './packets';

export interface CrossingOptions {
  secret: string;
  host: string;
  port: number;
  /** The ports of the lines. As many guests at once as there are. */
  firstLine: number;
  lines: number;
  /** Bytes a second one line may carry, both ways together. */
  lineBytes: number;
  now?: () => number;
}

interface Address {
  address: string;
  port: number;
}

interface Host {
  epoch: number;
  user: string;
  control: Address;
  game: Address | null;
  seen: number;
}

interface Line {
  port: number;
  socket: Socket;
  world: string;
  epoch: number;
  guestUser: string;
  hostUser: string;
  /** Where the guest called from. It connects from there, or through its router from somewhere near. */
  asked: Address;
  guest: Address | null;
  host: Address | null;
  heard: boolean;
  told: number;
  used: number;
  budget: number;
  filled: number;
}

const HOST_GONE = 20_000;
const LINE_GONE = 60_000;
/** Lines one player may hold at once: a second try while the first is still dying. */
const LINES_EACH = 3;

const same = (a: Address | null, b: Address) => a !== null && a.port === b.port && a.address === b.address;
const text = (a: Address | null) => (a ? `${a.address}:${a.port}` : '');

export class Crossing {
  private readonly hosts = new Map<string, Host>();
  private readonly lines = new Map<number, Line>();
  private readonly free: number[];
  private readonly main: Socket;
  private readonly now: () => number;
  private timer: NodeJS.Timeout | null = null;
  readonly carried = { bytes: 0, dropped: 0 };

  constructor(private readonly options: CrossingOptions) {
    this.now = options.now ?? Date.now;
    this.free = Array.from({ length: options.lines }, (_, i) => options.firstLine + i);
    this.main = createSocket('udp4');
    this.main.on('message', (bytes, from) => this.onMain(bytes, from));
  }

  get counts() {
    return { hosts: this.hosts.size, lines: this.lines.size, free: this.free.length, ...this.carried };
  }

  async open(): Promise<void> {
    await new Promise<void>((resolve, reject) => {
      this.main.once('error', reject);
      this.main.bind(this.options.port, this.options.host, () => {
        this.main.off('error', reject);
        // An unreachable player is no reason to stop.
        this.main.on('error', (error) => console.error('[crossing] main port:', error.message));
        resolve();
      });
    });
    this.timer = setInterval(() => this.sweep(), 500);
  }

  close(): void {
    if (this.timer) clearInterval(this.timer);
    this.main.close();
    for (const line of [...this.lines.values()]) this.drop(line);
  }

  private send(socket: Socket, bytes: Buffer, to: Address): void {
    socket.send(bytes, to.port, to.address, () => {});
  }

  private onMain(bytes: Buffer, from: RemoteInfo): void {
    const message = readPacket(bytes);
    if (!message) return;
    if (message.kind === 'L') return this.onHeard(message.rest, from);
    if (!'HSG'.includes(message.kind)) return;
    const pass = readPass(message.rest, this.options.secret, this.now());
    if (!pass) return;
    if (message.kind === 'G') return this.onGuest(pass, from);
    if (pass.role === 'host') this.onHost(message.kind, pass, from);
  }

  private onHost(kind: string, pass: Pass, from: RemoteInfo): void {
    const known = this.hosts.get(pass.world);
    // The site numbers its hosts. One that was replaced is not listened to.
    if (known && known.epoch > pass.epoch) return;
    const at = { address: from.address, port: from.port };
    if (kind === 'S') {
      if (known?.epoch === pass.epoch) known.game = at;
      return;
    }
    if (known && known.epoch === pass.epoch) {
      known.control = at;
      known.seen = this.now();
    } else {
      this.hosts.set(pass.world, { epoch: pass.epoch, user: pass.user, control: at, game: null, seen: this.now() });
      for (const line of [...this.lines.values()])
        if (line.world === pass.world && line.epoch < pass.epoch) this.drop(line);
    }
    this.send(this.main, packet('h'), at);
  }

  private onGuest(pass: Pass, from: RemoteInfo): void {
    if (pass.role !== 'guest') return;
    const at = { address: from.address, port: from.port };
    const host = this.hosts.get(pass.world);
    if (!host || host.epoch !== pass.epoch) return this.send(this.main, packet('w'), at);

    const own = [...this.lines.values()].filter((l) => l.guestUser === pass.user);
    let line = own.find((l) => l.world === pass.world && l.epoch === pass.epoch && same(l.asked, at));
    if (!line) {
      if (own.length >= LINES_EACH) {
        const oldest = own.reduce((a, b) => (a.used <= b.used ? a : b));
        this.drop(oldest);
      }
      const made = this.lay(pass, host, at);
      if (!made) return this.send(this.main, packet('w'), at);
      line = made;
      this.tell(line, host);
    }
    this.send(this.main, linePacket('g', line.port, text(host.game)), at);
  }

  /** The least lately used port first, so late packets of a line that ended find nobody. */
  private lay(pass: Pass, host: Host, asked: Address): Line | null {
    const port = this.free.shift();
    if (port === undefined) return null;
    const socket = createSocket('udp4');
    const line: Line = {
      port,
      socket,
      world: pass.world,
      epoch: pass.epoch,
      guestUser: pass.user,
      hostUser: host.user,
      asked,
      guest: null,
      host: null,
      heard: false,
      told: 0,
      used: this.now(),
      budget: this.options.lineBytes,
      filled: this.now(),
    };
    socket.on('error', (error) => {
      console.error(`[crossing] line ${port}:`, error.message);
      this.drop(line);
    });
    socket.on('message', (bytes, from) => this.onLine(line, bytes, from));
    socket.bind(port, this.options.host);
    this.lines.set(port, line);
    return line;
  }

  private tell(line: Line, host: Host): void {
    line.told += 1;
    this.send(this.main, linePacket('l', line.port, text(line.asked)), host.control);
  }

  private onHeard(rest: Buffer, from: RemoteInfo): void {
    if (rest.length < 2) return;
    const line = this.lines.get(rest.readUInt16BE(0));
    const host = line && this.hosts.get(line.world);
    if (line && host && same(host.control, { address: from.address, port: from.port })) line.heard = true;
  }

  private onLine(line: Line, bytes: Buffer, from: RemoteInfo): void {
    const at = { address: from.address, port: from.port };
    const message = readPacket(bytes);
    if (message) {
      if (message.kind !== 'B') return;
      const pass = readPass(message.rest, this.options.secret, this.now());
      if (!pass || pass.world !== line.world || pass.epoch !== line.epoch) return;
      if (pass.role === 'host' && pass.user === line.hostUser) line.host = at;
      else if (pass.role === 'guest' && pass.user === line.guestUser) {
        line.guest = at;
        line.used = this.now();
      }
      return;
    }
    const to = same(line.guest, at) ? line.host : same(line.host, at) ? line.guest : null;
    if (!to) return;
    if (!this.allow(line, bytes.length)) {
      this.carried.dropped += 1;
      return;
    }
    line.used = this.now();
    this.carried.bytes += bytes.length;
    this.send(line.socket, bytes, to);
  }

  /** A bucket that holds two seconds' worth: a save goes through at once, a flood does not. */
  private allow(line: Line, bytes: number): boolean {
    const now = this.now();
    const rate = this.options.lineBytes;
    line.budget = Math.min(2 * rate, line.budget + ((now - line.filled) / 1000) * rate);
    line.filled = now;
    if (line.budget < bytes) return false;
    line.budget -= bytes;
    return true;
  }

  sweep(): void {
    const now = this.now();
    for (const [world, host] of this.hosts) if (now - host.seen > HOST_GONE) this.hosts.delete(world);
    for (const line of [...this.lines.values()]) {
      const host = this.hosts.get(line.world);
      if (now - line.used > LINE_GONE) this.drop(line);
      else if (host && host.epoch === line.epoch && !line.heard && line.told < 10) this.tell(line, host);
    }
  }

  private drop(line: Line): void {
    if (this.lines.get(line.port) !== line) return;
    this.lines.delete(line.port);
    this.free.push(line.port);
    try {
      line.socket.close();
    } catch {
      // It had not opened yet.
    }
  }
}
