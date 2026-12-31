/**
 * A host and its members, with a hub, WebRTC and a network between them that are made up: packets are late, lost and out
 * of order, paths fail, tabs close, the match moves. The TypeScript's controllers play it out; each one's calls and
 * what it did about them are what the Rust ones are asked.
 */
import { P2pHostController } from '@/lib/tf2-game/client/net/p2p-host';
import { P2pJoinController } from '@/lib/tf2-game/client/net/p2p-join';
import { DirectConnection } from '@/lib/tf2-game/client/net/webrtc';
import type { ListenConnection, PeerPacket } from '@/lib/tf2-game/client/net/listen-server';
import type { ClockEstimate } from '@/lib/tf2-game/net/clock';
import type { LinkStats } from '@/lib/tf2-game/net/p2p/link';
import type { P2pHostedPayload } from '@/lib/tf2-game/net/p2p/signal';
import type { MatchCommand, RoomSummary } from '@/lib/tf2-game/server/match-host';
import { frameReliable, tagged } from '@/lib/tf2-game/net/p2p/wire';
import { resolveIceServers } from '@/lib/shared/p2p/ice';
import { b64, dice, settle, spoil, tiny, WALL, World, type Dice } from './base';

type Json = unknown;
interface Actor {
  ask: { kind: 'host' | 'member'; options: Json; steps: Json[] };
  got: Json[];
  conns: number;
  /** Listeners of the hub's events. */
  hear: Map<string, Set<(p: unknown) => void>>;
  user: string;
  name: string;
  /** The member's id at the hub, or the host's room. */
  peer: string;
  host?: P2pHostController;
  join?: P2pJoinController;
  gone: boolean;
}

const plain = (v: unknown): Json => JSON.parse(JSON.stringify(v ?? null));
const bytes = (b: Uint8Array) => (b.byteLength > 3000 ? `${b.byteLength}:${b64(b.subarray(0, 24))}` : b64(b));

// Three things the TypeScript does that nobody wants, and Rust does not do:
// - tearing down a relayed connection closes its own link, whose end is then taken for a drop: the member says it is
//   reconnecting and asks to join a second time;
// - a direct connection that is closed in the half second in which the browser is asked what carries it still hands over
//   its channels, which are closed;
// - the wait before a member asks for the relay goes on when it is let in again meanwhile, so that it asks while the new
//   path is still being made.
type Patched = { teardownConnection: () => void; client: { setHandlers: (h: object) => void } | null };
const join = P2pJoinController.prototype as unknown as Patched;
const tearDown = join.teardownConnection;
join.teardownConnection = function (this: Patched) {
  this.client?.setHandlers({});
  tearDown.call(this);
};
const direct = Object.getPrototypeOf(DirectConnection.prototype) as {
  close: () => void;
  opts: { onChannels: () => void };
};
const close = direct.close;
direct.close = function (this: typeof direct) {
  this.opts.onChannels = () => {};
  close.call(this);
};

/** There is no build here to give `import.meta.env`, so the servers come in where the page's own tests give theirs. */
const servers = {
  get iceServers() {
    const a = play.world.actor! as unknown as {
      join?: { admitted?: { ice?: unknown } };
      host?: { hosted?: { ice?: unknown } };
    };
    return resolveIceServers((a.join?.admitted ?? a.host?.hosted)?.ice);
  },
};

class Play {
  readonly world = new World<Actor>();
  readonly actors: Actor[] = [];
  readonly pcs: FakePeer[] = [];
  private ids = 0;
  /** The hub's room. */
  room: {
    code: string;
    token: string;
    host: Actor;
    members: Map<string, { actor: Actor; slot: number; relayed: boolean }>;
    successor: string | null;
  } | null = null;
  readonly traits: {
    lag: number;
    jitter: number;
    loss: number;
    blocked: number;
    turn: number;
    slow: boolean;
    spoiled: number;
  };

  constructor(readonly d: Dice) {
    this.traits = {
      lag: d.ms(5, 120),
      jitter: d.ms(0, 60),
      loss: d.odds(0.5) ? d.next() * 0.1 : 0,
      blocked: d.pick([0, 0, 0.3, 1]),
      turn: d.pick([0, 0.4]),
      slow: d.odds(0.2),
      spoiled: d.pick([0, 0, 0.05, 0.2]),
    };
  }

  id(length: number): string {
    return `${(++this.ids).toString(36)}${'aB3dE6gH1jK4mN7pQ9sT2vW5'}`.slice(0, length);
  }

  actor(kind: 'host' | 'member', user: string, name: string, options: Json): Actor {
    const a: Actor = {
      ask: { kind, options, steps: [] },
      got: [],
      conns: 0,
      hear: new Map(),
      user,
      name,
      peer: '',
      gone: false,
    };
    this.actors.push(a);
    return a;
  }

