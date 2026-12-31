/**
 * The client of a match, over a connection with delay, loss and reordering. The match is the TypeScript's own, in a room
 * of boxes. What arrives, and when, is the question; what the client makes of it is the answer, to the last bit: the
 * packets it sends, where it predicts itself and by how much it was wrong, the server's time, and where it draws the
 * others.
 */
import { IN_ATTACK, IN_ATTACK2, IN_DUCK, IN_JUMP, IN_RELOAD } from '@/lib/tf2-game/core/constants';
import { vec3 } from '@/lib/tf2-game/core/vec';
import { InputSender } from '@/lib/tf2-game/client/net/input';
import { InterpolationBuffer, RenderClock } from '@/lib/tf2-game/client/net/interpolation';
import { Prediction } from '@/lib/tf2-game/client/net/prediction';
import { SnapshotClient } from '@/lib/tf2-game/client/net/snapshot-client';
import {
  matchOptions,
  roomClientWorld,
  roomWorld,
  TICK_MS,
  WanderBrain,
} from '@/lib/tf2-game/server/match.test-support';
import { Tf2MatchHost } from '@/lib/tf2-game/server/tf2-match-host';
import type { NetRecord, NetSchema, NetValue } from '@/lib/tf2-game/sim/net-schema';
import { b64, dice, tiny, type Dice } from './base';

type Json = unknown;

const buf = new DataView(new ArrayBuffer(8));

/** FNV-1a over the bits of a record's numbers, and over its texts. */
function hash(values: readonly NetValue[]): number {
  let h = 0x811c9dc5;
  const byte = (b: number) => void (h = Math.imul(h ^ b, 0x01000193) >>> 0);
  for (const v of values) {
    if (typeof v === 'string') for (const b of Buffer.from(v)) byte(b);
    else {
      buf.setFloat64(0, Number(v) + 0, true);
      for (let i = 0; i < 8; i++) byte(buf.getUint8(i));
    }
  }
  return h;
}

/** The classes whose stock weapons are all in Rust. */
const CLASSES = ['scout', 'sniper', 'soldier', 'demoman', 'medic', 'heavy', 'pyro', 'spy'] as const;

