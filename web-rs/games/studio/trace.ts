/**
 * The studio's store, edit commands, history, clipboard, MIDI, grid, keys, export range, takes and project rules as
 * the TypeScript does them, for Rust to repeat (`scripts/web-rs/traces.ts`, `tests/traces.rs`). Every act carries the
 * time it happens at; ids are `id-1`, `id-2`, … on both sides.
 */
import { TRACK_COLORS } from "@/lib/studio/constants";
import * as edit from "@/lib/studio/edit-commands";
import {
  audibleTracks,
  exportRange,
  wavBytes,
} from "@/lib/studio/export/range";
import { quantize } from "@/lib/studio/export/wav";
import { findConflicts, resolveKeybinds } from "@/lib/studio/keybinds";
import {
  flattenPattern,
  importToStudio,
  projectToSmf,
  smfToImport,
} from "@/lib/studio/midi/convert";
import { parseMidiMessages } from "@/lib/studio/midi/live-input";
import { readSmf } from "@/lib/studio/midi/smf-read";
import { writeSmf } from "@/lib/studio/midi/smf-write";
import {
  autosaveDecision,
  countMissingSamples,
  parseCloudLinks,
} from "@/lib/studio/project-session";
import { buildTake } from "@/lib/studio/record";
import { copyFromShare } from "@/lib/studio/share";
import { useStudioStore } from "@/lib/studio/store";
import { formatBeatPosition, snapToGrid } from "@/lib/studio/utils/grid";
import { createRng, pick, type Rng } from "@features/cursed-logic/engine/rng";

let clock = 1_000_000;
let ids = 0;
Date.now = () => clock;
// Defined, not assigned: under Vitest the property is read-only.
Object.defineProperty(crypto, 'randomUUID', {
  configurable: true,
  value: () => `id-${++ids}`,
});

// The store says at every change that there is no storage to keep its settings in.
console.warn = () => {};

const s = () => useStudioStore.getState();
const newId = () => crypto.randomUUID();

/** One act: its name and, for most, what it is given. */
type Act = Record<string, unknown> | string;
type Out = Record<string, unknown>;

/** A figure both sides read back exactly. */
const short = (n: number) => Math.round(n * 1000) / 1000;

const BEATS = [0, 0.25, 0.5, 1, 1.5, 2, 3, 4, 7.75, 16, 33.125];
const NAMES = ["Kick", "Lead", "Bass é", "MIDI 1", ""];

function note(dice: Rng) {
  return {
    id: newId(),
    pitch: pick(dice, [0, 1, 36, 60, 64, 67, 126, 127]),
    startBeat: pick(dice, BEATS),
    durationBeats: pick(dice, [0.25, 0.5, 1, 2.5]),
    velocity: pick(dice, [1, 64, 100, 127]),
  };
}

function track(dice: Rng) {
  return {
    id: newId(),
    name: pick(dice, NAMES),
    type: pick(dice, ["midi", "midi", "midi", "audio"] as const),
    color: pick(dice, TRACK_COLORS),
    volume: pick(dice, [0, 0.5, 0.8, 1]),
    pan: pick(dice, [-1, 0, 0.3]),
    muted: dice.next() < 0.1,
    soloed: dice.next() < 0.05,
    armed: dice.next() < 0.5,
    clipIds: [],
    pluginChain: [],
    sends: [],
    height: 80,
  };
}

function clip(dice: Rng) {
  const state = s();
  const on = state.tracks.length ? pick(dice, state.tracks) : null;
  const base = {
    id: newId(),
    trackId: on?.id ?? "none",
    name: pick(dice, NAMES),
    startBeat: pick(dice, BEATS),
    durationBeats: pick(dice, [1, 4, 8, 3.5]),
    color: pick(dice, TRACK_COLORS),
  };
  if (on?.type === "audio")
    return {
      ...base,
      type: "audio" as const,
      bufferId: pick(dice, ["", "a", "b"]),
      sampleOffset: 0,
      fadeInBeats: pick(dice, [0, 0.5]),
      fadeOutBeats: 0,
    };
  if (state.patterns.length && dice.next() < 0.25)
    return {
      ...base,
      type: "pattern" as const,
      patternId: pick(dice, state.patterns).id,
    };
  return {
    ...base,
    type: "midi" as const,
    notes: Array.from({ length: Math.floor(dice.next() * 4) }, () =>
      note(dice),
    ),
  };
}