  /** One thing that happens to somebody. */
  async step(a: Actor, what: Json[], run: () => void): Promise<void> {
    a.ask.steps.push([this.world.now, ...what]);
    this.world.actor = a;
    run();
    await settle();
  }

  say(...what: Json[]): void {
    this.world.actor!.got.push(what);
  }

  // ── The hub ───────────────────────────────────────────────────────────────

  /** Tells one page something, after a while. */
  private tell(a: Actor, event: string, payload: unknown): void {
    const d = this.d;
    const send = (p: unknown, after: number) =>
      this.world.plan(after, async () => {
        if (a.gone) return;
        await this.step(a, ['hub', event, JSON.stringify(p)], () => {
          for (const fn of [...(a.hear.get(event) ?? [])]) fn(p);
        });
      });
    const after = this.traits.lag;
    // The TypeScript shows an error's code as it came, text or not.
    if (event !== 'tf2:error' && d.odds(this.traits.spoiled)) send(plain(spoil(d, payload)), after - 1 / 64);
    send(plain(payload), after);
  }

  net(a: Actor) {
    const say = (event: string, kept: boolean, data: unknown) => {
      this.say('hub', event, plain(data), kept);
      this.world.plan(this.traits.lag, () => this.onHub(a, event, plain(data) as never));
    };
    return {
      subscribeTf2: (event: string, fn: (p: never) => void) => {
        const all = a.hear.get(event) ?? new Set();
        a.hear.set(event, all);
        all.add(fn as (p: unknown) => void);
        return () => all.delete(fn as (p: unknown) => void);
      },
      tf2: {
        p2p: {
          host: (p: unknown) => say('tf2:p2p:host', true, p),
          update: (p: unknown) => say('tf2:p2p:update', false, p),
          close: (migrate = false) => say('tf2:p2p:close', false, migrate ? { migrate: true } : {}),
          join: (code: string, opts = {}) => say('tf2:p2p:join', true, { ...opts, code: code.trim().toUpperCase() }),
          successor: (peerId: string | null) => say('tf2:p2p:successor', true, { peerId }),
          leave: () => say('tf2:p2p:leave', false, {}),
          admit: (p: unknown) => say('tf2:p2p:admit', true, p),
          kick: (peerId: string) => say('tf2:p2p:kick', true, { peerId }),
          signal: (p: unknown) => say('tf2:p2p:signal', true, p),
          relayStart: (peerId?: string) => {
            const path = (a.join as unknown as { direct?: { done: boolean } } | undefined)?.direct;
            if (!path || path.done) say('tf2:p2p:relay:start', true, peerId ? { peerId } : {});
          },
          relay: (packet: Uint8Array, reliable: boolean) => {
            this.say('relay', reliable, bytes(packet));
            this.onRelay(a, packet.slice(), reliable);
            return true;
          },
        },
      },
    } as never;
  }

  private onRelay(a: Actor, packet: Uint8Array, reliable: boolean): void {
    const room = this.room;
    if (!room) return;
    let to: Actor | undefined;
    if (room.host === a)
      to = [...room.members.values()].find((m) => m.relayed && m.slot === (packet[1]! & 0x7f))?.actor;
    else {
      const me = room.members.get(a.peer);
      if (!me?.relayed) return;
      packet[1] = me.slot;
      to = room.host;
    }
    if (!to || (!reliable && this.d.odds(this.traits.loss))) return;
    const target = to;
    this.world.plan(this.traits.lag * 2, async () => {
      if (!target.gone)
        await this.step(target, ['relay', b64(packet)], () => {
          for (const fn of [...(target.hear.get('tf2:p2p:relay') ?? [])]) fn(packet.slice().buffer);
        });
    });
  }

  private ice(): unknown {
    const d = this.d;
    if (d.odds(0.3)) return undefined;
    const stun = { urls: ['stun:stun.example.org:3478'] };
    return d.odds(0.5) ? [stun, { urls: 'turn:turn.example.org:3478', username: 'u', credential: 'c' }] : [stun];
  }

  private hosted(a: Actor, resumed: boolean) {
    return {
      code: this.room!.code,
      token: this.room!.token,
      hostName: a.name,
      hostUserId: a.user,
      resumed,
      relay: { maxPeers: 4, bytesPerSec: 32768 },
      ice: this.ice(),
    };
  }

  private forget(peer: string): void {
    const room = this.room;
    if (room?.members.delete(peer)) this.tell(room.host, 'tf2:p2p:peer-left', { peerId: peer });
  }

  private ask(a: Actor, p: { spectate?: boolean; canHost?: boolean }): void {
    const room = this.room!;
    if (a.peer) this.forget(a.peer);
    a.peer = this.id(12);
    room.members.set(a.peer, { actor: a, slot: 0, relayed: false });
    this.tell(room.host, 'tf2:p2p:join-request', {
      code: room.code,
      peerId: a.peer,
      userId: a.user,
      name: a.name,
      ...(p.spectate !== undefined ? { spectate: p.spectate } : {}),
      canHost: p.canHost,
    });
  }

