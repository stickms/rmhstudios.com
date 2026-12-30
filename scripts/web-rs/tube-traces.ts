/**
 * The pure rules of RMHTube, asked of the TypeScript and of the Rust hub with the same arguments
 * (`web-rs/crates/tube/examples/trace.rs`): media links, sync maths, sanitising, subtitles, bingo, payouts, playlist
 * planning, slow mode, the address guard, every socket schema, and the table of rate limits.
 *
 *   pnpm exec tsx scripts/web-rs/tube-traces.ts [seed] [rounds]
 */
import { spawnSync } from "node:child_process";
import { isDeepStrictEqual } from "node:util";
import { z } from "zod";
import * as media from "../../lib/rmhtube/media";
import * as schemas from "../../lib/rmhtube/schemas";
import * as party from "../../lib/rmhtube/party";
import {
  classifyContentType,
  probedMedia,
  sniffMedia,
} from "../../lib/rmhtube/probe.server";
import { isPrivateIp } from "../../lib/ssrf-guard.server";
import { sanitizeString } from "../../lib/rmhtube/utils";
import { isRemovedRoomName } from "../../lib/rmhtube/room-reports";
import {
  normalizeCueText,
  normalizeLabel,
  normalizeLang,
  validateCues,
} from "../../lib/rmhtube/subtitles";
import { makeCard, verifyBingo } from "../../lib/rmhtube/bingo";
import { planPlaylistQueue } from "../../lib/rmhtube/playlist-queue";
import { extrapolate } from "../../lib/rmhtube/sync-math";
import { SlowModeGate, DEFAULT_SLOW_MODE } from "../../lib/spaces/slow-mode";
import { PROTOCOL_VERSION } from "../../lib/shared/realtime/protocol";
import { config } from "../../server/rmhtube/config";
import { C2S } from "../../lib/rmhtube/events";
import { slowModeEvents } from "../../lib/safety/slow-mode-events";

let seed = Number(process.argv[2] ?? 1) >>> 0 || 1;
const rounds = Number(process.argv[3] ?? 4000);
const random = () => {
  seed ^= seed << 13;
  seed >>>= 0;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  seed >>>= 0;
  return seed / 4294967296;
};
const below = (n: number) => Math.floor(random() * n);
const pick = <T>(list: readonly T[]): T => list[below(list.length)]!;
const many = <T>(most: number, one: () => T): T[] =>
  Array.from({ length: below(most + 1) }, one);

const PIECES = [
  "a",
  "B",
  "z",
  "0",
  "7",
  " ",
  "  ",
  "\t",
  "\n",
  "\r\n",
  "<",
  ">",
  "&",
  '"',
  "'",
  "/",
  "!",
  "?",
  "-",
  "_",
  ".",
  ":",
  ";",
  "=",
  "%",
  "#",
  "+",
  "&amp;",
  "&lt;",
  "&gt;",
  "&nbsp;",
  "&lrm;",
  "<b>",
  "</i>",
  "<!--",
  "é",
  "ß",
  "İ",
  "①",
  "😂",
  "\u00a0",
  "\u2028",
  "\u202e",
  "\u2066",
  "\u200f",
  "\ufeff",
  "\u0000",
  "\u0007",
  "\u0085",
  "\u3000",
  "\u007f",
];
const text = (most = 12) => many(most, () => pick(PIECES)).join("");