function pattern(dice: Rng) {
  return {
    id: newId(),
    name: "Pattern",
    lengthBeats: pick(dice, [2, 4]),
    stepsPerBeat: pick(dice, [2, 4]),
    tracks: Array.from({ length: 1 + Math.floor(dice.next() * 3) }, () => ({
      instrumentId: pick(dice, [
        "drum-0",
        "drum-1",
        "drum-3",
        "drum-20",
        "other",
      ]),
      steps: Array.from({ length: 16 }, () => ({
        active: dice.next() < 0.2,
        velocity: pick(dice, [0.5, 1, 100, 127]),
        ...(dice.next() < 0.1 ? { pitch: pick(dice, [38, 60]) } : {}),
      })),
    })),
  };
}

const some = <T extends { id: string }>(dice: Rng, items: T[]) =>
  items.filter(() => dice.next() < 0.4).map((i) => i.id);

/** An act that makes sense of the state as it is. */
function next(dice: Rng): Act {
  const state = s();
  const trackId = state.tracks.length ? pick(dice, state.tracks).id : "none";
  const clips = Object.values(state.clips);
  const one = clips.length ? pick(dice, clips) : null;
  const midi = clips.filter((c) => c.type === "midi");
  const open = state.pianoRollClipId
    ? state.clips[state.pianoRollClipId]
    : undefined;
  const kind = Math.floor(dice.next() * 52);
  switch (kind) {
    case 0:
    case 1:
      return { addTrack: track(dice) };
    case 2:
      return { removeTrack: trackId };
    case 3:
      return state.tracks.length
        ? {
            updateTrack: {
              id: trackId,
              patch: pick(dice, [
                { name: "New" },
                { volume: 0.3 },
                { muted: true },
                { height: 100 },
              ]),
            },
          }
        : { addTrack: track(dice) };
    case 4:
      return state.tracks.length
        ? {
            reorderTracks: [
              Math.floor(dice.next() * state.tracks.length),
              Math.floor(dice.next() * state.tracks.length),
            ],
          }
        : "undo";
    case 5:
    case 6:
    case 7:
      return { addClip: clip(dice) };
    case 8:
      return { removeClip: one?.id ?? "none" };
    case 9:
    case 10:
      return one
        ? {
            updateClip: {
              id: one.id,
              patch: pick(dice, [
                { startBeat: pick(dice, BEATS) },
                { startBeat: 2, trackId },
                { durationBeats: 8 },
                { name: "x" },
                { notes: [note(dice)] },
              ]),
            },
          }
        : { addClip: clip(dice) };
    case 11:
      return { selectClips: some(dice, clips) };
    case 12:
      return {
        selectNotes: open?.type === "midi" ? some(dice, open.notes) : [],
      };
    case 13:
      return { selectTrack: dice.next() < 0.2 ? null : trackId };
    case 14:
      return { addPattern: pattern(dice) };
    case 15:
      return state.patterns.length
        ? { removePattern: pick(dice, state.patterns).id }
        : "undo";
    case 16:
      return state.patterns.length
        ? {
            updatePattern: {
              id: pick(dice, state.patterns).id,
              patch: { name: "P2", lengthBeats: 4 },
            },
          }
        : "redo";
    case 17:
      return { setMasterVolume: pick(dice, [0.2, 0.7, 1]) };
    case 18:
      return { setTrackVolume: [trackId, pick(dice, [0.2, 0.7, 1])] };
    case 19:
      return { setTrackPan: [trackId, pick(dice, [-0.5, 0, 0.5])] };
    case 20:
      return pick(dice, [
        { toggleMute: trackId },
        { toggleSolo: trackId },
        { toggleArm: trackId },
      ]);
    case 21:
      return { setBpm: pick(dice, [90, 120, 133.33, 174]) };
    case 22:
      return {
        setTimeSignature: pick(dice, [
          [4, 4],
          [3, 4],
          [6, 8],
        ]),
      };
    case 23:
    case 24:
      return midi.length
        ? { openPianoRoll: pick(dice, midi).id }
        : { setView: pick(dice, ["arrangement", "pianoRoll", "mixer"]) };
    case 25:
      return { setView: pick(dice, ["arrangement", "pianoRoll", "mixer"]) };
    case 26:
      return { setCurrentBeat: pick(dice, BEATS) };
    case 27:
    case 28:
    case 29:
      return "undo";
    case 30:
    case 31:
      return "redo";
    case 32:
      return pick(dice, ["flush", "markClean"]);
    case 33:
      return "copy";
    case 34:
      return "cut";
    case 35:
    case 36:
      return {
        paste: pick(dice, [
          null,
          null,
          "hello",
          '{"marker":"rmh-studio-clipboard/1","kind":"notes","notes":[]}',
          '{"marker":"rmh-studio-clipboard/1","kind":"notes","notes":[{"id":"n","pitch":200,"startBeat":0,"durationBeats":1,"velocity":1}]}',
          '{"marker":"rmh-studio-clipboard/1","kind":"notes","notes":[{"id":"n","pitch":60,"startBeat":1,"durationBeats":1,"velocity":90,"x":1}]}',
          '{"marker":"rmh-studio-clipboard/1","kind":"clips","clips":[{"id":"c","trackId":"t","type":"midi","name":"","startBeat":2,"durationBeats":4,"color":"#000","notes":[]}]}',
        ]),
      };
    case 37:
      return "delete";
    case 38:
      return "duplicate";
    case 39:
      return "selectAll";
    case 40:
      return { transpose: pick(dice, [-12, -1, 1, 12]) };
    case 41:
      return { shift: pick(dice, [-4, -0.25, 0.25, 1]) };
    case 42:
      return "midi";
    case 43:
      return {
        range: [
          pick(dice, ["song", "loop"]),
          pick(dice, BEATS),
          pick(dice, BEATS),
        ],
      };
    case 44:
      return {
        grid: [
          short(dice.next() * 40 - 2),
          pick(dice, [0, 0.25, 1, 4]),
          dice.next() < 0.8,
          pick(dice, [3, 4]),
        ],
      };
    case 45:
      return {
        take: {
          events: Array.from({ length: Math.floor(dice.next() * 10) }, () => ({
            on: dice.next() < 0.6,
            pitch: pick(dice, [60, 62, 64]),
            velocity: pick(dice, [0, 40, 100.6, 127]),
            seconds: short(dice.next() * 6),
          })),
          options: {
            bpm: pick(dice, [90, 120]),
            beatsPerBar: pick(dice, [3, 4]),
            startSeconds: short(dice.next() * 2),
            endSeconds: short(2 + dice.next() * 4),
            latencyMs: pick(dice, [0, 40, 500]),
            quantize: pick(dice, ["off", "1/4", "1/8", "1/16"]),
          },
        },
      };
    case 46:
      return {
        midiBytes: Array.from({ length: 24 }, () =>
          pick(dice, [0x90, 0x80, 0xf8, 0xf0, 0xc0, 0, 60, 100, 127]),
        ),
      };
    case 47:
      return "share";
    case 48:
      return {
        conflicts: [
          pick(dice, ["edit.undo", "tool.draw"]),
          pick(dice, ["1", "Space", "Delete"]),
        ],
      };
    case 49:
      return {
        links: pick(dice, [
          "",
          "x",
          "[]",
          '{"a":1,"b":0,"c":1.5,"d":"2","e":7}',
        ]),
      };
    case 50:
      return {
        wav: [
          pick(dice, [-2, -1, -0.5, -0.00001, 0, 0.3, 0.99999, 1, 3]),
          pick(dice, [16, 24]),
        ],
      };
    default:
      return pick(dice, ["newProject", "files"]);
  }
}

