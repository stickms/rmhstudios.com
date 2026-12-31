/** Everything a stranger sends, right and wrong: frames, headers, the hub's payloads and the control messages. */
import { SequenceMeter } from '@/lib/tf2-game/net/p2p/loss';
import { cleanChat } from '@/lib/tf2-game/net/p2p/host-session';
import { toMatchCommand, zHostToPeer, zPeerToHost } from '@/lib/tf2-game/net/p2p/control';
import {
  decodeRelay,
  encodeRelay,
  zP2pAdmitted,
  zP2pClosed,
  zP2pHosted,
  zP2pJoinRequest,
  zP2pMigrating,
  zP2pPeerLeft,
  zP2pPromoted,
  zP2pRelayReady,
  zP2pSignalIn,
} from '@/lib/tf2-game/net/p2p/signal';
import {
  decodeControl,
  decodePing,
  encodePing,
  frameReliable,
  readSequence,
  ReliableAssembler,
  sequenced,
  tagged,
} from '@/lib/tf2-game/net/p2p/wire';
import { resolveIceServers } from '@/lib/shared/p2p/ice';
import { b64, dice, spoil, tiny, type Dice } from './base';
import { command } from './peers';

type Json = unknown;
type Schema = { safeParse: (v: unknown) => { success: boolean; data?: unknown } };

const SCHEMAS: Record<string, Schema> = {
  admitted: zP2pAdmitted,
  closed: zP2pClosed,
  hosted: zP2pHosted,
  request: zP2pJoinRequest,
  migrating: zP2pMigrating,
  left: zP2pPeerLeft,
  promoted: zP2pPromoted,
  ready: zP2pRelayReady,
  signal: zP2pSignalIn,
};

const PEER = 'aB3dE6gH1jK4';

function payload(d: Dice, kind: string): Record<string, Json> {
  const code = 'ABC234';
  const some = (of: Record<string, Json>) => Object.fromEntries(Object.entries(of).filter(() => d.odds(0.6)));
  const url = () =>
    d.pick(['stun:a.example:3478', 'turns:b.example', 'http://x', 'turn:with space', `stun:${'x'.repeat(260)}`]);
  const good = () => d.pick(['stun:a.example:3478', 'turns:b.example']);
  const ice = Array.from({ length: d.upTo(4) }, () => ({
    urls: d.odds(0.5) ? good() : [good(), d.odds(0.2) ? url() : good()],
    ...some({ username: 'u', credential: 'c' }),
  }));
  const hosted = {
    code,
    token: 'x'.repeat(24),
    hostName: 'Ada',
    hostUserId: 'u1',
    resumed: d.odds(0.5),
    relay: { maxPeers: 4, bytesPerSec: 32768 },
    ...some({ ice }),
  };
  switch (kind) {
    case 'admitted':
      return {
        code,
        peerId: PEER,
        host: 'Ada',
        map: 'ctf_2fort',
        mode: d.pick(['ctf', 'cp_ad', 'de', 'zz']),
        name: 'Room',
        maxPlayers: d.pick([2, 24, 1, 25]),
        ...some({ game: d.pick(['tf2', 'csgo', 'hl2']), ice }),
      };
    case 'closed':
      return {
        code,
        reason: d.pick(['host-left', 'host-closed', 'kicked', 'refused', 'full', 'relay-overflow', 'why']),
      };
    case 'hosted':
      return hosted;
    case 'promoted':
      return { hosted, previousHost: 'Bob' };
    case 'request':
      return {
        code,
        peerId: PEER,
        userId: d.pick(['u2', '', 'u'.repeat(128), 'u'.repeat(129)]),
        name: d.pick(['Eve', '', 'é'.repeat(64), '🎩'.repeat(33)]),
        ...some({ spectate: d.odds(0.5), canHost: d.odds(0.5) }),
      };
    case 'migrating':
      return { code, host: 'Eve' };
    case 'left':
      return { peerId: PEER };
    case 'ready':
      return { code, peerId: PEER, slot: d.pick([1, 127, 0, 128, 5]) };
    default: {
      const candidate = d.odds(0.2)
        ? null
        : {
            candidate: d.pick(['candidate:1', '', 'c'.repeat(513)]),
            ...some({
              sdpMid: d.pick(['0', null]),
              sdpMLineIndex: d.pick([0, 16, 17, null]),
              usernameFragment: d.pick(['ab', null]),
            }),
          };
      const description = {
        type: d.pick(['offer', 'answer', 'rollback']),
        sdp: d.pick(['v=0', '', 's'.repeat(16_384), 's'.repeat(16_385)]),
      };
      return {
        code,
        from: d.pick(['host', PEER, 'guest']),
        ...(d.odds(0.5) ? { candidate } : { description }),
        ...(d.odds(0.05) ? { candidate, description } : {}),
      };
    }
  }
}