const HOSTS = [
  "youtube.com",
  "www.youtube.com",
  "m.youtube.com",
  "music.youtube.com",
  "youtube-nocookie.com",
  "youtu.be",
  "YouTube.com",
  "twitch.tv",
  "www.twitch.tv",
  "go.twitch.tv",
  "player.twitch.tv",
  "clips.twitch.tv",
  "vimeo.com",
  "player.vimeo.com",
  "example.com",
  "cdn.example.co.uk:8443",
  "user:pw@host.test",
  "127.0.0.1",
  "0x7f.1",
  "[::1]",
  "ex%41mple.com",
  "bücher.de",
  "www.www.youtube.com",
  "youtube.com.",
  "host.test:99999",
  "",
];
const ID = [
  "dQw4w9WgXcQ",
  "aaaaaaaaaaa",
  "short",
  "twelve_chars",
  "a-b_c-d_e-f",
  "123456",
  "some_channel",
  "ab",
  "v123456",
];
const PATHS = [
  "/",
  "/watch",
  "/watch/",
  "/embed/",
  "/v/",
  "/shorts/",
  "/live/",
  "/watch/",
  "/playlist",
  "/videos/",
  "/video/",
  "/@handle",
  "/results",
  "/channel/clip/",
  "/a/b.mp4",
  "/x.MP4",
  "/x.m3u8",
  "/x.mpd",
  "/x.webm",
  "/x.ogg",
  "/x.ogv",
  "/x.mp3",
  "/file%20name.mp4",
  "/bad%.mp4",
  "/bad%FF.mp4",
  "/%C3%A9.mp4",
  "/dir.mp4/",
  "/no-extension",
  "/a b.mp4",
  "/é.mov",
  "/..",
  "/a/../b.m4a",
  "\\back\\slash.mp4",
];
const TIMES = [
  "90",
  "90.5",
  "0",
  "-4",
  "1m30s",
  "1h2m3s",
  "2h",
  "90s",
  "1.5s",
  "1:30",
  "01:02:03",
  "1:2:3",
  "1:300",
  "npt:90",
  "NPT:1:30",
  "10,20",
  " 12 ",
  "1h2m3",
  "m",
  "",
  "999999999",
  "1e3",
  "0x10",
  "1.",
  ".5",
  "12:30.5",
  "1:02.250",
  "100h",
  "5S",
  "3M2S",
];
const QUERY = () =>
  pick([
    "",
    `?v=${pick(ID)}`,
    `?v=${pick(ID)}&t=${pick(TIMES)}`,
    `?list=PL123&start=${pick(TIMES)}`,
    `?channel=${pick(ID)}`,
    `?video=${pick(ID)}`,
    `?t=${pick(TIMES)}&x=a%20b+c`,
    "?a=1&a=2",
    "?q=%zz",
    "?q=a'b\"c",
    "?list=",
    "?t=5&start=9&keep=~*",
  ]);
const FRAGMENT = () =>
  pick([
    "",
    "#",
    `#t=${pick(TIMES)}`,
    "#.m3u8",
    `#x&t=${pick(TIMES)}&y`,
    "##t=3",
    "#t=%31%30",
    "#t=%",
    '#a b<>`"',
    "#é",
  ]);
const link = () => {
  if (random() < 0.05) return text(10);
  const scheme = pick([
    "https://",
    "http://",
    "https://",
    "https://",
    "ftp://",
    "javascript:",
    "data:",
    "HTTPS://",
    "https:",
    " https://",
    "https://\t",
  ]);
  const path = pick(PATHS);
  const tail =
    /\/(embed|v|shorts|live|watch|videos|video|clip)\/$/.test(path) ||
    path === "/"
      ? pick(["", ...ID])
      : "";
  return `${scheme}${pick(HOSTS)}${path}${tail}${pick(["", "", "/", "/extra"])}${QUERY()}${FRAGMENT()}${pick(["", "", " ", "\n"])}`;
};

