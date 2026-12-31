/**
 * The listen server and its clock. The match in it is made up and does the same in both languages; timers fire late, the
 * match loads slowly or not at all, stands still, runs faster, breaks, moves to another map and is written down.
 */
import {
  ListenServer,
  type FromListenServer,
  type ListenHostOptions,
  type ToListenServer,
} from '@/lib/tf2-game/client/net/listen-server';
import type {
  MatchCommand,
  MatchHost,
  OutgoingPacket,
  PlayerInfo,
  RoomSummary,
} from '@/lib/tf2-game/server/match-host';
import { b64, dice, settle, type Dice } from './base';
import { command } from './peers';

type Json = unknown;

/** `Game` of `tests/listen.rs`. */
class Game implements MatchHost {
  private out: OutgoingPacket[] = [];
  private map = 'ctf_2fort';
  private readonly ids: number[] = [];
  constructor(
    private at: number,
    private readonly say: (...what: Json[]) => void,
    private readonly level: () => Promise<boolean>,
  ) {}
  addPlayer(id: number, info: PlayerInfo): void {
    this.say('add', id, info.name, info.spectate === true);
    if (!this.ids.includes(id)) this.ids.push(id);
  }
  removePlayer(id: number): void {
    this.say('remove', id);
    if (this.ids.includes(id)) this.ids.splice(this.ids.indexOf(id), 1);
  }
  onInput(id: number, packet: Uint8Array): void {
    this.say('input', id, b64(packet));
  }
  onCommand(id: number, cmd: MatchCommand): void {
    this.say('command', id, cmd.kind);
    if (cmd.kind === 'extra' && cmd.command === 'boom') throw new Error('boom');
  }
  resyncPlayer(id: number): void {
    this.say('resync', id);
  }
  changeLevel(map: string): Promise<boolean> {
    this.map = map;
    return this.level();
  }
  tickCount(): number {
    return this.at;
  }
  tick(): void {
    this.at++;
    const data = (n: number) => Uint8Array.from([n, this.at & 255, (this.at >> 8) & 255]);
    if (this.at % 2 === 0) for (const id of this.ids) this.out.push({ to: id, reliable: false, data: data(id) });
    if (this.at % 5 === 0) this.out.push({ to: 'all', reliable: true, data: data(0) });
  }
  drainOutgoing(): OutgoingPacket[] {
    return this.out.splice(0);
  }
  isEmpty(): boolean {
    return false;
  }
  summary(): RoomSummary {
    return {
      map: this.map,
      mode: 'ctf',
      tick: this.at,
      players: [],
      teamScores: [0, 0],
      round: { state: `round ${Math.floor(this.at / 90)}`, timeLeft: null },
    };
  }
  dispose(): void {}
}

interface Timer {
  at: number;
  seq: number;
  fn: () => void;
  every?: number;
}