const said = (d: Dice): Json => {
  const chat = {
    from: d.pick([0, 3, -1, 1.5]),
    name: 'Ada',
    text: d.pick(['hi', '"\\\u2028', 'x'.repeat(255)]),
    teamOnly: d.odds(0.5),
    team: d.upTo(5),
    at: 1.76e12 + 0.5,
  };
  const info = {
    code: 'ABC234',
    playerId: d.pick([1, 10_000, 0]),
    map: 'ctf_2fort',
    mode: 'ctf',
    name: 'Room',
    maxPlayers: 12,
    serverTick: d.pick([0, 123456, -1]),
    tickInterval: d.pick([0.015, 1, 0, 1.5]),
  };
  const peers = Array.from({ length: d.pick([0, 2, 24, 25]) }, () => ({
    entity: d.pick([0, 5, 4096]),
    link: d.pick(['host', 'direct', 'turn', 'relayed']),
    ...(d.odds(0.5) ? { pingMs: 12.5, loss: d.pick([0, 0.125, 1]) } : {}),
  }));
  return d.pick<Json>([
    { t: 'joined', info },
    { t: 'chat', message: chat },
    { t: 'peers', peers },
    { t: 'closed', reason: d.pick(['host-left', 'migrating', 'congested', 'x']) },
  ]);
};