const address = () => {
  if (random() < 0.5) {
    const first = pick([
      0, 1, 8, 9, 10, 100, 126, 127, 128, 169, 172, 191, 192, 193, 198, 203,
      223, 224, 239, 240, 255,
    ]);
    const second = pick([
      0, 1, 15, 16, 18, 19, 31, 32, 63, 64, 127, 128, 167, 168, 169, 253, 254,
      255,
    ]);
    return `${first}.${second}.${below(256)}.${below(256)}`;
  }
  const head = pick([
    "",
    "0",
    "1",
    "64:ff9b",
    "64:ff9b:1",
    "100",
    "2001",
    "2001:db8",
    "2002",
    "2606:4700",
    "fc00",
    "fdff",
    "fe80",
    "febf",
    "fec0",
    "ff02",
    "2a06",
    "fe00",
    "fbff",
  ]);
  const group = () =>
    pick([
      "0",
      "1",
      "ffff",
      "7f00",
      "a00",
      "c0a8",
      "a9fe",
      "808",
      below(65536).toString(16),
    ]);
  const shape = below(4);
  if (shape === 0) return `${head}::${group()}:${group()}`;
  if (shape === 1)
    return `${head}::ffff:${pick(["127.0.0.1", "10.1.2.3", "8.8.8.8", `${group()}:${group()}`])}`;
  if (shape === 2)
    return `::${pick(["", "1", "ffff:0:1", `${group()}:${group()}`, "192.168.0.1"])}`;
  return Array.from({ length: 8 }, (_, i) =>
    i === 0 && head && !head.includes(":") ? head : group(),
  ).join(":");
};

const WORDS = [
  "one",
  "two",
  "three",
  " two ",
  "",
  "é",
  "😂",
  "wait go back",
  "x",
];
const pool = () =>
  Array.from({ length: below(50) + 10 }, (_, i) =>
    random() < 0.15 ? pick(WORDS) : `square ${i}`,
  );

const SlowSetSchema = z.object({ seconds: z.number().int().min(0).max(300) });
const Empty = z.object({}).optional();
const SCHEMAS: Record<string, z.ZodType> = {
  [C2S.ROOM_CREATE]: schemas.CreateRoomSchema,
  [C2S.ROOM_JOIN]: schemas.JoinRoomSchema,
  [C2S.ROOM_LEAVE]: Empty,
  [C2S.ROOM_KICK]: schemas.KickMemberSchema,
  [C2S.ROOM_TRANSFER_HOST]: schemas.TransferHostSchema,
  [C2S.ROOM_UPDATE_SETTINGS]: schemas.UpdateSettingsSchema,
  [C2S.ROOM_BROWSE]: schemas.BrowseRoomsSchema,
  [C2S.ROOM_SET_LEADER]: schemas.SetLeaderSchema,
  [C2S.ROOM_BAN]: schemas.BanSchema,
  [C2S.ROOM_UNBAN]: schemas.UnbanSchema,
  [C2S.ROOM_CREATE_INVITE]: schemas.CreateInviteSchema,
  [C2S.ROOM_SET_STATUS]: schemas.SetStatusSchema,
  [C2S.ROOM_CHECK_HISTORY]: schemas.CheckHistorySchema,
  [C2S.ROOM_REQUEST_CONTROL]: Empty,
  [C2S.PARTY_SYNC]: Empty,
  [C2S.PARTY_PREDICT_OPEN]: party.PredictOpenSchema,
  [C2S.PARTY_PREDICT_PICK]: party.PredictPickSchema,
  [C2S.PARTY_PREDICT_RESOLVE]: party.PredictResolveSchema,
  [C2S.PARTY_BINGO_START]: party.BingoStartSchema,
  [C2S.PARTY_BINGO_CALL]: party.BingoCallSchema,
  [C2S.PARTY_BINGO_CLAIM]: Empty,
  [C2S.PARTY_BINGO_END]: Empty,
  [C2S.SYNC_HOST_STATE]: schemas.HostStateSchema,
  [C2S.SYNC_PLAY]: schemas.PlaybackEdgeSchema,
  [C2S.SYNC_PAUSE]: schemas.PlaybackEdgeSchema,
  [C2S.SYNC_SEEK]: schemas.SeekSchema,
  [C2S.SYNC_SET_SPEED]: schemas.SetSpeedSchema,
  [C2S.SYNC_PING]: schemas.PingSchema,
  [C2S.SYNC_REQUEST]: Empty,
  [C2S.SYNC_STALL]: schemas.StallSchema,
  [C2S.QUEUE_ADD]: schemas.QueueAddSchema,
  [C2S.QUEUE_ADD_PLAYLIST]: schemas.QueueAddPlaylistSchema,
  [C2S.QUEUE_REMOVE]: schemas.QueueRemoveSchema,
  [C2S.QUEUE_REORDER]: schemas.QueueReorderSchema,
  [C2S.QUEUE_PLAY_ITEM]: schemas.QueuePlayItemSchema,
  [C2S.QUEUE_SKIP]: schemas.QueueSkipSchema,
  [C2S.QUEUE_VOTE_SKIP]: Empty,
  [C2S.QUEUE_META]: schemas.QueueMetaSchema,
  [C2S.REACTION_SEND]: schemas.ReactionSchema,
  [C2S.QUEUE_VOTE]: schemas.QueueVoteSchema,
  [C2S.QUEUE_SHUFFLE]: Empty,
  [C2S.SUBTITLE_ADD]: schemas.SubtitleAddSchema,
  [C2S.SUBTITLE_REMOVE]: schemas.SubtitleRemoveSchema,
  [C2S.ROOM_CHAT]: schemas.ChatSchema,
  [slowModeEvents("tube").SET]: SlowSetSchema,
  [C2S.CHAT_TYPING]: Empty,
  [C2S.CHAT_REACT]: schemas.ChatReactSchema,
  [C2S.CHAT_PIN]: schemas.ChatPinSchema,
};