  private onHub(a: Actor, event: string, p: never): void {
    const of = p as Record<string, never>;
    const room = this.room;
    if (event === 'tf2:p2p:host') {
      if (this.d.odds(0.03)) return this.tell(a, 'tf2:error', { code: 'capacity', event });
      if (!room) this.room = { code: 'ABC234', token: this.id(24), host: a, members: new Map(), successor: null };
      return this.tell(a, 'tf2:p2p:hosted', this.hosted(a, !!room));
    }
    if (!room) {
      if (event === 'tf2:p2p:join') this.tell(a, 'tf2:error', { code: 'no-such-room', event });
      return;
    }
    if (event === 'tf2:p2p:join') {
      if (this.d.odds(0.03))
        return this.tell(a, 'tf2:error', {
          code: this.d.pick(['rate-limited', 'room-full', 'locked', 'password', 'what']),
          event,
        });
      return this.ask(a, of);
    }
    if (event === 'tf2:p2p:leave') return this.forget(a.peer);
    if (room.host === a) {
      const member = room.members.get((of.peerId ?? of.to) as string);
      if (event === 'tf2:p2p:successor') room.successor = of.peerId;
      if (event === 'tf2:p2p:close') return this.closeRoom(!!of.migrate);
      if (!member) return;
      if (event === 'tf2:p2p:admit') {
        if (of.accept)
          this.tell(member.actor, 'tf2:p2p:admitted', {
            code: room.code,
            peerId: of.peerId,
            host: a.name,
            ...(this.d.odds(0.5) ? { game: 'tf2' } : {}),
            map: 'ctf_2fort',
            mode: 'ctf',
            name: 'Room',
            maxPlayers: 8,
            ice: this.ice(),
          });
        else {
          room.members.delete(of.peerId);
          this.tell(member.actor, 'tf2:p2p:closed', { code: room.code, reason: of.reason });
        }
      }
      if (event === 'tf2:p2p:kick') {
        room.members.delete(of.peerId);
        this.tell(member.actor, 'tf2:p2p:closed', { code: room.code, reason: 'kicked' });
      }
      if (event === 'tf2:p2p:signal') {
        const { to: _to, ...rest } = of as Record<string, unknown>;
        this.tell(member.actor, event, { code: room.code, from: 'host', ...rest });
      }
      if (event === 'tf2:p2p:relay:start') this.startRelay(of.peerId);
      return;
    }
    if (!room.members.has(a.peer)) return;
    if (event === 'tf2:p2p:signal') this.tell(room.host, event, { code: room.code, from: a.peer, ...(of as object) });
    if (event === 'tf2:p2p:relay:start') this.startRelay(a.peer);
  }

  private startRelay(peer: string): void {
    const room = this.room!;
    const member = room.members.get(peer)!;
    if (member.relayed) return;
    if (this.d.odds(0.05))
      return this.tell(member.actor, 'tf2:error', { code: 'relay-full', event: 'tf2:p2p:relay:start' });
    member.relayed = true;
    member.slot = 1 + (this.ids++ % 120);
    const ready = { code: room.code, peerId: peer, slot: member.slot };
    this.tell(room.host, 'tf2:p2p:relay:ready', ready);
    this.tell(member.actor, 'tf2:p2p:relay:ready', ready);
  }

  closeRoom(migrate: boolean): void {
    const room = this.room!;
    const next = migrate && room.successor ? room.members.get(room.successor) : undefined;
    const others = [...room.members.values()].map((m) => m.actor);
    const before = room.host.name;
    if (!next || next.actor.gone) {
      this.room = null;
      for (const m of others) this.tell(m, 'tf2:p2p:closed', { code: room.code, reason: 'host-left' });
      return;
    }
    room.host = next.actor;
    room.members.clear();
    room.successor = null;
    this.tell(next.actor, 'tf2:p2p:promoted', { hosted: this.hosted(next.actor, false), previousHost: before });
    for (const m of others)
      if (m !== next.actor) {
        this.tell(m, 'tf2:p2p:migrating', { code: room.code, host: next.actor.name });
        m.peer = '';
        this.world.plan(this.d.ms(1, 30), () => {
          if (this.room === room && !m.gone) this.ask(m, { canHost: true });
        });
      }
  }

  /** A page's connection to the hub drops and is there again. */
  blip(a: Actor): Promise<void> {
    if (this.room && this.room.host !== a) this.forget(a.peer);
    return this.step(a, ['connected'], () => {
      for (const fn of [...(a.hear.get('connect') ?? [])]) fn(undefined);
    });
  }

  // ── The pages ─────────────────────────────────────────────────────────────