function one(d: Dice): { ask: Json; got: Json } {
  const kind = d.upTo(8);
  if (kind < 3) {
    const name = d.pick(Object.keys(SCHEMAS));
    let of: Json = payload(d, name);
    for (let n = d.pick([0, 1, 1, 2]); n > 0; n--) of = spoil(d, of);
    const parsed = SCHEMAS[name]!.safeParse(of);
    const servers =
      parsed.success && name === 'admitted' ? resolveIceServers((parsed.data as { ice?: unknown }).ice) : null;
    const list = servers?.map((s) => ({ ...s, urls: [s.urls].flat() })) ?? null;
    return { ask: [name, of], got: [parsed.success ? flat(parsed.data) : null, list] };
  }
  if (kind < 5) {
    const host = kind === 3;
    let of = host ? said(d) : d.odds(0.1) ? { t: 'leave' } : { t: 'cmd', cmd: command(d, true) };
    for (let n = d.pick([0, 0, 1, 1, 2]); n > 0; n--) of = spoil(d, of);
    let text = JSON.stringify(of);
    if (d.odds(0.05))
      text = d.pick([
        text.slice(0, -1),
        `${text} `,
        `${text}x`,
        '[['.repeat(9),
        '',
        '"\\ud800"',
        text.replace('Ada', 'A\\ud83d'),
      ]);
    const bytes = tagged(d.odds(0.02) ? 0x20 : 0x21, new TextEncoder().encode(text));
    const parsed = (host ? zHostToPeer : zPeerToHost).safeParse(decodeControl(bytes));
    let got: Json = parsed.success ? parsed.data : null;
    if (got && !host && (got as { t: string }).t === 'cmd')
      got = { t: 'cmd', cmd: toMatchCommand((got as { cmd: never }).cmd) };
    // Half of a pair cannot be in a text of Rust's. It has the sign for what is no character.
    return {
      ask: [host ? 'said' : 'asked', b64(bytes)],
      got: got && JSON.parse(JSON.stringify(got).replace(/\\ud[89a-f][0-9a-f]{2}/g, '\ufffd')),
    };
  }
  if (kind === 5) {
    // Messages in frames, with something wrong in one of them now and then.
    const frames: Uint8Array[] = [];
    for (let n = 1 + d.upTo(3); n > 0; n--)
      frames.push(...frameReliable(d.bytes(d.pick([1, 60, 16_000, 16_001, 33_000])), d.upTo(9)));
    if (d.odds(0.6)) {
      const at = d.upTo(frames.length);
      const f = frames[at]!.slice(0, d.odds(0.3) ? d.upTo(12) : undefined);
      if (f.length) f[d.upTo(Math.min(10, f.length))] = d.pick([0, 1, 2, 0x10, 0x11, 255]);
      if (d.odds(0.2)) frames.splice(at, 1);
      else frames[at] = f;
    }
    const short = (f: Uint8Array) => (f.length > 200 ? [b64(f.subarray(0, 200)), f.length] : [b64(f), f.length]);
    const whole = frames.map((f) =>
      f.length > 200 ? Uint8Array.from({ length: f.length }, (_, i) => (i < 200 ? f[i]! : i & 255)) : f,
    );
    const assembler = new ReliableAssembler();
    const got: Json[] = [];
    for (const f of whole) {
      const m = assembler.push(f);
      got.push(m === false ? false : m && [m.length, sum(m)]);
      if (m === false) break;
    }
    return { ask: ['frames', whole.map(short)], got };
  }
  if (kind === 6) {
    const bytes = d.pick([
      encodePing(3, d.upTo(2 ** 32), d.ms(0, 1e7)),
      encodePing(4, d.upTo(9), d.ms(0, 1e7), d.upTo(1e6)),
      encodeRelay(d.upTo(300), d.odds(0.5), d.bytes(d.upTo(5))),
      sequenced(1, d.upTo(65536), d.ms(0, 1e9), d.upTo(300), d.bytes(d.upTo(5))),
      d.bytes(d.pick([0, 1, 5, 6, 13, 21])),
    ]);
    if (bytes.length && d.odds(0.3)) bytes[d.upTo(bytes.length)] = d.upTo(256);
    const relay = decodeRelay(bytes);
    const head = readSequence(bytes);
    const ping = decodePing(bytes);
    const text = d.pick([
      '  a\u0000b\u007f ',
      'z'.repeat(200),
      'é✓'.repeat(90),
      '\u0085x\u0085',
      '\ufeff\u2003 y',
      '\u0001',
    ]);
    return {
      ask: ['bytes', b64(bytes), text],
      got: [
        relay && [relay.slot, relay.reliable, b64(relay.payload)],
        head && [head.seq, head.sentMs, head.choke],
        ping && [ping.seq, ping.sentAt, ping.tick],
        cleanChat(text),
      ],
    };
  }
  const meter = new SequenceMeter();
  const ask: number[][] = [];
  const got: Json[] = [];
  let seq = d.pick([0, 65_500, d.upTo(65536)]);
  let now = d.ms(0, 100_000);
  for (let n = 20 + d.upTo(400); n > 0; n--) {
    seq += d.odds(0.9) ? 1 : d.pick([0, 2, 5, -3, -200, 130, 40_000]);
    now += d.ms(0, 40);
    const row = [seq & 0xffff, Math.floor(now - d.ms(20, 60)) & 0xffff, d.odds(0.9) ? 0 : d.upTo(256), now];
    ask.push(row);
    meter.record(row[0]!, row[1]!, row[2]!, row[3]!);
    got.push([meter.loss, meter.choke, meter.jitterMs, meter.received]);
  }
  return { ask: ['meter', ask], got };
}

const sum = (b: Uint8Array) => b.reduce((h, v) => Math.imul(h ^ v, 0x01000193) >>> 0, 0x811c9dc5);

/** What `tests/wire.rs` has of a payload: a missing flag of a request reads as what it means. */
function flat(of: unknown): Json {
  const v = structuredClone(of) as Record<string, never>;
  if ('userId' in v) return { ...v, spectate: v.spectate === true, canHost: v.canHost !== false };
  const servers = (all?: { urls: string | string[] }[]) => all?.map((s) => ({ ...s, urls: [s.urls].flat() }));
  const hosted = (h: Record<string, never>) => ({
    code: h.code,
    token: h.token,
    hostName: h.hostName,
    hostUserId: h.hostUserId,
    resumed: h.resumed,
    ice: servers(h.ice) ?? null,
  });
  if ('hosted' in v) return { hosted: hosted(v.hosted), previousHost: v.previousHost };
  if ('token' in v) return hosted(v);
  if ('host' in v && 'peerId' in v) return { ...v, ice: servers(v.ice) ?? null };
  return v;
}

export const KEPT = 60;

export function* cases(count: number): Generator<{ ask: Json; got: Json }> {
  for (let at = 0; at < count; at++) {
    const c = one(dice(Number(process.env.SEED ?? 11) + at * 7919));
    // The kept ones are to stay small.
    if (count === KEPT && JSON.stringify(c.ask).length > 2500)
      yield { ask: ['bytes', '', 'x'], got: [null, null, null, 'x'] };
    else yield { ask: c.ask, got: tiny(c.got) };
  }
}