const string = () =>
  pick([
    "",
    "a",
    "abc",
    "ABC234",
    "ab cd",
    "  x  ",
    "   ",
    "x".repeat(
      pick([
        7, 8, 9, 12, 13, 24, 25, 32, 33, 40, 41, 60, 61, 64, 65, 100, 101, 120,
        121, 200, 201, 256, 257, 300, 301, 4000, 4001,
      ]),
    ),
    "😂".repeat(pick([4, 5, 30, 33, 150, 151])),
    "watching",
    "afk",
    "brb",
    "yes",
    "no",
    "cancel",
    "1h",
    "6h",
    "24h",
    "7d",
    "never",
    "👍",
    "❤️",
    "🔥",
    "❤",
    "cabcdefg1",
    "Cabc123",
    "c123456",
    "https://example.com",
    " https://exa\tmple.com/x ",
    "http://",
    "foo:bar",
    "not a url",
    "https://" + "a".repeat(2040) + ".com",
    "https://" + "a".repeat(2036),
    "mailto:a@b.c",
    "//x",
    "http://[::1",
    link(),
    text(),
  ]);
const scalar = (): unknown =>
  pick([
    () => string(),
    () => string(),
    () => string(),
    () => null,
    () => true,
    () => false,
    () => 0,
    () => 1,
    () => -1,
    () => 0.25,
    () => 0.24,
    () => 4,
    () => 4.01,
    () => 2,
    () => 50,
    () => 51,
    () => 100,
    () => 101,
    () => 300,
    () => 301,
    () => 100000,
    () => 100001,
    () => 172800,
    () => 172801,
    () => 86400,
    () => 86401,
    () => 1.5,
    () => 2 ** 53,
    () => 1e300,
    () => below(1000),
    () => ({}),
    () => [],
  ])();
