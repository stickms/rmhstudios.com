/**
 * Draws a score into an element with VexFlow, to the positions `layoutScore` decided. Client only (it
 * makes an SVG), so it is imported by `ScoreRenderer`, never by server code.
 *
 * - Each system is a staff, a tab staff, or both, joined by a brace-less left connector when both show.
 * - Notes are formatted by VexFlow (stems, beams, accidentals, dots), then moved to the layout's event
 *   boxes so the cursor and taps line up with what is drawn.
 * - Accidentals follow the key signature: a note shows one only when the key does not already give it.
 * - A tied head draws a tie to the next note event's same pitch; consecutive events with the same tuplet
 *   are grouped into tuplets; a chord symbol is text above the staff.
 * - Measures are laid out in SOFT mode: a bar that does not add up (a half-written measure in the editor)
 *   draws what is there rather than failing.
 */
import {
  Accidental,
  Annotation,
  Beam,
  Dot,
  Formatter,
  GhostNote,
  Renderer,
  Stave,
  StaveConnector,
  StaveNote,
  StaveTie,
  TabNote,
  TabStave,
  Tuplet,
  Voice,
  type Note,
} from 'vexflow/bravura';
import { keyOfFifths } from '@/lib/rmhmusic/score/melody';
import {
  deriveTab,
  soundingShift,
  STAFF_LINE_GAP,
  type ScoreLayout,
  type SystemLayout,
} from '@/lib/rmhmusic/score/layout';
import type { ScoreDoc, ScoreEvent } from '@/lib/rmhmusic/score/schema';
import { tiePairs, type TiePair } from '@/lib/rmhmusic/score/ties';

const ACCIDENTAL = { '-1': 'b', '0': '', '1': '#' } as const;

function vexKey(head: { pitch: { letter: string; alter: -1 | 0 | 1; octave: number } }): string {
  return `${head.pitch.letter.toLowerCase()}${ACCIDENTAL[String(head.pitch.alter) as keyof typeof ACCIDENTAL]}/${head.pitch.octave}`;
}

function staffNote(e: ScoreEvent, clef: string): StaveNote {
  const rest = e.kind === 'rest';
  const note = new StaveNote({
    keys: rest ? [clef === 'bass' ? 'd/3' : 'b/4'] : e.heads.map(vexKey),
    duration: `${e.dur}${rest ? 'r' : ''}`,
    dots: e.dots,
    clef: clef === 'bass' ? 'bass' : 'treble',
    autoStem: true,
  });
  if (e.dots > 0) Dot.buildAndAttach([note], { all: true });
  if (e.kind === 'note' && e.chord) {
    note.addModifier(new Annotation(e.chord).setVerticalJustification(Annotation.VerticalJustify.TOP));
  }
  return note;
}

/** A rest, or a note the strings cannot reach, takes its time in the tab but draws nothing. */
function tabNote(e: ScoreEvent, doc: ScoreDoc): TabNote | GhostNote {
  const positions =
    e.kind === 'note'
      ? e.heads.flatMap((h) => {
          const t = deriveTab(h, doc.meta.tuning, doc.meta.capo, soundingShift(doc.meta.clef));
          return t ? [{ str: t.string, fret: t.fret }] : [];
        })
      : [];
  if (positions.length === 0) return new GhostNote({ duration: `${e.dur}${e.dots ? 'd'.repeat(e.dots) : ''}` });
  const note = new TabNote({ positions, duration: `${e.dur}${e.kind === 'rest' ? 'r' : ''}`, dots: e.dots });
  if (e.dots > 0) Dot.buildAndAttach([note], { all: true });
  return note;
}

/** Group consecutive events that share a tuplet ratio into runs of `actual` events. */
function tupletGroups(events: readonly ScoreEvent[], notes: readonly Note[]): Note[][] {
  const groups: Note[][] = [];
  let run: Note[] = [];
  let ratio = '';
  const flush = () => {
    if (run.length > 1) groups.push(run);
    run = [];
    ratio = '';
  };
  events.forEach((e, i) => {
    if (!e.tuplet) return flush();
    const r = `${e.tuplet.actual}:${e.tuplet.normal}`;
    if (r !== ratio) flush();
    ratio = r;
    run.push(notes[i]!);
    if (run.length === e.tuplet.actual) flush();
  });
  flush();
  return groups;
}

/** The faces this build of VexFlow carries, as a CSS `font` each. */
const SCORE_FONTS = ['30px Bravura', '16px Academico', 'bold 16px Academico'];

let fontsReady: Promise<unknown> | null = null;
/**
 * Resolves once VexFlow's music fonts are loaded. Drawing before that makes VexFlow measure glyphs with fallback
 * metrics and keep them: stems land a note's width away from their heads, flags at the wrong end, and a redraw
 * does not recover. `ScoreRenderer` waits for this before its first draw.
 *
 * `vexflow/bravura` registers its own copies as it loads, so this only waits for them. `VexFlow.loadFonts` would
 * download the same files again from a CDN.
 */
export function scoreFontsReady(): Promise<unknown> {
  fontsReady ??= Promise.all(SCORE_FONTS.map((font) => document.fonts.load(font)));
  return fontsReady;
}

