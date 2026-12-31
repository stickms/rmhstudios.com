/**
 * RMHTube's sync maths, drift planner, clock and link rules in TypeScript, for the Rust ones to repeat
 * (`scripts/web-rs/traces.ts`). Each act is one call; the state is what it answered.
 */
import { createRng, pick, type Rng } from '@features/cursed-logic/engine/rng';
import { isNativeVideo, maybeRawMediaUrl, parseMedia, parseTimestamp, playableUrl, startOffset } from '@/lib/rmhtube/media';
import { acceptServerAnchor, extrapolate, isNewerAnchor } from '@/lib/rmhtube/sync-math';
import { observePosition, planSync, refineSeekLead } from '@/lib/rmhtube/sync-plan';
import type { VideoState } from '@/lib/rmhtube/types';
import { partyAct } from './trace-party';
import { room as roomAtFirst, roomAct } from './trace-room';

const num = (dice: Rng, from: number, to: number) => Math.round((from + dice.next() * (to - from)) * 1000) / 1000;
const flip = (dice: Rng, p = 0.5) => dice.next() < p;

function anchor(dice: Rng): VideoState {
  return {
    mode: flip(dice, 0.1) ? 'live' : 'vod',
    playing: flip(dice, 0.7),
    currentTime: num(dice, 0, 100),
    playbackRate: pick(dice, [0, 0.5, 1, 1, 1.5, 2]),
    updatedAt: 1_000_000 + Math.floor(num(dice, -5000, 5000)),
    stalled: flip(dice, 0.1),
    rev: Math.floor(num(dice, 0, 6)),
  };
}

const HOSTS = ['www.youtube.com', 'youtu.be', 'm.youtube.com', 'twitch.tv', 'player.twitch.tv', 'vimeo.com', 'cdn.example.org:8080', 'Example.COM', 'clips.twitch.tv'];
const PATHS = ['/watch', '/embed/dQw4w9WgXcQ', '/shorts/dQw4w9WgXcQ', '/live/dQw4w9WgXcQ', '/dQw4w9WgXcQ', '/playlist', '/@name', '/videos/12345', '/somechannel', '/chan/clip/x', '/76979871', '/a/b/film.mp4', '/stream.m3u8', '/x.mpd', '/my film.webm', '/', '/a/../song.mp3', '/vid'];
const QUERIES = ['', '?v=dQw4w9WgXcQ', '?v=short', '?v=dQw4w9WgXcQ&t=1m30s', '?t=90&v=dQw4w9WgXcQ&utm=1', '?list=PL1', '?channel=abc_123', '?video=v555', '?start=1:30', '?a=1%202'];
const HASHES = ['', '#t=42', '#t=1:02:03&x=1', '#.m3u8', '#t=0', '#t=nonsense'];
const STAMPS = ['90', '90.5', '90s', '1m30s', '1h2m3s', '1:30', '01:02:03', 'npt:90', '10,20', '', '0', '1:234', 'h', '5.5.5', '2m', '999999999'];

const url = (dice: Rng) =>
  `${pick(dice, ['https', 'https', 'http'])}://${pick(dice, HOSTS)}${pick(dice, PATHS)}${pick(dice, QUERIES)}${pick(dice, HASHES)}`;

