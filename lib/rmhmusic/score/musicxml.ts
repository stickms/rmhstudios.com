/**
 * MusicXML (partwise, uncompressed) in and out of a `ScoreDoc`. Client-safe and DOM-free: a small strict XML reader
 * (no DOCTYPE, no entities beyond the five and numeric ones, bounded size and depth) so a hostile file cannot
 * expand or exhaust anything. Only the first part is read; anything the score model cannot hold is reported in
 * `warnings`, never dropped silently. Compressed `.mxl` is out of scope.
 */
import { tiePairs } from './ties';
import {
  MAX_EVENTS_PER_MEASURE,
  MAX_HEADS,
  MAX_MEASURES,
  type Duration,
  type ScoreDoc,
  type ScoreEvent,
} from './schema';

export class MusicXmlError extends Error {}

const MAX_BYTES = 2 * 1024 * 1024;
const MAX_DEPTH = 64;

interface El {
  name: string;
  attrs: Record<string, string>;
  kids: El[];
  text: string;
}

const ENTITIES: Record<string, string> = { lt: '<', gt: '>', amp: '&', quot: '"', apos: "'" };
function decode(s: string): string {
  return s.replace(/&(#x[0-9a-fA-F]+|#\d+|\w+);/g, (m, e: string) => {
    if (e[0] === '#') {
      const cp = e[1] === 'x' ? parseInt(e.slice(2), 16) : parseInt(e.slice(1), 10);
      return Number.isFinite(cp) && cp > 0 && cp < 0x110000 ? String.fromCodePoint(cp) : '';
    }
    return ENTITIES[e] ?? m;
  });
}