const KEYS: Record<string, string[]> = {
  any: [
    "settings",
    "name",
    "roomId",
    "password",
    "targetUserId",
    "limit",
    "reason",
    "expiresIn",
    "maxUses",
    "status",
    "roomIds",
    "question",
    "choice",
    "points",
    "outcome",
    "pool",
    "square",
    "playing",
    "currentTime",
    "playbackRate",
    "timestamp",
    "stalled",
    "live",
    "time",
    "speed",
    "clientTime",
    "url",
    "title",
    "playlistId",
    "itemId",
    "newPosition",
    "duration",
    "emoji",
    "label",
    "lang",
    "cues",
    "subtitleId",
    "content",
    "replyToId",
    "mentions",
    "messageId",
    "seconds",
  ],
  settings: [
    "isPublic",
    "maxMembers",
    "allowMemberQueue",
    "allowMemberSkip",
    "autoPlay",
    "password",
    "queueVoting",
    "autoSortByVotes",
    "loopQueue",
    "customReactions",
    "waitForSlowPeers",
  ],
};
/** A payload that is often right, so that both sides are asked about what is let in as well as what is not. */
const valid: Record<string, () => unknown> = {
  settings: () =>
    Object.fromEntries(
      many(5, () => {
        const k = pick(KEYS.settings!);
        return [
          k,
          random() < 0.3
            ? scalar()
            : ((
                {
                  maxMembers: pick([2, 20, 50]),
                  password: pick(["pw", null, ""]),
                  customReactions: pick([null, ["a", "b", "c", "d"], ["a"]]),
                } as Record<string, unknown>
              )[k] ?? pick([true, false])),
        ];
      }),
    ),
  name: string,
  roomId: () => pick(["ABC234", "abc234", "a b", "x".repeat(65)]),
  targetUserId: string,
  limit: () => pick([1, 20, 50, 51, 0]),
  expiresIn: () => pick(["1h", "24h", "never", "2h"]),
  maxUses: () => pick([0, 5, 100, 101]),
  status: () => pick(["watching", "afk", "brb", "x"]),
  roomIds: () => many(22, () => pick(["A", "ABC234", ""])),
  question: () => pick(["will it?", " ab ", "abc", "x".repeat(121)]),
  choice: () => pick(["yes", "no", "maybe"]),
  points: () => pick([1, 100, 0, 1.5, 100001]),
  outcome: () => pick(["yes", "no", "cancel", ""]),
  pool: () =>
    Array.from({ length: pick([23, 24, 100, 200, 201]) }, (_, i) => `s${i}`),
  square: string,
  playing: () => pick([true, false]),
  currentTime: () => pick([0, 12.5, -1]),
  playbackRate: () => pick([1, 0.25, 4, 5]),
  timestamp: () => pick([0, -5, 1e12]),
  stalled: () => pick([true, false]),
  live: () => pick([true, false]),
  time: () => pick([0, 10, 172800, 172801, -1]),
  speed: () => pick([0.25, 1, 4, 5]),
  clientTime: () => pick([0, 1e12]),
  url: string,
  playlistId: () => pick(["cabcdefg1", "ckq0000000000000000000000", "abc"]),
  itemId: string,
  newPosition: () => pick([0, 3, -1, 1.5]),
  duration: () => pick([0, 212.5, 86400, 86401, null]),
  emoji: () => pick(["👍", "❤️", "😂", "x", ""]),
  label: string,
  lang: () => pick(["en", "x".repeat(33)]),
  cues: () =>
    pick([
      [],
      [{ start: 0, end: 1, text: "a" }],
      [{ start: 0, end: 1 }],
      [{ start: "a", end: 1, text: "" }],
      [{ start: 0, end: 1, text: "x".repeat(4001) }],
    ]),
  subtitleId: string,
  content: string,
  replyToId: string,
  mentions: () => many(22, () => "u"),
  messageId: () => pick(["abc", null, "x".repeat(65)]),
  seconds: () => pick([0, 5, 300, 301, 2.5]),
  reason: () => pick(["why", "x".repeat(101)]),
  password: () => pick(["pw", "x".repeat(65), null]),
  title: () => pick(["t", "", "x".repeat(257)]),
};
function payload(event: string): unknown {
  if (random() < 0.1) return pick([undefined, null, 1, "x", [], [1], true]);
  const schema = SCHEMAS[event]!;
  let shape: Record<string, unknown> | undefined = (
    schema as unknown as { shape?: Record<string, unknown> }
  ).shape;
  shape ??= (
    schema as unknown as { unwrap?: () => { shape?: Record<string, unknown> } }
  ).unwrap?.().shape;
  const out: Record<string, unknown> = {};
  for (const key of Object.keys(shape ?? {})) {
    if (random() < 0.12) continue;
    out[key] = random() < 0.2 || !valid[key] ? scalar() : valid[key]!();
  }
  if (random() < 0.1) out[pick(KEYS.any!)] = scalar();
  return out;
}

