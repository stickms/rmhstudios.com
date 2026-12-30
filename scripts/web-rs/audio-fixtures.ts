/**
 * Records what lib/tf2-game/audio does, for the Rust port to be compared with (web-rs/crates/source-client/tests).
 *
 *   pnpm exec tsx --tsconfig tsconfig.site.json scripts/web-rs/audio-fixtures.ts
 */
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import type { SoundIndex } from "../../lib/tf2-game/assets/urls";
import {
  attnToSndlvl,
  audibleRadius,
  CSGO_FALLOFF,
  distanceGain,
  fullVolumeRadius,
  profileAudibleRadius,
  profileDistanceGain,
  soundlevelForRadius,
  sndlvlToAttn,
} from "../../lib/tf2-game/audio/attenuation";
import {
  parseCaptionsTxt,
  reduceCaption,
} from "../../lib/tf2-game/audio/captions";
import { crc32 } from "../../lib/tf2-game/audio/crc32";
import {
  AudioEngine,
  normalizeSoundPath,
} from "../../lib/tf2-game/audio/engine";
import {
  FakeAudioContext,
  FakeSource,
  type FakeNode,
} from "../../lib/tf2-game/audio/fake-audio.test-support";
import { sceneCrc } from "../../lib/tf2-game/audio/scene-image";
import {
  parseSoundscapes,
  soundscapeWave,
  type SoundscapeDef,
} from "../../lib/tf2-game/audio/soundscapes";

const OUT = join(
  import.meta.dirname,
  "../../web-rs/crates/source-client/tests/data/audio_fixtures.json",
);

/** The generator the Rust test makes too. */
const lcg = (seed: number) => {
  let x = seed;
  return () => (x = (x * 48271) % 2147483647) / 2147483647;
};

// JSON has no Infinity.
const finite = (n: number) => (Number.isFinite(n) ? n : -1);

const attenuation = [
  0, 45, 50, 55, 60, 65, 66, 70, 75, 77, 79, 80, 90, 95, 100, 124, 140,
].map((level) => ({
  level,
  attn: sndlvlToAttn(level),
  back: attnToSndlvl(sndlvlToAttn(level)),
  full: finite(fullVolumeRadius(level)),
  audible: finite(audibleRadius(level)),
  csgoAudible: finite(profileAudibleRadius(CSGO_FALLOFF, level)),
  gains: [
    0, 1, 36, 150, 202, 400, 700, 800, 1000, 1099, 1100, 3000, 4000, 20000,
    40000, 1e6,
  ].map((d) => [
    d,
    distanceGain(level, d),
    profileDistanceGain(CSGO_FALLOFF, level, d),
  ]),
}));
const radii = [0, 1, 36, 100, 360, 500, 1250, 3600, 5000].map((r) => [
  r,
  soundlevelForRadius(r),
]);

const strings = [
  "",
  "a",
  "123456789",
  "npc_citizen.hi",
  "Portal.Glados_Welcome",
  "scenes\\npc\\gman\\x.vcd",
  "é",
];
const crcs = strings.map((s) => [s, crc32(s)]);
const sceneCrcs = [
  "scenes/npc/a.vcd",
  "NPC\\B.VCD",
  "c:/hl2/scenes/x",
  "x.wav",
].map((s) => [s, sceneCrc(s)]);
const paths = [
  " )weapons\\x.wav",
  "*#vo//a.mp3",
  "/Sound/UI/Click.wav",
  "sound/a.wav",
  "ambient/A.WAV",
  "Weapon_RPG.Single",
].map((p) => [p, normalizeSoundPath(p), soundscapeWave(p)]);
const captions = [
  "",
  "plain",
  "<clr:255,128,0>Cave: <clr:0,0,255>blue<cr>next",
  "<playerclr:1,2,3:4,5,600>Hi <I>there<I> <B>you",
  "<sfx><len:2.5><norepeat:4>[Door]",
  "One<delay:1.5>Two<delay:x> three  <cr>",
  "<I><I><B><B><clr:1,2,3>",
  "a < b > c <notacommand> d<len:>",
].map((raw) => [raw, reduceCaption(raw)]);