/** As text, keys in order: `kit::json` reads no free value back. */
function sorted(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(sorted).join(',')}]`;
  if (value === null || typeof value !== 'object') return JSON.stringify(value);
  const keys = Object.keys(value).filter((k) => (value as Record<string, unknown>)[k] !== undefined).sort();
  return `{${keys.map((k) => `${JSON.stringify(k)}:${sorted((value as Record<string, unknown>)[k])}`).join(',')}}`;
}

export function* trace(seed: number): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const dice = createRng(seed);
  yield [{ out: '' }];
  for (let i = 0; i < 400; i++) {
    const kind = pick(dice, ['extrapolate', 'newer', 'accept', 'plan', 'plan', 'plan', 'observe', 'lead', 'media', 'media', 'stamp']);
    let act: Record<string, unknown>;
    let out: unknown;
    if (kind === 'extrapolate') {
      const state = anchor(dice);
      const serverNow = 1_000_000 + Math.floor(num(dice, -9000, 9000));
      act = { kind, state, serverNow };
      out = extrapolate(state, serverNow);
    } else if (kind === 'newer') {
      const a = anchor(dice);
      const b = anchor(dice);
      act = { kind, a, b };
      out = isNewerAnchor(a, b);
    } else if (kind === 'accept') {
      const a = anchor(dice);
      const b = anchor(dice);
      const pending = flip(dice) ? { baseRev: Math.floor(num(dice, 0, 6)), at: Math.floor(num(dice, 0, 9000)) } : null;
      const now = Math.floor(num(dice, 0, 12000));
      act = { kind, a, b, pending, now };
      out = acceptServerAnchor(a, b, pending, now);
    } else if (kind === 'plan') {
      const state = anchor(dice);
      const near = extrapolate(state, 1_000_000);
      const input = {
        state,
        serverNow: 1_000_000,
        sample: {
          position: Math.max(0, near + (flip(dice) ? num(dice, -0.6, 0.6) : num(dice, -5, 5))),
          paused: flip(dice),
          ended: flip(dice, 0.1),
          ready: flip(dice, 0.9),
          buffering: flip(dice, 0.15),
          rate: 1,
          seekableEnd: flip(dice, 0.3) ? num(dice, 0, 120) : null,
          seekableStart: flip(dice, 0.2) ? num(dice, 0, 30) : null,
        },
        canCorrect: flip(dice, 0.9),
        canNudge: flip(dice),
        force: flip(dice, 0.15),
        nudging: flip(dice),
        seekLeadS: flip(dice) ? num(dice, -1, 3) : 0,
      };
      act = { kind, input };
      out = planSync(input);
    } else if (kind === 'observe') {
      const previous = num(dice, 0, 100);
      const current = previous + num(dice, -1, 2);
      const elapsedMs = flip(dice, 0.1) ? 0 : Math.floor(num(dice, 100, 900));
      const rate = pick(dice, [0, 1, 1, 2]);
      const playing = flip(dice, 0.8);
      act = { kind, previous, current, elapsedMs, rate, playing };
      out = observePosition(previous, current, elapsedMs, rate, playing, 0.75);
    } else if (kind === 'lead') {
      const current = flip(dice, 0.3) ? 0 : num(dice, 0, 1.5);
      const leadUsed = num(dice, 0, 2);
      const driftAfter = num(dice, -2, 2);
      const rate = pick(dice, [0, 1, 2]);
      act = { kind, current, leadUsed, driftAfter, rate };
      out = refineSeekLead(current, leadUsed, driftAfter, rate);
    } else if (kind === 'media') {
      const raw = url(dice);
      const media = parseMedia(raw);
      act = { kind, raw };
      out = {
        media,
        playable: playableUrl(raw),
        start: startOffset(raw),
        maybeRaw: maybeRawMediaUrl(raw),
        native: media ? isNativeVideo(media.mediaType, media.url) : false,
      };
    } else {
      const raw = pick(dice, STAMPS);
      act = { kind, raw };
      out = parseTimestamp(raw);
    }
    yield [act, { out: sorted(out ?? null) }];
  }
  let room = roomAtFirst(dice);
  yield [{ kind: 'begin', room }, { out: sorted({ room, said: null }) }];
  for (let i = 0; i < 100; i++) {
    const [act, after, said] = roomAct(dice, room);
    room = after;
    yield [act, { out: sorted({ room: after, said }) }];
  }
  for (let i = 0; i < 80; i++) {
    const [act, out] = partyAct(dice);
    yield [act, { out: sorted(out ?? null) }];
  }
}