type Case = [string, unknown[], unknown];
const cases: Case[] = [];
const ask = (rule: string, args: unknown[], run: () => unknown) => {
  let expected: unknown;
  try {
    expected = run();
  } catch {
    expected = { thrown: true };
  }
  cases.push([rule, args, expected === undefined ? null : expected]);
};

for (let i = 0; i < rounds; i++) {
  const url = link();
  ask("parseMedia", [url], () => media.parseMedia(url));
  ask("startOffset", [url], () => media.startOffset(url));
  ask("playableUrl", [url], () => media.playableUrl(url));
  const start = pick([null, 0, -1, 5, 90.05, 0.04, 1e9]);
  ask("withStart", [url, start], () => media.withStart(url, start));
  const time =
    pick(TIMES) +
    (random() < 0.3 ? pick(["", "s", "m", ":00", ".5", ",9", "h"]) : "");
  ask("parseTimestamp", [time], () => media.parseTimestamp(time));
  if (/^https?:/i.test(url.trim())) {
    const kind = pick(["progressive", "hls", "dash"] as const);
    const disposition = pick([
      null,
      "attachment",
      'attachment; filename="a b.mp4"',
      "inline; filename*=UTF-8''x%20y.mp4",
      "filename=",
      'filename=""; filename=z',
      "FILENAME=Q.mp4;",
      "filename*=utf-8''",
      'filename="',
    ]);
    ask("probed", [url, kind, disposition], () =>
      probedMedia(url, kind, disposition),
    );
  }
  const type = pick([
    "",
    null,
    "video/mp4",
    "VIDEO/WebM; codecs=x",
    "audio/mpeg",
    " application/vnd.apple.mpegurl ",
    "application/x-mpegURL",
    "application/dash+xml",
    "application/octet-stream",
    "binary/octet-stream",
    "application/mp4",
    "application/ogg",
    "text/html",
    "image/png",
    ";",
    " ",
  ]);
  ask("classify", [type], () => classifyContentType(type));
  const head = pick([
    "",
    "ftyp",
    "\x00\x00\x00\x18ftypisom",
    "\x1a\x45\xdf\xa3",
    "OggS",
    "ID3",
    "#EXTM3U",
    "<?xml version",
    "  <MPD x",
    "<html>",
    "GIF89a",
    "ftyp1234",
    "x".repeat(30) + "<MPD",
  ]);
  const bytes = [...head].map((c) => c.charCodeAt(0));
  ask("sniff", [bytes], () => sniffMedia(new Uint8Array(bytes)));
  const ip = address();
  ask("privateIp", [ip], () => isPrivateIp(ip));
  const raw = text(20) + (random() < 0.1 ? "x".repeat(298) + "😂😂" : "");
  const most = pick([0, 1, 5, 64, 300]);
  ask("sanitize", [raw, most], () => sanitizeString(raw, most));
  const name = text(6);
  const removed = many(3, () =>
    random() < 0.3 ? name.toUpperCase() : text(6),
  );
  ask("removedName", [name, removed], () => isRemovedRoomName(name, removed));
  const cue = text(30) + (random() < 0.1 ? "y".repeat(499) + "😂" : "");
  ask("cueText", [cue], () => normalizeCueText(cue));
  const label =
    text(8) + (random() < 0.2 ? "z".repeat(pick([39, 40, 41])) : "");
  ask("label", [label], () => normalizeLabel(label));
  const tag = pick([
    "en",
    "EN-us",
    "zh-hans-CN",
    "iw",
    "in",
    "ji",
    "mo",
    "sh",
    "tl",
    "no-bok",
    "i-klingon",
    "x-private",
    "en_US",
    "de-DE-1996",
    "sr-Latn-RS",
    "und",
    "root",
    "e",
    "english",
    "toolongtoolongtoolong",
    "en-",
    "a-b",
    "cmn",
    "en-u-ca-gregory",
    "fr-FR-x-a",
    "english-us",
    "Valencia-Latn",
    "abcd",
    "ar-EG",
    " pt-br ",
    "zh-min-nan",
    "art-lojban",
    "en-GB-oed",
    "12",
    "",
    "ces",
    "eng-840",
    "ru-SU",
    "en-BU",
    "hy-arevela",
    "ja-Latn-hepburn-heploc",
    text(4),
  ]);
  ask("lang", [tag], () => normalizeLang(tag));
}