const bytes = (data: ArrayLike<number>) =>
  Array.from(data, (b) => b.toString(16).padStart(2, "0")).join("");

/** A clipboard's text with its keys in order: which field is written first says nothing. */
function sorted(text: string | null): string | undefined {
  const order = (_: string, v: unknown) =>
    v && typeof v === "object" && !Array.isArray(v)
      ? Object.fromEntries(Object.entries(v).sort())
      : v;
  return text === null ? undefined : JSON.stringify(JSON.parse(text), order);
}

/** Does the act; what it answers, for those that only ask. */
function does(act: Act): Out {
  const name = typeof act === "string" ? act : Object.keys(act)[0]!;
  const v = (typeof act === "string" ? undefined : act[name]) as any; // eslint-disable-line @typescript-eslint/no-explicit-any
  const state = s();
  switch (name) {
    case "addTrack":
      state.addTrack(v);
      break;
    case "removeTrack":
      state.removeTrack(v);
      break;
    case "updateTrack":
      state.updateTrack(v.id, v.patch);
      break;
    case "reorderTracks":
      state.reorderTracks(v[0], v[1]);
      break;
    case "addClip":
      state.addClip(v);
      break;
    case "removeClip":
      state.removeClip(v);
      break;
    case "updateClip":
      state.updateClip(v.id, v.patch);
      break;
    case "selectClips":
      state.selectClips(v);
      break;
    case "selectNotes":
      state.selectNotes(v);
      break;
    case "selectTrack":
      state.selectTrack(v);
      break;
    case "addPattern":
      state.addPattern(v);
      break;
    case "removePattern":
      state.removePattern(v);
      break;
    case "updatePattern":
      state.updatePattern(v.id, v.patch);
      break;
    case "setMasterVolume":
      state.setMasterVolume(v);
      break;
    case "setTrackVolume":
      state.setTrackVolume(v[0], v[1]);
      break;
    case "setTrackPan":
      state.setTrackPan(v[0], v[1]);
      break;
    case "toggleMute":
      state.toggleTrackMute(v);
      break;
    case "toggleSolo":
      state.toggleTrackSolo(v);
      break;
    case "toggleArm":
      state.toggleTrackArm(v);
      break;
    case "setBpm":
      state.setBpm(v);
      break;
    case "setTimeSignature":
      state.setTimeSignature(v);
      break;
    case "openPianoRoll":
      state.setPianoRollClip(v);
      state.setActiveView("pianoRoll");
      break;
    case "setView":
      state.setActiveView(v);
      break;
    case "setCurrentBeat":
      state.setCurrentBeat(v);
      break;
    case "undo":
      edit.undoCommand();
      break;
    case "redo":
      edit.redoCommand();
      break;
    case "flush":
      state.flushHistory();
      break;
    case "markClean":
      state.markClean();
      break;
    case "copy":
      return { text: sorted(edit.copySelection()) };
    case "cut":
      return { text: sorted(edit.cutSelection()) };
    case "paste":
      return { done: edit.pasteFromText(v) };
    case "delete":
      return { done: edit.deleteSelection() };
    case "duplicate":
      return { done: edit.duplicateSelection() };
    case "selectAll":
      edit.selectAll();
      break;
    case "transpose":
      return { done: edit.transposeSelection(v) };
    case "shift":
      return { done: edit.shiftSelection(v) };
    case "midi": {
      const { file, noteCount } = projectToSmf(state);
      const data = writeSmf(file);
      const read = readSmf(data);
      if (!read.ok) throw new Error(read.error);
      const found = smfToImport(read.file);
      const built = importToStudio(found.tracks, {
        makeId: newId,
        firstTrackNumber: 3,
        colors: TRACK_COLORS,
        trackHeight: 80,
        barBeats: 4,
      });
      const cut = readSmf(data.slice(0, data.length - 7));
      return {
        text: bytes(data),
        numbers: [noteCount, found.noteCount, found.bpm ?? -1],
        imported: found.tracks,
        tracks: built.tracks,
        clips: built.clips,
        error: cut.ok ? undefined : cut.error,
      };
    }
    case "range": {
      const r = exportRange({
        mode: v[0],
        bpm: state.bpm,
        tracks: state.tracks,
        clips: state.clips,
        loopStart: v[1],
        loopEnd: v[2],
      });
      return r.ok
        ? {
            numbers: [
              r.startBeat,
              r.endBeat,
              r.startSeconds,
              r.durationSeconds,
              wavBytes(r.durationSeconds, 44100, 24),
              audibleTracks(state.tracks).length,
            ],
          }
        : { error: r.reason, numbers: [r.durationSeconds] };
    }
    case "grid": {
      const snapped = snapToGrid(v[0], v[1], v[2]);
      return {
        numbers: [snapped],
        text: formatBeatPosition(Math.max(0, v[0]), v[3]),
      };
    }
    case "take": {
      const events = v.events.map((e: { on: boolean }) => ({
        ...e,
        kind: e.on ? "on" : "off",
      }));
      return { take: buildTake(events, { ...v.options, newId }) ?? undefined };
    }
    case "midiBytes":
      return {
        numbers: parseMidiMessages(v).flatMap((e) => [
          e.kind === "on" ? 1 : 0,
          e.pitch,
          e.velocity,
          e.channel,
        ]),
      };
    case "share": {
      const copy = copyFromShare(
        { ...doc(), id: "shared", name: "S", createdAt: 0, updatedAt: 0 },
        { now: clock, mintId: newId },
      );
      return { shared: copy };
    }
    case "conflicts":
      return { names: findConflicts(v[0], v[1], resolveKeybinds({})) };
    case "links":
      return {
        numbers: Object.values(parseCloudLinks(v)),
        names: Object.keys(parseCloudLinks(v)),
      };
    case "wav":
      return { numbers: [quantize(v[0], v[1])] };
    case "files":
      return {
        numbers: [
          countMissingSamples(state.clips, new Set(["a"])),
          autosaveDecision(
            { changeCount: 2, savedChangeCount: 1, lastChangeAt: clock - 100 },
            clock,
          ).kind === "wait"
            ? 1
            : 0,
          ...state.patterns.flatMap((p) =>
            flattenPattern(p, 6).flatMap((n) => [
              n.pitch,
              n.startBeat,
              n.durationBeats,
              n.velocity,
            ]),
          ),
        ],
      };
    case "newProject":
      state.newProject();
      edit.clearMemoryClipboard();
      break;
    default:
      throw new Error(name);
  }
  return {};
}