const CAPTIONS_TXT = `"lang"
{
  "Language" "english"
  "Tokens"
  {
    "Npc.Hello" "<clr:1,2,3>Hello"
    "npc.hello" "not this one"
    "Door.Open" "<sfx>[Door] \\"x\\"" [$WIN32]
    "Console.Only" "no" [$X360]
  }
}
`;
const utf16 = [0xff, 0xfe, ...Buffer.from(CAPTIONS_TXT, "utf16le")];
const captionsTxt = [
  { bytes: utf16, tokens: [...parseCaptionsTxt(new Uint8Array(utf16))] },
  {
    bytes: [...Buffer.from(CAPTIONS_TXT)],
    tokens: [...parseCaptionsTxt(new Uint8Array(Buffer.from(CAPTIONS_TXT)))],
  },
];

const SCAPES = `
// comment
"test.outside"
{
  "dsp" "1"
  "playlooping" { "volume" "0.5" "pitch" "95,105" "wave" ")ambient/Wind.wav" }
  "playlooping" { "volume" ".8" "wave" "ambient/hum.wav" "position" "1" "soundlevel" "SNDLVL_80dB" }
  "playrandom"
  {
    "time" "0.2,1" "volume" "0.3,0.6" "pitch" "90,110" "position" "random" "soundlevel" "SNDLVL_NORM"
    "rndwave" { "wave" "ambient/bird1.wav" "wave" "ambient\\bird2.wav" }
  }
  "playsoundscape" { "name" "test.sub" "volume" "0.5" "position" "2" }
}
"test.sub"
{
  "playrandom" { "time" "0.5" "volume" "1" "position" "0" "attenuation" "0.8" "rndwave" { "wave" "Test.Ui" } }
  "playlooping" { "volume" "1" "wave" "ambient/hum.wav" "attenuation" "1.25" }
}
"test.inside"
{
  "playlooping" { "volume" "0.9" "pitch" "95,105" "wave" "ambient/wind.wav" }
  "playsoundscape" { "name" "test.sub" "ambientpositionoverride" "1" }
}
"TEST.OUTSIDE" { "dsp" "9" }
`;
const soundscapes = parseSoundscapes(SCAPES);

const sha = (c: string) => c.repeat(64);
const INDEX: SoundIndex = {
  v: 1,
  entries: {
    "Test.Auto": {
      waves: [sha("b"), sha("a")],
      volume: [0.4, 1],
      pitch: [90, 110],
      soundlevel: 75,
      channel: 0,
    },
    "Test.Body": {
      waves: [sha("b")],
      volume: [1, 1],
      pitch: [100, 100],
      soundlevel: 75,
      channel: 4,
    },
    "Test.Loop": {
      waves: [sha("c")],
      volume: [1, 1],
      pitch: [95, 95],
      soundlevel: 80,
      channel: 6,
    },
    "Test.Ui": {
      waves: [sha("e")],
      volume: [0.7, 0.7],
      pitch: [100, 100],
      soundlevel: 0,
      channel: 0,
    },
    "Test.Voice": {
      waves: [sha("d")],
      volume: [1, 1],
      pitch: [100, 100],
      soundlevel: 80,
      channel: 2,
    },
    "Test.Weapon": {
      waves: [sha("a")],
      volume: [0.5, 1],
      pitch: [100, 100],
      soundlevel: 94,
      channel: 1,
    },
    "Default.StepLeft": {
      waves: [sha("b"), sha("e")],
      volume: [0.5, 0.6],
      pitch: [95, 105],
      soundlevel: 75,
      channel: 4,
    },
  },
  files: {
    "sound/ambient/bird1.wav": `${sha("1")}.mp3`,
    "sound/ambient/bird2.wav": `${sha("2")}.mp3`,
    "sound/ambient/hum.wav": `${sha("3")}.mp3`,
    "sound/ambient/wind.wav": `${sha("4")}.mp3`,
    "sound/music/a.mp3": `${sha("5")}.mp3`,
    "sound/ui/click.wav": `${sha("e")}.mp3`,
    "sound/vo/line.wav": `${sha("d")}.mp3`,
  },
  loops: {
    [`${sha("c")}.mp3`]: { start: 0.25, end: null },
    [`${sha("3")}.mp3`]: { start: 0, end: 0.5 },
  },
};
const NAMES = [
  ...Object.keys(INDEX.entries).filter((n) => n !== "Default.StepLeft"),
  "test.weapon",
  "music/a.mp3",
  ")vo\\line.wav",
  "nope.wav",
];
const CAPTIONS = {
  "test.voice": { text: "Hello", color: "#ff0000" },
  "test.auto": { text: "[bang]", sfx: true, len: 2, delay: 0.5, norepeat: 3 },
  "test.weapon": { text: "[shot]", sfx: true },
};
const SCENES = {
  "scenes/a.vcd": {
    duration: 2,
    speak: [
      { actor: "one", sound: "Test.Voice", start: 0, end: 1 },
      {
        actor: "two",
        sound: "Test.Auto",
        start: 0.6,
        end: 1,
        cc: "Test.Weapon",
      },
      { actor: "one", sound: "Test.Voice", start: 1.2, end: 2, ccType: 1 },
    ],
  },
};
const ENVS = [
  {
    id: 1,
    soundscape: "test.outside",
    origin: { x: 0, y: 0, z: 0 },
    radius: 900,
    positions: [null, { x: 200, y: 0, z: 0 }, { x: 0, y: 300, z: 0 }],
  },
  {
    id: 2,
    soundscape: "test.inside",
    origin: { x: 800, y: 0, z: 0 },
    radius: 600,
    positions: [
      { x: 700, y: 100, z: 0 },
      { x: 900, y: 0, z: 50 },
    ],
  },
  {
    id: 3,
    soundscape: "test.sub",
    origin: { x: -900, y: 0, z: 0 },
    radius: -1,
    positions: [{ x: -900, y: 40, z: 0 }],
  },
];