for (let i = 0; i < 300; i++) {
  const cues = many(6, () => ({
    start: pick([0, 1, 500.5, 1000, -1, 3e8]),
    end: pick([0, 2, 900, 2000.4, 172800000, 172800001]),
    text: text(6),
  }));
  if (random() < 0.5) cues.sort((a, b) => a.start - b.start);
  ask("validateCues", [cues], () => validateCues(cues));
  const squares = pool();
  const roomSeed = text(3) + i;
  const user = `user-${below(100)}-${pick(["", "é", "😂"])}`;
  ask(
    "card",
    [squares, roomSeed, user],
    () => makeCard(squares, roomSeed, user)?.cells ?? null,
  );
  const called = squares
    .filter(() => random() < pick([0.1, 0.5, 0.95]))
    .map((s) => s.trim());
  ask("verifyBingo", [squares, roomSeed, user, called], () =>
    verifyBingo(squares, roomSeed, user, new Set(called)),
  );
  const picks = Array.from(
    { length: below(8) },
    (_, j) =>
      [`u${j}`, pick(["yes", "no"] as const), below(100000) + 1] as const,
  );
  const outcome = pick(["yes", "no", "cancel"] as const);
  ask("settle", [picks, outcome], () =>
    party.settlePrediction(
      Object.fromEntries(
        picks.map(([id, choice, points]) => [id, { choice, points }]),
      ),
      outcome,
    ),
  );
  const key = link() + pick(["", "é".repeat(1100)]);
  ask("mediaKey", [key], () => party.mediaKey(key));
  const rows = many(12, () => ({
    url: random() < 0.15 ? pick([null, ""]) : link(),
    title: text(4),
    durationMs: pick([null, 0, -5, 499, 500, 1500, 212345]),
    thumbnail: pick([null, "", "https://t.test/a.jpg"]),
  }));
  const free = below(6);
  const count = below(30);
  ask("plan", [rows, free, count], () => planPlaylistQueue(rows, free, count));
  const state = {
    mode: pick(["vod", "live"] as const),
    playing: random() < 0.7,
    currentTime: random() * 1000,
    playbackRate: pick([0, 0.5, 1, 1.75]),
    updatedAt: 1000000,
    stalled: random() < 0.2,
    rev: 0,
  };
  const now = 1000000 + pick([-500, 0, 1, 1999, 123456]);
  ask("extrapolate", [state, now], () => extrapolate(state, now));
}