function doc() {
  const { bpm, timeSignature, tracks, clips, patterns, masterVolume } = s();
  return { bpm, timeSignature, tracks, clips, patterns, masterVolume };
}

function snapshot(out: Out) {
  const state = s();
  const memory = edit.getMemoryClipboard();
  return {
    ...doc(),
    projectDirty: state.projectDirty,
    currentBeat: state.currentBeat,
    selectedTrackId: state.selectedTrackId,
    selectedClipIds: state.selectedClipIds,
    selectedNoteIds: state.selectedNoteIds,
    activeView: state.activeView,
    pianoRollClipId: state.pianoRollClipId,
    history: state.history,
    lastHistoryMove: state.lastHistoryMove,
    memory: memory
      ? memory.kind === "notes"
        ? { notes: memory.notes }
        : { clips: memory.clips }
      : null,
    clock,
    ids,
    out,
  };
}

export function* trace(
  seed: number,
): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const dice = createRng(seed * 7919 + 13);
  ids = 0;
  clock = 1_000_000 + seed;
  s().newProject();
  s().setActiveView("arrangement");
  edit.clearMemoryClipboard();
  useStudioStore.setState({ lastHistoryMove: null });
  yield [snapshot({})];
  // As Rust begins: a new project, so that both know what "saved" is.
  yield [
    { at: clock, ids, act: "newProject" },
    (does("newProject"), snapshot({})),
  ];
  for (let step = 0; step < 120; step++) {
    clock += pick(dice, [1, 50, 200, 399, 400, 401, 2000]);
    const act = next(dice);
    // Making up what an act is given may have taken ids.
    const given = ids;
    const out = does(act);
    yield [{ at: clock, ids: given, act }, snapshot(out)];
  }
}