  addHost(a: Actor, promoted: P2pHostedPayload | null, checkpointed: boolean): void {
    const d = this.d;
    const { world } = this;
    const local = (a.ask.options as { local: number }).local;
    const room = (a.ask.options as { room: never }).room;
    const match =
      (what: string) =>
      (id: number, more?: unknown): void =>
        this.say('match', what, id, more instanceof Uint8Array ? bytes(more) : plain(more));
    const listen = {
      peers: {
        add: match('add'),
        remove: match('remove'),
        input: match('input'),
        command: match('command'),
        resync: match('resync'),
      },
      command: (cmd: MatchCommand) => this.say('match', 'command', local, plain(cmd)),
      checkpoint: () => {
        this.say('checkpoint');
        world.plan(d.ms(20, 400), () => writeDown());
      },
    } as unknown as ListenConnection;
    const host = new P2pHostController(
      this.net(a),
      room,
      listen,
      {
        onHosted: (h) => this.say('hosted', h.code, h.hostName),
        onChat: (m) => this.say('chat', plain(m)),
        onSeats: () => this.say('seats'),
        onError: (code) => this.say('refused', code),
      },
      { localPlayerId: local },
    );
    a.host = host;
    const writeDown = async () => {
      if (a.gone) return;
      const data = new Uint8Array(d.pick([40, 40, 900, 16_100]));
      data.set([0x54, 0x46, 0x32, 0x4d, 1, d.upTo(256)]);
      if (d.odds(0.05)) data[0] = 1;
      await this.step(a, ['checkpoint', b64(data)], () => host.onCheckpoint(data.buffer));
    };
    const act = (what: Json[], run: () => void) => this.step(a, what, run);
    const again = (from: number, to: number, run: () => void | Promise<void>) => {
      const next = async () => {
        if (a.gone) return;
        await run();
        world.plan(d.ms(from, to), next);
      };
      world.plan(d.ms(from, to), next);
    };
    world.plan(d.ms(1, 20), async () => {
      if (!promoted) return act(['start'], () => host.start());
      await act(['promoted', JSON.stringify(promoted)], () => host.startPromoted(promoted));
      world.plan(d.ms(10, 400), () => {
        const seats = (checkpointed ? this.actors : [])
          .filter((m) => m.ask.kind === 'member' || m === a)
          .map((m, i) => ({ playerId: 2 + i, ...(d.odds(0.95) ? { userId: m.user } : {}), name: m.name }));
        return act(['restored', JSON.stringify(seats)], () => host.seatsRestored(seats));
      });
    });
    again(95, 105, () => act(['upkeep'], () => host.upkeep()));
    let tick = 100;
    const spread = d.pick([45, 90]);
    again(spread, spread + 15, () => {
      tick += 4;
      const packets: PeerPacket[] = [];
      for (let n = d.upTo(5); n > 0; n--) {
        const reliable = d.odds(0.3);
        const size = this.traits.slow ? d.pick([1100, 60_000]) : d.pick([12, 80, 400, 1100]);
        packets.push({
          to: d.odds(0.4) ? 'all' : local + 1 + d.upTo(4),
          reliable,
          data: d.bytes(reliable ? size : Math.min(size, 1100)).buffer as ArrayBuffer,
        });
      }
      if (d.odds(0.02)) packets.push({ to: 'all', reliable: false, data: new Uint8Array(1300).buffer });
      const data = packets.map((p) => [p.to === 'all' ? 0 : p.to, p.reliable, b64(p.data)]);
      return act(['deliver', tick, data], () => host.deliver(tick, packets));
    });
    let map = room['map'] as string;
    again(300, 1100, () => {
      if (d.odds(0.05)) map = d.pick(['koth_viaduct', 'pl_upward', 'cp_nowhere']);
      const summary: RoomSummary = {
        map,
        mode: 'ctf',
        tick,
        players: Array.from({ length: 6 }, (_, i) => ({
          id: local - 1 + i,
          ...(d.odds(0.9) ? { entity: 1 + i } : {}),
          name: d.pick(['Ada', 'x'.repeat(70), 'Bob']),
          team: d.upTo(5),
          cls: d.upTo(11),
          score: d.pick([0, 12.5, -3, 2e6]),
          bot: d.odds(0.2),
        })),
        teamScores: [d.upTo(4), d.pick([0, -1, 20000, 2.5])],
        round: d.odds(0.2)
          ? null
          : { state: d.pick(['running', 'team_win', 'y'.repeat(40)]), timeLeft: d.pick([null, 12.25, -1, 1e6]) },
      };
      return act(['summary', JSON.stringify(summary)], () => host.onSummary(summary));
    });
    again(1900, 2100, writeDown);
    again(700, 4000, () => {
      const id = local + 1 + d.upTo(4);
      const kind = d.upTo(12);
      const text = d.pick(['hello', '  hi \u0007 there ', '', 'é✓'.repeat(100), ' \t ']);
      if (kind < 5) {
        const team = d.odds(0.5);
        return act(['chat', text, team], () => host.chat(text, team));
      }
      if (kind < 7) return act(['say', text], () => host.serverSay(text));
      if (kind < 8) return act(['kick', id], () => host.kick(id));
      if (kind < 9 && d.odds(0.5))
        return act(['transfer', id], () => void host.transfer(id).then((ok) => this.say('transferred', ok)));
      const plainSeats = host
        .seats()
        .map(({ playerId, userId, name, peerId, connection, inMatch, droppedAt, pingMs, loss, canHost }) =>
          plain([playerId, userId, name, peerId, connection, inMatch, droppedAt, pingMs, loss, canHost]),
        );
      return act(['look'], () => {
        const links = host.linkStats().map((l) => [l.peerId, l.relayed, this.stats(l.stats)]);
        this.say(
          'look',
          plainSeats,
          host.successor,
          plain([...host.linkRows()].map(([e, r]) => [e, r.pingMs ?? null, r.loss ?? null])),
          links,
        );
      });
    });
    if (d.odds(0.3)) again(4000, 9000, () => this.blip(a));
    if (d.odds(0.5))
      world.plan(d.ms(6000, 20000), async () => {
        if (a.gone) return;
        await act(['stop'], () => host.stop());
        world.plan(2000, () => void (a.gone = true));
      });
  }