export function drawScore(el: HTMLElement, doc: ScoreDoc, layout: ScoreLayout): void {
  el.replaceChildren();
  const renderer = new Renderer(el as HTMLDivElement, Renderer.Backends.SVG);
  renderer.resize(layout.width, Math.max(1, layout.height));
  const ctx = renderer.getContext();
  // The ink follows the page's text colour (Day, Night, any theme) rather than VexFlow's black.
  ctx.setFillStyle('currentColor');
  ctx.setStrokeStyle('currentColor');
  const keySpec = keyOfFifths(doc.meta.fifths);
  const clef = doc.meta.clef === 'bass' ? 'bass' : 'treble';
  const showStaff = doc.meta.display !== 'tab';
  const showTab = doc.meta.display !== 'staff';
  const strings = doc.meta.tuning.length;
  const allTies = tiePairs(doc);

  for (const system of layout.systems) {
    drawSystem(ctx, doc, layout, system, allTies, { keySpec, clef, showStaff, showTab, strings });
  }
}

type Ctx = ReturnType<Renderer['getContext']>;

function drawSystem(
  ctx: Ctx,
  doc: ScoreDoc,
  layout: ScoreLayout,
  system: SystemLayout,
  ties: readonly TiePair[],
  o: { keySpec: string; clef: string; showStaff: boolean; showTab: boolean; strings: number },
): void {
  let firstStaff: Stave | null = null;
  let firstTab: Stave | null = null;
  let lastStaff: Stave | null = null;
  let lastTab: Stave | null = null;
  // The staff notes drawn in this system, by measure, so a tie can reach across a barline.
  const staffNotes = new Map<number, StaveNote[]>();
  system.measures.forEach((ml, i) => {
    const events = doc.measures[ml.index]?.events ?? [];
    const boxes = layout.eventBoxes.filter((b) => b.measure === ml.index);
    const isFirst = i === 0;
    const isLast = i === system.measures.length - 1;

    const staves: { stave: Stave; kind: 'staff' | 'tab' }[] = [];
    if (o.showStaff && system.staffTop !== null) {
      // A Stave's y is its top edge: VexFlow keeps four line gaps of space above the first line.
      const stave = new Stave(ml.x, system.staffTop - STAFF_LINE_GAP * 4, ml.width);
      // Guitar is written an octave above where it sounds: the clef carries a small 8 below.
      if (isFirst)
        stave.addClef(o.clef, undefined, doc.meta.clef === 'treble8' ? '8vb' : undefined).addKeySignature(o.keySpec);
      if (ml.index === 0) stave.addTimeSignature(`${doc.meta.beats}/${doc.meta.beatType}`);
      if (isLast) stave.setEndBarType(ml.index === doc.measures.length - 1 ? 3 : 1);
      stave.setContext(ctx).draw();
      staves.push({ stave, kind: 'staff' });
      if (isFirst) firstStaff = stave;
      lastStaff = stave;
    }
    if (o.showTab && system.tabTop !== null) {
      const stave = new TabStave(ml.x, system.tabTop - STAFF_LINE_GAP * 4, ml.width, {
        numLines: o.strings,
        spacingBetweenLinesPx: STAFF_LINE_GAP,
      });
      if (isFirst) stave.addTabGlyph();
      if (isLast) stave.setEndBarType(ml.index === doc.measures.length - 1 ? 3 : 1);
      stave.setContext(ctx).draw();
      staves.push({ stave, kind: 'tab' });
      if (isFirst) firstTab = stave;
      lastTab = stave;
    }

    for (const { stave, kind } of staves) {
      if (events.length === 0) continue;
      const notes: (StaveNote | TabNote | GhostNote)[] =
        kind === 'staff' ? events.map((e) => staffNote(e, o.clef)) : events.map((e) => tabNote(e, doc));
      const voice = new Voice({ numBeats: doc.meta.beats, beatValue: doc.meta.beatType }).setMode(Voice.Mode.SOFT);
      voice.addTickables(notes);
      if (kind === 'staff') Accidental.applyAccidentals([voice], o.keySpec);
      const room = Math.max(20, ml.width - ml.prefix - 24);
      new Formatter().joinVoices([voice]).format([voice], room);
      // Move each note to its box so the cursor and a tap agree with the drawing.
      const startX = stave.getNoteStartX();
      notes.forEach((n, idx) => {
        const box = boxes[idx];
        if (!box) return;
        n.getTickContext().setX(Math.max(0, box.x + Math.min(box.w * 0.2, 8) - startX));
      });
      const beams = kind === 'staff' ? Beam.generateBeams(notes as StaveNote[]) : [];
      const tuplets = tupletGroups(events, notes).map((g) => new Tuplet(g));
      voice.draw(ctx, stave);
      beams.forEach((b) => b.setContext(ctx).draw());
      tuplets.forEach((t) => t.setContext(ctx).draw());
      if (kind === 'staff') staffNotes.set(ml.index, notes as StaveNote[]);
    }
  });

  // A tie whose far end is in the next (or previous) system is drawn as a half tie running to the edge.
  for (const pair of ties) {
    const first = staffNotes.get(pair.from.measure)?.[pair.from.event];
    const last = staffNotes.get(pair.to.measure)?.[pair.to.event];
    if (!first && !last) continue;
    new StaveTie({
      firstNote: first ?? null,
      lastNote: last ?? null,
      firstIndexes: [pair.from.head],
      lastIndexes: [pair.to.head],
    })
      .setContext(ctx)
      .draw();
  }

  if (firstStaff && firstTab) {
    new StaveConnector(firstStaff, firstTab).setType('singleLeft').setContext(ctx).draw();
    if (lastStaff && lastTab) new StaveConnector(lastStaff, lastTab).setType('singleRight').setContext(ctx).draw();
  }
}