async function one(d: Dice, long: boolean): Promise<{ ask: Json; got: Json }> {
  let now = d.ms(0, 5000);
  let seq = 0;
  let timers: Timer[] = [];
  const steps: Json[] = [];
  const got: Json[] = [];
  const later: { at: number; what: Json[]; run: () => void }[] = [];
  const say = (...what: Json[]) => void got.push(what);
  const set = (fn: () => void, ms: number, every?: number) => {
    const t = { at: now + ms, seq: seq++, fn, every };
    timers.push(t);
    return t;
  };
  const clear = (t: unknown) => void (timers = timers.filter((had) => had !== t));
  const local = d.odds(0.3) ? 3 : undefined;
  const host: ListenHostOptions = {
    ...(d.odds(0.6) ? { p2p: { upkeepMs: d.pick([33.3, 100.7]), checkpointMs: d.pick([0, 100.1, 700.9]) } } : {}),
    ...(d.odds(0.2) ? { restore: new ArrayBuffer(1) } : {}),
  };
  const fails = d.odds(0.1);
  const start = d.odds(0.3) ? 5000 : 0;
  let game: Game | null = null;
  const server = new ListenServer(
    () =>
      new Promise((done, fail) =>
        later.push({
          at: now + d.ms(0, 900),
          what: ['loaded', fails ? null : start],
          run: () => {
            if (fails) fail(new Error('no such map'));
            else
              done(
                (game = new Game(
                  start,
                  say,
                  () =>
                    new Promise((there) =>
                      later.push({ at: now + d.ms(1, 300), what: ['level'], run: () => there(true) }),
                    ),
                )),
              );
          },
        }),
      ),
    (m: FromListenServer) => {
      if (m.t === 'joined') say('joined', m.info);
      if (m.t === 'snapshot' || m.t === 'events') say(m.t, b64(m.data));
      if (m.t === 'summary') say('summary', m.summary.map, m.summary.tick);
      if (m.t === 'peer-frame')
        say(
          'peers',
          m.tick,
          m.packets.map((p) => [p.to === 'all' ? 0 : p.to, p.reliable, b64(p.data)]),
        );
      if (m.t === 'upkeep') say('upkeep');
      if (m.t === 'checkpoint') say('checkpoint', m.tick);
      if (m.t === 'closed') say('closed', m.reason, m.message);
    },
    {
      checkpointer: () => {
        say('write');
        const tick = d.odds(0.8) ? d.upTo(1000) : null;
        return new Promise((done) =>
          later.push({
            at: now + d.ms(1, 400),
            what: ['written', tick],
            run: () => done(tick === null ? null : { data: new ArrayBuffer(3), tick }),
          }),
        );
      },
      now: () => now,
      setTimer: (fn, ms) => set(fn, ms),
      clearTimer: clear,
      defer: (fn) => void set(fn, 0),
      // Its heartbeat is for a page that watches over a worker, which nobody does.
      heartbeatMs: 1e12,
      setInterval: (fn, ms) => set(fn, ms, ms),
      clearInterval: clear,
    },
  );
  const act = async (what: Json[], run: () => void) => {
    steps.push([now, ...what]);
    run();
    await settle();
    // Before the game is there, nothing tells the timers of the clock from the others.
    say('next', Math.min(...timers.filter((t) => t.at < 1e11).map((t) => t.at), Infinity) || null);
  };
  const tell = (m: ToListenServer, ...what: Json[]) => act([m.t, ...what], () => server.handle(m));
  const id = () => 1 + d.upTo(4);
  const end = now + (long ? d.pick([2000, 8000]) : 700);
  const opts = {
    matchId: 'ABC234',
    map: 'ctf_2fort',
    mode: 'ctf',
    name: 'Mine',
    maxPlayers: 8,
    botCount: 0,
    botDifficulty: 'easy',
    seed: 1,
  } as const;
  const ahead = () => (later.push({ at: now + d.ms(5, 200), what: ['act'], run: () => {} }), 0);
  await act(['start', { opts, local: local ?? null, beats: host.p2p ?? null, restored: !!host.restore }], () =>
    server.handle({ t: 'start', opts, playerName: 'Ada', host, localPlayerId: local }),
  );
  ahead();
  while (now < end) {
    timers.sort((a, b) => a.at - b.at || a.seq - b.seq);
    later.sort((a, b) => a.at - b.at);
    const timer = timers.find((t) => t.at < 1e11);
    if (timer && timer.at <= Math.max(now, later[0]!.at)) {
      // Late, as a busy browser is, and now and then very late.
      now = Math.max(now, timer.at + (d.odds(0.1) ? d.ms(0, d.odds(0.1) ? 400 : 12) : 0));
      steps.push([now, 'wake']);
      for (;;) {
        const due = timers.filter((t) => t.at <= now).sort((a, b) => a.at - b.at || a.seq - b.seq)[0];
        if (!due) break;
        timers = timers.filter((t) => t !== due);
        if (due.every !== undefined) timers.push(Object.assign(due, { at: now + due.every, seq: seq++ }));
        due.fn();
        await settle();
      }
      say('next', Math.min(...timers.filter((t) => t.at < 1e11).map((t) => t.at), Infinity) || null);
      continue;
    }
    const next = later.shift()!;
    now = Math.max(now, next.at);
    if (next.what[0] !== 'act') {
      await act(next.what, next.run);
      continue;
    }
    ahead();
    const kind = d.upTo(14);
    const bytes = d.bytes(1 + d.upTo(6));
    const data = bytes.slice().buffer;
    if (kind < 3) await tell({ t: 'input', data }, b64(bytes));
    else if (kind < 5) {
      const cmd = d.odds(0.03) ? ({ kind: 'extra', command: 'boom', args: [] } as const) : command(d);
      await tell({ t: 'command', cmd }, JSON.stringify(cmd));
    } else if (kind === 5) {
      const paused = d.odds(0.5);
      await tell({ t: 'pause', paused }, paused);
    } else if (kind === 6) await tell({ t: 'changelevel', map: 'pl_upward' }, 'pl_upward');
    else if (kind === 7) await tell({ t: 'checkpoint' });
    else if (kind === 8) {
      const scale = d.pick([0.5, 1, 2, 10, 50, 0, NaN]);
      await act(['timescale', scale], () => server.matchRunner.setTimescale(scale));
    } else if (kind === 9) {
      const [playerId, name] = [id(), 'Bob'];
      await tell(
        { t: 'peer-add', playerId, info: { name, ...(playerId === 2 ? { spectate: true } : {}) } },
        playerId,
        name,
      );
    } else if (kind === 10) {
      const playerId = id();
      await tell({ t: 'peer-remove', playerId }, playerId);
    } else if (kind === 11) {
      const playerId = id();
      await tell({ t: 'peer-input', playerId, data }, playerId, b64(bytes));
    } else if (kind === 12) {
      const [playerId, cmd] = [id(), command(d)];
      await tell({ t: 'peer-command', playerId, cmd }, playerId, JSON.stringify(cmd));
    } else if (d.odds(0.1)) {
      await tell({ t: 'stop' });
    } else {
      const playerId = id();
      await tell({ t: 'peer-resync', playerId }, playerId);
    }
  }
  void game;
  return { ask: steps, got };
}

export const KEPT = 8;

export async function* cases(count: number): AsyncGenerator<{ ask: Json; got: Json }> {
  for (let at = 0; at < count; at++) yield await one(dice(Number(process.env.SEED ?? 5) + at * 7919), count !== KEPT);
}