  private stats(s: LinkStats): Json {
    return [
      s.rttMs,
      s.jitterMs,
      s.loss,
      s.sentBytes,
      s.receivedBytes,
      s.sentPackets,
      s.receivedPackets,
      s.droppedUnreliable,
      s.oversize,
      s.maxUnreliableBytes,
      s.reliableQueuedBytes,
      s.trafficLoss,
      s.trafficChoke,
      s.trafficJitterMs,
      s.trafficReceived,
      s.choked,
    ];
  }

  addMember(user: string, name: string, after: number): void {
    const d = this.d;
    const { world } = this;
    const options = {
      code: 'ABC234',
      spectate: d.odds(0.2),
      canHost: d.odds(0.85),
      ...(d.odds(0.2) ? { password: 'pw' } : {}),
    };
    const a = this.actor('member', user, name, options);
    const over = () => (join as unknown as { ended: boolean }).ended;
    /** Once it has stopped, the link is only there for the goodbye. */
    const say = (...what: Json[]) => void (over() || this.say(...what));
    const join = new P2pJoinController(
      this.net(a),
      options.code,
      {
        onAdmitted: (i) => this.say('admitted', i.peerId, i.host, i.map, i.mode, i.maxPlayers),
        onConnection: (type) => this.say('path', type),
        onJoined: (i) => say('joined', plain(i)),
        onSnapshot: (b) => say('snapshot', bytes(b)),
        onEvents: (b) => say('events', bytes(b)),
        onChat: (m) => say('chat', plain(m)),
        onPeers: (rows) => say('peers', plain(rows.map((r) => [r.entity, r.link, r.pingMs ?? null, r.loss ?? null]))),
        onClock: (e: ClockEstimate) => say('clock', e.rttMs, e.tickAt(world.now)),
        onReconnecting: () => this.say('reconnecting'),
        onMigrating: (host) => this.say('migrating', host),
        onPromoted: (hosted, previous, checkpoint) => {
          this.say('promoted', hosted.code, previous, checkpoint ? bytes(checkpoint) : null);
          a.gone = true;
          const next = this.actor('host', user, name, { ...hostOptions(d), local: 2 + d.upTo(3) });
          if (this.room) this.room.host = next;
          this.addHost(next, hosted, d.odds(0.9));
        },
        onEnded: (why) => this.say('ended', why),
      },
      options,
    );
    a.join = join;
    const act = (what: Json[], run: () => void) => this.step(a, what, run);
    const again = (from: number, to: number, run: () => void | Promise<void>) => {
      const next = async () => {
        if (a.gone || over()) return;
        await run();
        world.plan(d.ms(from, to), next);
      };
      world.plan(d.ms(from, to), next);
    };
    world.plan(after, () => {
      again(60, 110, () => {
        const packet = d.bytes(d.pick([4, 20, 60, 60, 512, 513]));
        return act(['input', b64(packet)], () => join.sendInput(packet));
      });
      again(200, 2500, () => {
        if (d.odds(0.4)) {
          const stats = join.stats;
          return act(['look'], () =>
            this.say(
              'look',
              join.connectionType,
              stats && this.stats(stats),
              join.pingMs(),
              join.connectTimeMs,
              join.migrations,
              join.checkpointInfo?.bytes ?? null,
            ),
          );
        }
        const cmd = command(d);
        return act(['command', JSON.stringify(cmd)], () => join.command(cmd));
      });
      if (this.traits.spoiled > 0) again(500, 3000, () => this.hostile(a));
      if (d.odds(0.3)) again(3000, 9000, () => this.blip(a));
      if (d.odds(0.3))
        world.plan(d.ms(3000, 20000), async () => {
          if (!a.gone && !over()) await act(['stop'], () => join.stop());
        });
      return act(['start'], () => join.start());
    });
  }