for (let i = 0; i < 40; i++) {
  const seconds = pick([0, 5, 10, 30, 60, 300]);
  let at = 2_000_000_000;
  const lines = Array.from({ length: 160 }, () => {
    at += pick([0, 10, 100, 100, 500, 4000, 11000, 70000]);
    const user = `u${below(30)}`;
    return [user, random() < 0.05, random() < 0.5 ? at - 1000 : 0, at] as const;
  });
  ask("slow", [seconds, lines], () => {
    const gate = new SlowModeGate({
      ...DEFAULT_SLOW_MODE,
      cooldownMs: seconds * 1000,
    });
    return lines.map(([id, exempt, accountCreatedAt, when]) => {
      const verdict = gate.attempt({ id, exempt, accountCreatedAt }, when);
      return verdict.ok
        ? "ok"
        : verdict.reason === "cooldown"
          ? verdict.retryInMs
          : "new-account";
    });
  });
}

const events = Object.keys(SCHEMAS);
for (let i = 0; i < rounds * 20; i++) {
  const event = events[i % events.length]!;
  const value = payload(event);
  // Through JSON, as it crosses the wire.
  const sent =
    value === undefined ? undefined : JSON.parse(JSON.stringify(value));
  const result = SCHEMAS[event]!.safeParse(sent);
  const data = result.success
    ? (result.data as Record<string, unknown>)
    : undefined;
  const made =
    event === C2S.QUEUE_ADD
      ? data?.url
      : event === C2S.ROOM_CHAT
        ? data?.content
        : event === C2S.PARTY_PREDICT_OPEN
          ? data?.question
          : null;
  cases.push([
    "schema",
    sent === undefined ? [event] : [event, sent],
    result.success ? { ok: true, made: made ?? null } : { ok: false },
  ]);
}

cases.push([
  "events",
  [],
  events.map((e) => [e, config.SOCKET_RATE_LIMITS[e] ?? null]),
]);
cases.push(["protocol", [], PROTOCOL_VERSION]);
// Every limit is of an event that is listened to.
const unheard = Object.keys(config.SOCKET_RATE_LIMITS).filter(
  (e) => !events.includes(e),
);
if (unheard.length)
  throw new Error(
    `limits for events the trace does not know: ${unheard.join(", ")}`,
  );

const run = spawnSync(
  "cargo",
  ["run", "-q", "-p", "site-tube", "--example", "trace"],
  {
    cwd: new URL("../../web-rs", import.meta.url).pathname,
    input: JSON.stringify(cases.map(([rule, args]) => [rule, args])),
    encoding: "utf8",
    maxBuffer: 1 << 30,
  },
);
if (run.status !== 0) throw new Error(run.stderr);
const answers = JSON.parse(run.stdout) as unknown[];

/** `events` may list them in another order. */
const settle = (rule: string, value: unknown) =>
  rule === "events"
    ? [...(value as unknown[])].sort((a, b) =>
        String((a as unknown[])[0]).localeCompare(String((b as unknown[])[0])),
      )
    : value;
const wrong = new Map<string, { n: number; first: unknown }>();
/** A lone half of a surrogate pair is U+FFFD in Rust, as the database stores it. */
const whole = (value: unknown): unknown =>
  JSON.parse(JSON.stringify(value), (_, v: unknown) =>
    typeof v === "string" ? v.toWellFormed() : v,
  );
cases.forEach(([rule, args, expected], i) => {
  const want = settle(rule, whole(expected));
  const got = settle(rule, answers[i]);
  if (isDeepStrictEqual(want, got)) return;
  if (process.env.SHOW === rule)
    console.log(
      JSON.stringify(args),
      JSON.stringify(want),
      JSON.stringify(got),
    );
  const key = rule === "schema" ? `schema ${String(args[0])}` : rule;
  const found = wrong.get(key);
  if (found) found.n += 1;
  else wrong.set(key, { n: 1, first: { args, typescript: want, rust: got } });
});
for (const [rule, { n, first }] of wrong)
  console.log(
    `${rule}: ${n} differ, first ${JSON.stringify(first).slice(0, 900)}`,
  );
console.log(
  `${cases.length} cases, ${[...wrong.values()].reduce((a, b) => a + b.n, 0)} differ`,
);
process.exit(wrong.size ? 1 : 0);