function one(d: Dice, seconds: number, wild: boolean): { ask: Json; got: Json } {
  const cls = d.pick(CLASSES);
  const host = new Tf2MatchHost(matchOptions({ maxPlayers: 6, botCount: 2 }), {
    world: roomWorld(d.upTo(1000)),
    autoTeam: true,
    botBrain: (() => new WanderBrain(d.upTo(1000))) as never,
  });
  host.addPlayer(1, { name: 'Ada' });
  host.onCommand(1, { kind: 'class', cls });

  const client = new SnapshotClient();
  const sender = new InputSender();
  const world = roomClientWorld();
  const me = new Prediction(world, world.addPlayer('Ada'));
  const clock = new RenderClock();
  const buffer = new InterpolationBuffer();
  const known = new Set<number>();

  const steps: Json[] = [];
  const got: Json[] = [];
  const peers = d.odds(0.6);
  const [lag, jitter, loss] = [d.ms(5, 90), d.ms(0, peers ? 45 : 12), d.pick([0, 0.02, 0.15])];
  const shoots = d.odds(0.6);
  const coming: { at: number; what: 'snap' | 'rel'; data: Uint8Array }[] = [];
  const up: { at: number; data: Uint8Array }[] = [];
  const last = { rel: 0, snap: 0, up: 0 };

  const player = () => {
    const o = me.origin;
    const p = me.player;
    const w = p.activeWeapon() as unknown as Record<string, number | boolean> | null;
    const held = w && [
      w.defindex,
      w.clip,
      w.nextPrimaryAttack,
      w.nextSecondaryAttack,
      w.timeWeaponIdle,
      w.reloadMode,
      w.inReload,
      w.critBucket ?? null,
      w.vmActivitySeq ?? null,
    ];
    const state = [
      p.move.velocity.x,
      p.move.velocity.y,
      p.move.velocity.z,
      p.move.flags,
      p.move.duckTime,
      p.move.maxSpeed,
      p.activeSlot,
      p.lastSlot,
      p.ammo[1],
      p.ammo[2],
      p.cond.bits[0],
      p.lifeState,
    ];
    return [
      o.x,
      o.y,
      o.z,
      me.lastMisprediction,
      me.maxMisprediction,
      me.lastCorrection,
      me.snaps,
      me.pending,
      state,
      held,
    ];
  };
  const snap = (data: Uint8Array, now: number): Json => {
    const taken = client.onSnapshot(data);
    if (!taken) return null;
    const t = taken.tick * (TICK_MS / 1000);
    clock.onSnapshot(taken.tick, now);
    for (const key of taken.removed) {
      buffer.remove(key);
      known.delete(key);
    }
    client.forEachEntity((state) => {
      buffer.push(t, state);
      known.add(state.key);
    });
    const mine = client.localPlayer();
    if (mine && !wild)
      me.reconcile(
        { tick: taken.tick, ackCmd: taken.ackCmd, player: mine, weapons: client.localWeapons(), rules: client.rules() },
        now,
      );
    return [
      taken.tick,
      taken.baseTick,
      taken.ackCmd,
      taken.created,
      taken.updated,
      taken.removed,
      taken.cosmetic.map((e) => [e.tick, e.event.type]),
      player(),
    ];
  };
  let now = 0;
  const act = (what: Json[], run: () => Json) => {
    steps.push([now, ...what]);
    got.push(run());
  };
  const out: NetRecord = {};
  const frame = (): Json => {
    const at = clock.renderTime(now);
    buffer.prune(at);
    const offset = me.renderOffset(now, vec3());
    const shown = me.renderOrigin(now, vec3());
    const others = [...known]
      .sort((a, b) => a - b)
      .map((key) => {
        for (const k of Object.keys(out)) delete out[k];
        const how = buffer.sample(key, at, out);
        const { fields } = (buffer as unknown as { tracks: Map<number, { schema: NetSchema }> }).tracks.get(
          key,
        )!.schema;
        return [key, how, hash(how === 'none' ? [] : fields.map((f) => out[f.name]!))];
      });
    return [at, offset.x, offset.y, offset.z, shown.x, shown.y, shown.z, others];
  };

  let made = { yaw: 90, pitch: 0, forward: 450, side: 0, buttons: 0, weapon: 0 };
  let number = 0;
  let nextTick = TICK_MS;
  let nextCmd = 7;
  let nextFrame = 9.5;
  let held = false;
  const end = seconds * 1000;
  while (now < end) {
    coming.sort((a, b) => a.at - b.at);
    now = Math.min(nextTick, nextCmd, nextFrame, coming[0]?.at ?? Infinity);
    if (coming[0] && coming[0].at <= now) {
      const { what, data } = coming.shift()!;
      if (wild && d.odds(0.2)) data[d.upTo(data.length)]! ^= 1 << d.upTo(8);
      act([what, b64(data)], () => {
        if (what === 'snap') return snap(data, now);
        const read = client.onReliable(data);
        return [
          read && [read.tick, read.events.map((e) => e.event.type)],
          client.takeDeferred().map((held) => snap(held, now)),
        ];
      });
    } else if (nextTick <= now) {
      nextTick += TICK_MS;
      while (up[0] && up[0].at <= now) host.onInput(1, up.shift()!.data);
      if (d.odds(0.003)) host.playerOf(1)!.origin.x += 300;
      if (held) continue;
      host.tick();
      for (const p of host.drainOutgoing()) {
        if (p.to !== 1 && p.to !== 'all') continue;
        if (!p.reliable && d.odds(loss)) continue;
        const at = Math.round((now + lag + d.ms(-jitter / 2, jitter)) * 64) / 64;
        const what = p.reliable ? 'rel' : 'snap';
        // The hub's one stream keeps its order. Between peers only the reliable channel does.
        const floor = peers ? (p.reliable ? last.rel : 0) : Math.max(last.rel, last.snap);
        last[what] = Math.max(floor, at);
        coming.push({ at: Math.max(now, peers && !p.reliable ? at : last[what]), what, data: p.data.slice() });
      }
    } else if (nextCmd <= now) {
      nextCmd += TICK_MS;
      if (number++ % 20 === 0) {
        const press = [0, 0, IN_JUMP, IN_DUCK, ...(shoots ? [IN_ATTACK, IN_ATTACK, IN_ATTACK2, IN_RELOAD] : [])];
        made = {
          yaw: Math.round(d.next() * 36000) / 100,
          pitch: Math.round((d.next() * 60 - 30) * 100) / 100 + 0,
          forward: d.pick([450, 450, 0, -450]),
          side: d.pick([0, 0, 450, -450]),
          buttons: d.pick(press) | d.pick(press),
          weapon: shoots && d.odds(0.2) ? 1 + d.upTo(5) : 0,
        };
      }
      const { yaw, pitch, forward, side, buttons } = made;
      // The Spy's sapper is a building's weapon, and those are not in Rust yet.
      const weapon = number % 20 === 1 && !(cls === 'spy' && made.weapon === 2) ? made.weapon : 0;
      const turned = yaw + (number % 20) * 1.5;
      act(['cmd', turned, pitch, forward, side, buttons, weapon], () => {
        const cmd = sender.createCommand(client.ackTick + 7, (c) => {
          c.viewAngles.x = pitch;
          c.viewAngles.y = turned;
          c.forwardMove = forward;
          c.sideMove = side;
          c.buttons = buttons;
          c.weaponSelect = weapon;
        });
        me.addCommand(cmd);
        const packet = sender.packet(client.ackTick, 4)!;
        if (!d.odds(loss)) {
          const at = now + lag + d.ms(0, jitter);
          last.up = Math.max(last.up, at);
          up.push({ at: last.up, data: packet });
        }
        return [b64(packet), player()];
      });
    } else {
      nextFrame += d.pick([8, 16.671875, 16.671875, 33.34375]);
      if (d.odds(0.004)) {
        held = !held;
        act([held ? 'hold' : 'release'], () => (held ? clock.hold(now) : clock.release(now), null));
      }
      if (d.odds(0.002)) act(['resync'], () => (clock.resync(), null));
      if (d.odds(0.002)) {
        const rate = d.pick([0.5, 1, 2]);
        act(['rate', rate], () => (clock.setRate(rate), null));
      }
      if (d.odds(0.005)) act(['teleported', 2], () => (buffer.teleported(2), null));
      act(['frame'], frame);
    }
  }
  act(['end'], () => {
    const s = client.stats;
    const { errors: e } = s;
    return [
      [
        s.snapshots,
        s.snapshotBytes,
        s.reliablePackets,
        s.reliableBytes,
        s.stale,
        e.malformed,
        e['no-baseline'],
        e['unknown-schema'],
        e['unknown-string'],
        e.reliable,
      ],
      [...client.roster.values()].map((r) => [r.entity, r.name, r.bot]).sort((a, b) => Number(a[0]) - Number(b[0])),
      [...client.scores.values()].map((r) => [r.entity, r.score, r.kills]).sort((a, b) => a[0]! - b[0]!),
      client.mapEndsAt,
      client.localEntity,
    ];
  });
  return { ask: { wild, steps }, got: tiny(got) };
}

export const KEPT = 2;

export function* cases(count: number): Generator<{ ask: Json; got: Json }> {
  for (let at = 0; at < count; at++) {
    const small = count === KEPT;
    const d = dice(Number(process.env.SEED ?? 5) + at * 7919);
    yield one(d, small ? 2.2 : d.pick([6, 12, 20]), at % 6 === 5);
  }
}