  /** Somebody who does not use our client: whatever goes into the channel comes out at the other end. */
  private async hostile(a: Actor): Promise<void> {
    const d = this.d;
    const pc = this.pcs.filter((p) => p.actor === a && !p.closed).at(-1);
    if (!pc?.other || pc.dcs[0]!.readyState !== 'open') return;
    const cmd = { t: 'cmd', cmd: command(d, true) };
    const json = () => JSON.stringify(d.odds(0.2) ? cmd : spoil(d, cmd));
    const kind = d.upTo(6);
    const text = (s: string) => tagged(0x21, new TextEncoder().encode(s));
    if (kind < 3) for (const f of frameReliable(text(json()), 7)) pc.other.dcs[1]!.arrive(f);
    else if (kind === 3)
      pc.other.dcs[1]!.arrive(
        d.odds(0.5)
          ? d.bytes(1 + d.upTo(12))
          : frameReliable(text(d.pick(['', '{', '{"t":"leave"} x', '"\\ud83d"'])), 1)[0]!,
      );
    else
      pc.other.dcs[0]!.arrive(
        Uint8Array.from([d.pick([1, 2, 3, 4, 9, 0x20]), ...d.bytes(d.pick([0, 3, 5, 6, 12, 20, 1199, 1200]))]),
      );
  }
}

const hostOptions = (d: Dice) => ({
  local: 1,
  room: {
    map: 'ctf_2fort',
    mode: 'ctf',
    maxPlayers: d.pick([3, 6, 12]),
    botCount: 2,
    botDifficulty: 'normal',
    name: 'Room “é”',
    private: d.odds(0.5),
  },
});

/** Of our own client, unless `wild`: then it may be more than the host takes. */
export function command(d: Dice, wild = false): MatchCommand {
  const kind = d.upTo(6);
  if (kind === 0) return { kind: 'team', team: d.pick(['red', 'blue', 'spectator', 'auto']) };
  if (kind === 1) return { kind: 'class', cls: d.pick(['scout', 'spy', 'random']) };
  if (kind === 2)
    return {
      kind: 'chat',
      text: d.pick(['gg', 'a\u0001b', '\u00a0\ufeff x \u0085', 'ü'.repeat(200), wild ? 'z'.repeat(260) : 'z', '"\\']),
      teamOnly: d.odds(0.5),
    };
  if (kind === 3) return { kind: 'voice', menu: d.upTo(3) as 0, item: d.upTo(8) };
  if (kind === 4)
    return {
      kind: 'extra',
      command: d.pick(['build', 'destroy', 'taunt', 'a_1']),
      args: d.pick([[], [2, 0], ['x', true, -1.5], [1e21, 1e-7]]),
    };
  const maybe = <T>(key: string, value: T) => (d.odds(0.4) ? { [key]: value } : {});
  const slots: Record<string, object> = {};
  for (let n = d.upTo(5); n > 0; n--)
    slots[d.pick(['primary', 'melee', 'pda2', 'cosmetic1', 'cosmetic24', 'taunt8', 'action'])] = {
      item: d.upTo(40000),
      ...maybe('paint', 5030),
      ...maybe('fx', { x: 0.5, s: 1.25 }),
      ...maybe('style', 2),
      ...maybe('kit', 15000),
      ...maybe('wear', 1 + d.upTo(5)),
      ...maybe('seed', 123456),
      ...maybe('festive', true),
      ...maybe('sheen', 3),
      ...maybe('streaker', 2005),
    };
  if (wild && d.odds(0.3)) slots[d.pick(['cosmetic25', 'taunt0', 'cosmetic01', 'hat', 'cosmetic'])] = { item: 1 };
  return {
    kind: 'loadout',
    cls: d.pick(['scout', 'medic']),
    slots: Object.fromEntries(Object.entries(slots).sort(([a], [b]) => (a < b ? -1 : 1))),
  } as unknown as MatchCommand;
}

// ── WebRTC ───────────────────────────────────────────────────────────────────

let play: Play;

class FakeChannel {
  readyState: 'connecting' | 'open' | 'closed' = 'connecting';
  bufferedAmount = 0;
  bufferedAmountLowThreshold = 0;
  binaryType = '';
  onmessage: ((e: { data: ArrayBuffer }) => void) | null = null;
  onopen: (() => void) | null = null;
  onclose: (() => void) | null = null;
  onbufferedamountlow: (() => void) | null = null;
  private last = 0;
  constructor(
    readonly pc: FakePeer,
    readonly id: number,
  ) {}