type Op = Record<string, unknown> & { op: string };

async function run(
  game: "tf2" | "csgo" | "portal",
  seed: number,
  steps: number,
) {
  const ctx = new FakeAudioContext();
  const choose = lcg(seed + 1);
  const int = (n: number) => Math.floor(choose() * n);
  const coord = () => Math.round((choose() - 0.5) * 3000);
  const point = () => ({ x: coord(), y: coord(), z: int(100) });
  const positions = new Map<number, { x: number; y: number; z: number }>();
  const audio = new AudioEngine({
    game: game as "tf2",
    context: ctx.asContext(),
    mobile: false,
    maxVoices: 7,
    random: lcg(seed),
    fetchSound: async () => new ArrayBuffer(441),
    entityPosition: (id) => positions.get(id) ?? null,
    occlusion: (_from, to) => to.x > 500,
  });
  audio.setIndex(INDEX);
  audio.setCaptions(CAPTIONS);
  audio.setScenes(SCENES);
  audio.setSoundscapes(soundscapes);
  for (const file of [
    ...Object.values(INDEX.files),
    ...Object.values(INDEX.entries).flatMap((e) => e.waves),
  ])
    await audio.cache.get(file.replace(/\.mp3$/, ""));
  let captionsNow: unknown[] = [];
  audio.onCaption((c) => captionsNow.push(c));
  audio.setListener({ x: 0, y: 0, z: 0 }, { x: 0, y: 0, z: 0 });
  audio.setLocalEntity(1);

  const inner = audio as unknown as {
    groups: Map<string, FakeNode>;
    duck: { gain: { value: number } };
  };
  const finished = new Set<FakeSource>();
  const playing = () =>
    ctx
      .live()
      .filter((s) => !finished.has(s) && s.buffer && s.buffer.length > 1);
  const shaOf = new Map<unknown, string>();
  for (const file of [
    ...Object.values(INDEX.files),
    ...Object.values(INDEX.entries).flatMap((e) => e.waves),
  ]) {
    const s = file.replace(/\.mp3$/, "");
    shaOf.set(audio.cache.peek(s), s[0]);
  }
  const snapshot = (s: FakeSource) => {
    let node = s.outputs[0] as unknown as {
      frequency?: { value: number };
      gain?: { value: number };
      outputs: FakeNode[];
    };
    let lowpass: number | null = null;
    if (node.frequency) {
      lowpass = node.frequency.value;
      node = node.outputs[0] as unknown as typeof node;
    }
    const gain = node.gain!.value;
    let next = node.outputs[0] as unknown as {
      positionX?: { value: number };
      positionY: { value: number };
      positionZ: { value: number };
      outputs: FakeNode[];
    };
    let pos: number[] | null = null;
    if (next.positionX) {
      pos = [next.positionX.value, next.positionY.value, next.positionZ.value];
      next = next.outputs[0] as unknown as typeof next;
    }
    const group = [...inner.groups].find(
      ([, n]) => n === (next as unknown),
    )![0];
    return [
      shaOf.get(s.buffer),
      gain,
      s.playbackRate.value,
      s.loop,
      s.loopStart,
      s.loopEnd,
      lowpass,
      pos,
      group,
    ];
  };

  const ops: unknown[] = [];
  // Whole tenths: a short decimal is read back to the same double by any JSON parser.
  let tenths = 0;
  let time = 0;
  for (let step = 0; step < steps; step++) {
    const roll = int(100);
    let op: Op;
    if (roll < 40) {
      const ev: Record<string, unknown> = { name: NAMES[int(NAMES.length)] };
      if (int(3)) ev.entity = int(5);
      if (int(2)) ev.pos = point();
      if (!int(8)) ev.volume = choose() * 1.5 - 0.2;
      if (!int(8)) ev.pitch = 50 + int(100);
      if (!int(4)) ev.channel = int(7);
      if (!int(10)) ev.soundlevel = int(3) * 40;
      if (!int(10)) ev.stop = true;
      op = { op: "emit", ev };
      const h = audio.emit(ev as unknown as Parameters<AudioEngine["emit"]>[0]);
      op.played = h !== null;
    } else if (roll < 60) {
      tenths += int(8);
      time = tenths / 10;
      ctx.currentTime = time;
      op = { op: "update", time };
      audio.update();
    } else if (roll < 66) {
      const id = 1 + int(4);
      const pos = int(4) ? point() : null;
      op = { op: "move", id, pos };
      if (pos) positions.set(id, pos);
      else positions.delete(id);
    } else if (roll < 72) {
      const pos = point();
      const angles = { x: int(90) - 45, y: int(360), z: 0 };
      op = { op: "listener", pos, angles };
      audio.setListener(pos, angles);
    } else if (roll < 80) {
      const live = playing().filter((s) => !s.loop);
      if (!live.length) continue;
      const which = int(live.length);
      op = { op: "finish", which };
      finished.add(live[which]);
      live[which].finish();
    } else if (roll < 84) {
      const surface = ["default", "metal", "nothing"][int(3)];
      const foot = int(2) ? "left" : "right";
      const entity = 1 + int(4);
      const pos = point();
      op = { op: "footstep", surface, foot, entity, pos };
      audio.footstep(surface, foot as "left", { entity, pos });
    } else if (roll < 87) {
      op = { op: "scene" };
      audio.playScene("Scenes\\A.vcd", (actor) =>
        actor === "one" ? { entity: 2, pos: { x: 100, y: 0, z: 0 } } : null,
      );
    } else if (roll < 94 && game === "portal") {
      op = { op: "soundscape" };
      audio.updateSoundscape(ENVS, (from) => from.x !== 800 || time % 3 < 2);
    } else if (roll < 95) {
      op = { op: "stopAll" };
      audio.stopAll();
    } else continue;
    const stats = audio.stats();
    ops.push({
      ...op,
      voices: playing().map(snapshot),
      stats: [stats.playing, stats.missing],
      duck: inner.duck.gain.value,
      captions: captionsNow,
    });
    captionsNow = [];
  }
  return { game, seed, ops };
}

// The index and the soundscapes as the exporter writes them.
const fixtures = {
  attenuation,
  radii,
  crcs,
  sceneCrcs,
  paths,
  captions,
  captionsTxt,
  scapesText: SCAPES,
  soundscapes: Object.entries(soundscapes) as [string, SoundscapeDef][],
  soundscapesJson: { v: 1, soundscapes },
  index: INDEX,
  captionsJson: { v: 1, lang: "english", captions: CAPTIONS },
  scenesJson: { v: 1, scenes: SCENES },
  envs: ENVS,
  runs: [
    await run("tf2", 7, 350),
    await run("csgo", 11, 350),
    await run("portal", 23, 700),
  ],
};
writeFileSync(OUT, `${JSON.stringify(fixtures)}\n`);
console.log(
  `${OUT}: ${(JSON.stringify(fixtures).length / 1024).toFixed(0)} KB`,
);