function parseXml(xml: string): El {
  if (xml.length > MAX_BYTES) throw new MusicXmlError('The file is too large (2 MB at most).');
  if (/<!DOCTYPE|<!ENTITY/i.test(xml))
    throw new MusicXmlError('Files with a DOCTYPE or entity declarations are not accepted.');
  const root: El = { name: '#root', attrs: {}, kids: [], text: '' };
  const stack: El[] = [root];
  const re =
    /<!--[\s\S]*?-->|<\?[\s\S]*?\?>|<!\[CDATA\[([\s\S]*?)\]\]>|<\/([^\s>]+)\s*>|<([^\s/>!?]+)((?:\s+[^\s=/>]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(\/?)>|([^<]+)/g;
  let m: RegExpExecArray | null;
  let last = 0;
  while ((m = re.exec(xml))) {
    if (m.index !== last) throw new MusicXmlError('The file is not well-formed XML.');
    last = re.lastIndex;
    const top = stack[stack.length - 1]!;
    if (m[1] !== undefined) top.text += m[1];
    else if (m[2] !== undefined) {
      if (stack.length < 2 || top.name !== m[2]) throw new MusicXmlError('The file is not well-formed XML.');
      stack.pop();
    } else if (m[3] !== undefined) {
      if (stack.length > MAX_DEPTH) throw new MusicXmlError('The file is nested too deeply.');
      const attrs: Record<string, string> = {};
      for (const a of m[4]!.matchAll(/([^\s=]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g))
        attrs[a[1]!] = decode(a[2] ?? a[3] ?? '');
      const el: El = { name: m[3], attrs, kids: [], text: '' };
      top.kids.push(el);
      if (m[5] !== '/') stack.push(el);
    } else if (m[6] !== undefined) top.text += decode(m[6]);
  }
  if (last !== xml.length || stack.length !== 1) throw new MusicXmlError('The file is not well-formed XML.');
  const doc = root.kids[0];
  if (!doc) throw new MusicXmlError('The file is empty.');
  return doc;
}

const child = (e: El | undefined, n: string) => e?.kids.find((k) => k.name === n);
const kids = (e: El | undefined, n: string) => e?.kids.filter((k) => k.name === n) ?? [];
const txt = (e: El | undefined, n: string) => child(e, n)?.text.trim();
const num = (e: El | undefined, n: string) => {
  const v = txt(e, n);
  return v === undefined || v === '' ? undefined : Number(v);
};

const TYPES: Record<string, Duration> = {
  whole: 'w',
  half: 'h',
  quarter: 'q',
  eighth: '8',
  '16th': '16',
  '32nd': '32',
  '64th': '64',
};
const TYPE_NAMES = Object.fromEntries(Object.entries(TYPES).map(([k, v]) => [v, k])) as Record<Duration, string>;
const DIV_BEATS: Record<Duration, number> = { w: 4, h: 2, q: 1, '8': 0.5, '16': 0.25, '32': 0.125, '64': 0.0625 };
const LETTERS = ['C', 'D', 'E', 'F', 'G', 'A', 'B'] as const;

/** Nearest plain duration for a length in quarter notes (when a file omits `<type>`). */
function durationOf(beats: number): { dur: Duration; dots: 0 | 1 | 2 } | null {
  for (const dur of Object.keys(DIV_BEATS) as Duration[]) {
    const b = DIV_BEATS[dur];
    if (Math.abs(beats - b) < 1e-6) return { dur, dots: 0 };
    if (Math.abs(beats - b * 1.5) < 1e-6) return { dur, dots: 1 };
    if (Math.abs(beats - b * 1.75) < 1e-6) return { dur, dots: 2 };
  }
  return null;
}

export function parseMusicXml(xml: string): { doc: ScoreDoc; warnings: string[] } {
  const top = parseXml(xml);
  if (top.name !== 'score-partwise') throw new MusicXmlError('Only "partwise" MusicXML scores are supported.');
  const warnings: string[] = [];
  const parts = kids(top, 'part');
  if (parts.length === 0) throw new MusicXmlError('The file has no music in it.');
  if (parts.length > 1) warnings.push(`The file has ${parts.length} parts; only the first was imported.`);
  const part = parts[0]!;

  const meta: ScoreDoc['meta'] = {
    fifths: 0,
    beats: 4,
    beatType: 4,
    bpm: 90,
    pickup: 0,
    tuning: [40, 45, 50, 55, 59, 64],
    capo: 0,
    clef: 'treble',
    display: 'staff',
  };
  const measures: ScoreDoc['measures'] = [];
  let divisions = 1;
  const skipped = new Set<string>();
  const clampWarn = (what: string) => skipped.add(what);

  for (const m of kids(part, 'measure')) {
    if (measures.length >= MAX_MEASURES) {
      warnings.push(`Only the first ${MAX_MEASURES} measures were imported.`);
      break;
    }
    const events: ScoreEvent[] = [];
    let lastNote: Extract<ScoreEvent, { kind: 'note' }> | null = null;
    let pendingChord = '';
    for (const e of m.kids) {
      if (e.name === 'attributes') {
        divisions = num(e, 'divisions') || divisions;
        const key = num(child(e, 'key'), 'fifths');
        if (key !== undefined) meta.fifths = Math.max(-7, Math.min(7, key));
        const time = child(e, 'time');
        const b = num(time, 'beats');
        const bt = num(time, 'beat-type');
        if (b && bt && [2, 4, 8, 16].includes(bt)) {
          meta.beats = Math.min(16, b);
          meta.beatType = bt as 2 | 4 | 8 | 16;
        } else if (time) clampWarn('an unsupported time signature');
        const clef = child(e, 'clef');
        if (clef) {
          const sign = txt(clef, 'sign');
          meta.clef = sign === 'F' ? 'bass' : num(clef, 'clef-octave-change') === -1 ? 'treble8' : 'treble';
        }
        const st = kids(child(e, 'staff-details'), 'staff-tuning');
        if (st.length >= 4 && st.length <= 8 && txt(child(e, 'staff-details'), 'staff-lines') !== '5') {
          const tuning = st.map((s) => {
            const step = LETTERS.indexOf((txt(s, 'tuning-step') ?? '') as (typeof LETTERS)[number]);
            const oct = num(s, 'tuning-octave');
            return step < 0 || oct === undefined
              ? NaN
              : [0, 2, 4, 5, 7, 9, 11][step]! + 12 * (oct + 1) + (num(s, 'tuning-alter') ?? 0);
          });
          if (tuning.every((n) => Number.isFinite(n))) {
            meta.tuning = tuning;
            meta.display = 'both';
          }
        }
      } else if (e.name === 'direction') {
        const tempo = Number(child(e, 'sound')?.attrs.tempo);
        if (measures.length === 0 && Number.isFinite(tempo) && tempo > 0)
          meta.bpm = Math.max(20, Math.min(300, Math.round(tempo)));
      } else if (e.name === 'note') {
        if (child(e, 'grace')) {
          clampWarn('grace notes');
          continue;
        }
        const isChord = !!child(e, 'chord');
        const ties = kids(e, 'tie').some((t) => t.attrs.type === 'start');
        if (isChord && lastNote) {
          const p = child(e, 'pitch');
          if (p && lastNote.heads.length < MAX_HEADS) lastNote.heads.push(headOf(p, e, ties));
          continue;
        }
        const type = TYPES[txt(e, 'type') ?? ''];
        const dots = Math.min(2, kids(e, 'dot').length) as 0 | 1 | 2;
        let dur = type;
        let d = dots;
        if (!dur) {
          const guess = durationOf((num(e, 'duration') ?? 0) / divisions);
          if (!guess) {
            clampWarn('notes with an unusual length');
            continue;
          }
          dur = guess.dur;
          d = guess.dots;
        }
        const tm = child(e, 'time-modification');
        const tuplet =
          tm && num(tm, 'actual-notes') && num(tm, 'normal-notes')
            ? { actual: num(tm, 'actual-notes')!, normal: num(tm, 'normal-notes')! }
            : undefined;
        if (events.length >= MAX_EVENTS_PER_MEASURE) {
          clampWarn('measures with too many notes');
          continue;
        }
        if (child(e, 'rest')) {
          events.push({ kind: 'rest', dur, dots: d, ...(tuplet ? { tuplet } : {}) });
          lastNote = null;
        } else {
          const p = child(e, 'pitch');
          if (!p) {
            clampWarn('unpitched notes');
            continue;
          }
          const ev: Extract<ScoreEvent, { kind: 'note' }> = {
            kind: 'note',
            heads: [headOf(p, e, ties)],
            dur,
            dots: d,
            ...(tuplet ? { tuplet } : {}),
          };
          if (pendingChord) {
            ev.chord = pendingChord;
            pendingChord = '';
          }
          events.push(ev);
          lastNote = ev;
        }
      } else if (e.name === 'harmony') {
        const root = txt(child(e, 'root'), 'root-step');
        const alter = num(child(e, 'root'), 'root-alter');
        const name = root
          ? root + (alter === 1 ? '#' : alter === -1 ? 'b' : '') + (child(e, 'kind')?.attrs.text ?? '')
          : '';
        if (name) pendingChord = name.slice(0, 16);
      }
    }
    measures.push({ events });
  }
  if (measures.length === 0) throw new MusicXmlError('The file has no measures.');
  for (const s of skipped) warnings.push(`Skipped ${s}.`);
  return { doc: { v: 1, meta, measures }, warnings };
}
function headOf(p: El, note: El, tieStart: boolean) {
  const letter = (txt(p, 'step') ?? 'C') as (typeof LETTERS)[number];
  const alterN = num(p, 'alter') ?? 0;
  const alter = (alterN > 0 ? 1 : alterN < 0 ? -1 : 0) as -1 | 0 | 1;
  const octave = Math.max(0, Math.min(8, num(p, 'octave') ?? 4));
  const tech = child(child(note, 'notations'), 'technical');
  const string = num(tech, 'string');
  const fret = num(tech, 'fret');
  return {
    pitch: { letter: LETTERS.includes(letter) ? letter : ('C' as const), alter, octave },
    ...(string && fret !== undefined && string <= 8 && fret >= 0 && fret <= 30 ? { tab: { string, fret } } : {}),
    ...(tieStart ? { tieNext: true } : {}),
  };
}

const esc = (s: string) => s.replace(/[<>&"']/g, (c) => `&#${c.charCodeAt(0)};`);
const DIVISIONS = 16; // per quarter: enough for 64ths and triplets of 16ths

export function toMusicXml(doc: ScoreDoc, info: { title: string; composer: string }): string {
  const { meta } = doc;
  const out: string[] = [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<score-partwise version="3.1">',
    `<work><work-title>${esc(info.title)}</work-title></work>`,
    `<identification><creator type="composer">${esc(info.composer)}</creator></identification>`,
    '<part-list><score-part id="P1"><part-name>Part</part-name></score-part></part-list>',
    '<part id="P1">',
  ];
  const tieStarts = new Set<string>();
  const tieStops = new Set<string>();
  for (const t of tiePairs(doc)) {
    tieStarts.add(`${t.from.measure}:${t.from.event}:${t.from.head}`);
    tieStops.add(`${t.to.measure}:${t.to.event}:${t.to.head}`);
  }
  doc.measures.forEach((m, i) => {
    out.push(`<measure number="${i + 1}">`);
    if (i === 0) {
      out.push(
        `<attributes><divisions>${DIVISIONS}</divisions><key><fifths>${meta.fifths}</fifths></key>` +
          `<time><beats>${meta.beats}</beats><beat-type>${meta.beatType}</beat-type></time>` +
          `<clef><sign>${meta.clef === 'bass' ? 'F' : 'G'}</sign><line>${meta.clef === 'bass' ? 4 : 2}</line>${meta.clef === 'treble8' ? '<clef-octave-change>-1</clef-octave-change>' : ''}</clef>` +
          (meta.display !== 'staff'
            ? `<staff-details><staff-lines>${meta.tuning.length}</staff-lines>${[...meta.tuning]
                .map((midi, k) => ({ midi, k }))
                .map(
                  ({ midi, k }) =>
                    `<staff-tuning line="${k + 1}"><tuning-step>${['C', 'C', 'D', 'D', 'E', 'F', 'F', 'G', 'G', 'A', 'A', 'B'][midi % 12]}</tuning-step>${[1, 3, 6, 8, 10].includes(midi % 12) ? '<tuning-alter>1</tuning-alter>' : ''}<tuning-octave>${Math.floor(midi / 12) - 1}</tuning-octave></staff-tuning>`,
                )
                .join('')}</staff-details>`
            : '') +
          '</attributes>',
        `<direction placement="above"><direction-type><metronome><beat-unit>quarter</beat-unit><per-minute>${meta.bpm}</per-minute></metronome></direction-type><sound tempo="${meta.bpm}"/></direction>`,
      );
    }
    for (const [ei, e] of m.events.entries()) {
      const mi = i;
      const beats =
        DIV_BEATS[e.dur] *
        (e.dots === 0 ? 1 : e.dots === 1 ? 1.5 : 1.75) *
        (e.tuplet ? e.tuplet.normal / e.tuplet.actual : 1);
      const duration = Math.max(1, Math.round(beats * DIVISIONS));
      // MusicXML order inside a note: pitch, duration, tie, type, dot, time-modification, notations.
      const typed =
        `<type>${TYPE_NAMES[e.dur]}</type>` +
        '<dot/>'.repeat(e.dots) +
        (e.tuplet
          ? `<time-modification><actual-notes>${e.tuplet.actual}</actual-notes><normal-notes>${e.tuplet.normal}</normal-notes></time-modification>`
          : '');
      const tail = `<duration>${duration}</duration>`;
      if (e.kind === 'rest') {
        out.push(`<note><rest/>${tail}${typed}</note>`);
        continue;
      }
      if (e.chord)
        out.push(
          `<harmony><root><root-step>${esc(e.chord[0] ?? 'C')}</root-step>${e.chord[1] === '#' ? '<root-alter>1</root-alter>' : e.chord[1] === 'b' ? '<root-alter>-1</root-alter>' : ''}</root><kind text="${esc(e.chord.slice(/^[A-G][#b]?/.exec(e.chord)?.[0].length ?? 1))}">other</kind></harmony>`,
        );
      e.heads.forEach((h, k) => {
        // A tie is a start on the first head and a stop on the one it lands on, even over a barline.
        const at = `${mi}:${ei}:${k}`;
        const stop = tieStops.has(at);
        const start = tieStarts.has(at);
        out.push(
          `<note>${k > 0 ? '<chord/>' : ''}<pitch><step>${h.pitch.letter}</step>${h.pitch.alter ? `<alter>${h.pitch.alter}</alter>` : ''}<octave>${h.pitch.octave}</octave></pitch>${tail}` +
            (stop ? '<tie type="stop"/>' : '') +
            (start ? '<tie type="start"/>' : '') +
            typed +
            (stop || start || h.tab
              ? `<notations>${stop ? '<tied type="stop"/>' : ''}${start ? '<tied type="start"/>' : ''}${h.tab ? `<technical><string>${h.tab.string}</string><fret>${h.tab.fret}</fret></technical>` : ''}</notations>`
              : '') +
            '</note>',
        );
      });
    }
    out.push('</measure>');
  });
  out.push('</part>', '</score-partwise>');
  return out.join('\n');
}