  send(data: Uint8Array): void {
    if (this.readyState !== 'open') throw new Error('not open');
    play.say('send', this.pc.conn, this.id, bytes(data));
    this.bufferedAmount += data.byteLength;
    const to = this.pc.other?.dcs[this.id];
    const { d, traits, world } = play;
    if (!to || (this.id === 0 && d.odds(traits.loss))) return;
    const copy = data.slice();
    if (this.id === 0) {
      world.plan(traits.lag + d.ms(0, traits.jitter), () => to.arrive(copy));
      if (d.odds(0.01)) world.plan(traits.lag + d.ms(0, 300), () => to.arrive(copy));
    } else {
      this.last = Math.max(this.last, world.now + traits.lag + d.ms(0, traits.jitter));
      world.plan(this.last - world.now, () => to.arrive(copy));
    }
  }

  async arrive(data: Uint8Array): Promise<void> {
    if (this.pc.cut || this.readyState === 'closed' || this.pc.actor.gone) return;
    if (this.readyState === 'connecting') return void play.world.plan(30, () => this.arrive(data));
    await play.step(this.pc.actor, ['conn', this.pc.conn, 'message', this.id, b64(data)], () =>
      this.onmessage?.({ data: data.slice().buffer }),
    );
  }

  /** Some of what waits is sent. */
  async drain(): Promise<void> {
    if (this.bufferedAmount === 0 || this.readyState !== 'open' || this.pc.actor.gone) return;
    const before = this.bufferedAmount;
    this.bufferedAmount = play.traits.slow ? Math.max(0, before - 12_000) : 0;
    const low = this.bufferedAmountLowThreshold;
    await play.step(this.pc.actor, ['conn', this.pc.conn, 'buffered', this.id, this.bufferedAmount], () => {});
    if (before > low && this.bufferedAmount <= low && this.id === 1)
      await play.step(this.pc.actor, ['conn', this.pc.conn, 'drained'], () => this.onbufferedamountlow?.());
  }

  close(): void {
    if (!this.pc.hung && !this.pc.closed) play.say('close channels', this.pc.conn);
    this.pc.hung = true;
    if (this.readyState === 'closed') return;
    this.readyState = 'closed';
    this.tellOther();
  }

  tellOther(): void {
    const to = this.pc.other?.dcs[this.id];
    if (to) play.world.plan(play.traits.lag + 400, () => to.closed());
  }

  async closed(): Promise<void> {
    if (this.readyState !== 'open' || this.pc.actor.gone || this.pc.cut) return;
    // The TypeScript hears nothing of a channel that closes before it is used, and waits for it forever. Rust takes it for
    // a path that failed.
    if (!this.pc.used) return void play.world.plan(600, () => this.closed());
    this.readyState = 'closed';
    await play.step(this.pc.actor, ['conn', this.pc.conn, 'closed', this.id], () => this.onclose?.());
  }
}

class FakePeer {
  readonly actor = play.world.actor!;
  readonly conn = ++this.actor.conns;
  readonly dcs: FakeChannel[] = [];
  onicecandidate: ((e: { candidate: object | null }) => void) | null = null;
  onconnectionstatechange: (() => void) | null = null;
  connectionState = 'new';
  other: FakePeer | null = null;
  closed = false;
  hung = false;
  used = false;
  cut = false;
  private described = false;
  private remote = false;
  private turn = play.d.odds(play.traits.turn);
  private name = play.id(8);

  constructor(options: { iceServers: { urls: string | string[] }[] }) {
    play.pcs.push(this);
    play.say('dial', this.conn, plain(options.iceServers.map((s) => ({ ...s, urls: [s.urls].flat() }))));
  }

  createDataChannel(_label: string, { id }: { id: number }): FakeChannel {
    this.dcs[id] = new FakeChannel(this, id);
    return this.dcs[id]!;
  }

  async createOffer() {
    play.say('offer', this.conn);
    return { sdp: `offer ${this.name}` };
  }

  async createAnswer() {
    play.say('answer', this.conn);
    return { sdp: `answer ${this.name}` };
  }

  setLocalDescription(of: { sdp: string }): Promise<void> {
    const { d, world } = play;
    return new Promise((done) =>
      world.plan(d.ms(1, 30), async () => {
        if (this.closed || this.actor.gone) return;
        this.described = true;
        await play.step(this.actor, ['conn', this.conn, 'described', of.sdp], done);
        for (let n = 1 + d.upTo(4); n >= 0; n--)
          world.plan(d.ms(1, 200) + (n === 0 ? 200 : 0), async () => {
            if (this.closed || this.actor.gone) return;
            const candidate =
              n === 0
                ? null
                : {
                    candidate: `candidate:${n} udp`,
                    sdpMid: d.pick(['0', null]),
                    sdpMLineIndex: d.pick([0, null]),
                    usernameFragment: 'ab',
                  };
            await play.step(this.actor, ['conn', this.conn, 'gathered', candidate], () =>
              this.onicecandidate?.({ candidate }),
            );
          });
        this.tryToConnect();
      }),
    );
  }

  setRemoteDescription(of: { type: string; sdp: string }): Promise<void> {
    play.say('remote', this.conn, of.type, of.sdp);
    return new Promise((done) =>
      play.world.plan(play.d.ms(1, 30), async () => {
        if (this.closed || this.actor.gone) return;
        this.other ??= play.pcs.find((p) => of.sdp.endsWith(p.name)) ?? null;
        this.remote = true;
        await play.step(this.actor, ['conn', this.conn, 'remote'], done);
        this.tryToConnect();
      }),
    );
  }

  async addIceCandidate(c: unknown): Promise<void> {
    play.say('candidate', this.conn, plain(c));
  }

  private tryToConnect(): void {
    const { d, traits, world } = play;
    const { other } = this;
    if (!other?.remote || !this.remote || !this.described || !other.described) return;
    if (d.odds(traits.blocked)) {
      if (d.odds(0.3))
        for (const pc of [this, other])
          world.plan(d.ms(500, 3000), async () => {
            if (pc.closed || pc.actor.gone) return;
            pc.connectionState = 'failed';
            await play.step(pc.actor, ['conn', pc.conn, 'failed'], () => pc.onconnectionstatechange?.());
          });
      return;
    }
    const after = d.ms(20, d.odds(0.1) ? 12_000 : 400);
    for (const pc of [this, other])
      for (const dc of pc.dcs)
        world.plan(after + d.ms(0, 40), async () => {
          if (pc.closed || pc.actor.gone || dc.readyState !== 'connecting') return;
          dc.readyState = 'open';
          await play.step(pc.actor, ['conn', pc.conn, 'opened', dc.id], () => dc.onopen?.());
        });
    if (d.odds(0.15)) world.plan(d.ms(3000, 15000), () => void (this.cut = other.cut = true));
  }

  getStats(): Promise<Map<string, object>> {
    play.say('ask kind', this.conn);
    const turn = this.turn || !!this.other?.turn;
    return new Promise((done) =>
      play.world.plan(play.d.ms(1, 600), async () => {
        this.used = true;
        if (this.closed || this.actor.gone) return;
        await play.step(this.actor, ['conn', this.conn, 'kind', turn], () =>
          done(
            new Map<string, object>([
              ['t', { type: 'transport', selectedCandidatePairId: 'p' }],
              ['p', { localCandidateId: 'l', remoteCandidateId: 'r' }],
              ['l', { candidateType: this.turn ? 'relay' : 'host' }],
              ['r', { candidateType: this.other?.turn ? 'relay' : 'srflx' }],
            ]),
          ),
        );
      }),
    );
  }

  close(): void {
    if (this.closed) return;
    this.closed = true;
    play.say('close', this.conn);
    for (const dc of this.dcs) {
      if (dc.readyState === 'open') dc.tellOther();
      dc.readyState = 'closed';
    }
  }
}

export const KEPT = 3;

export async function* cases(count: number): AsyncGenerator<{ ask: Json; got: Json }> {
  for (let at = 0; at < count; at++) {
    const small = count === KEPT;
    const d = dice((small ? 7000 : Number(process.env.SEED ?? 31)) + at * 7919);
    play = new Play(d);
    if (small) Object.assign(play.traits, { slow: false, spoiled: at === 1 ? 0.2 : 0, blocked: at === 2 ? 1 : 0 });
    play.world.install();
    Object.assign(globalThis, { RTCPeerConnection: FakePeer, __tf2P2pTest: servers });
    try {
      const host = play.actor('host', 'user-host', 'Hélène', hostOptions(d));
      play.addHost(host, null, false);
      const members = small ? 1 : 1 + d.upTo(4);
      for (let i = 0; i < members; i++)
        play.addMember(`user-${d.odds(0.1) ? 0 : i}`, `P${i}`, d.ms(50, small ? 100 : 4000));
      const drain = async () => {
        for (const pc of play.pcs) for (const dc of pc.dcs) await dc.drain();
        play.world.plan(40, drain);
      };
      play.world.plan(40, drain);
      const end = 1000 + (small ? 1150 + at * 120 : d.pick([6000, 15000, 40000]));
      await play.world.runUntil(end);
      for (const a of play.actors) a.ask.steps.push([end, 'end']);
      yield { ask: { wall: WALL, actors: play.actors.map((a) => a.ask) }, got: tiny(play.actors.map((a) => a.got)) };
    } finally {
      World.restore();
    }
  }
}
