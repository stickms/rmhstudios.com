/**
 * Endings (H3.2): the three choices, their epilogue levels and the flag-dependent epilogue lines.
 *
 * Flags change what the epilogue SAYS, never which endings are available. `endingLines` returns the
 * ordered variant lines for an ending given the saved flags; every key has a short English default
 * in the story's voice now, which the H4.7 author may reword (a reworded line is a NEW key, because
 * `defaultValue` only applies to a missing key — repo CLAUDE.md, i18n).
 *
 * Pure data, environment-agnostic. (The `harmonic_ending` entity lives in flow-entities.ts.)
 */
import { EPILOGUE_LEVELS } from './chapters';
import { ENDINGS, type Ending, type FlagValue } from './flags';

export { ENDINGS, EPILOGUE_LEVELS };
export type { Ending };

export const isEnding = (v: string): v is Ending => (ENDINGS as readonly string[]).includes(v);

export const epilogueLevel = (e: Ending): string => EPILOGUE_LEVELS[e];

export interface EndingLine {
  key: string;
  defaultValue: string;
}

interface Variants {
  /** Always played. */
  base: EndingLine;
  /** After `sanaHelped` is true / false. */
  sana: { yes: EndingLine; no: EndingLine };
  /** After `vossSpared` is true / false. */
  voss: { yes: EndingLine; no: EndingLine };
}

const line = (key: string, defaultValue: string): EndingLine => ({ key, defaultValue });

/**
 * The data table (H4.7): the closing lines, in Ines's own voice (an epilogue is her looking back, so
 * the subtitles are hers). Keys are `ch7.end.*`; the H3.2 placeholders `ch7.ending.*` are retired.
 */
const TABLE: Record<Ending, Variants> = {
  anchor: {
    base: line(
      'ch7.end.anchor.base',
      'The ship sits on the ice. Fresh paint over a broken hull, and nobody aboard.',
    ),
    sana: {
      yes: line('ch7.end.anchor.sana_yes', 'Sana reads the gauges aloud. For once they agree.'),
      no: line(
        'ch7.end.anchor.sana_no',
        'There is no one to check the gauges with. I read them twice.',
      ),
    },
    voss: {
      yes: line(
        'ch7.end.anchor.voss_yes',
        'Voss put his rifle down when the crew went. He has not picked it up.',
      ),
      no: line(
        'ch7.end.anchor.voss_no',
        'The lamps along the fence are dark. Only the Trust is coming.',
      ),
    },
  },
  release: {
    base: line(
      'ch7.end.release.base',
      'The ship comes in to Port Calder. The harbour is grey, and the year is 1971.',
    ),
    sana: {
      yes: line(
        'ch7.end.release.sana_yes',
        'Sana stands beside me and counts the cranes, to be sure they are real.',
      ),
      no: line(
        'ch7.end.release.sana_no',
        'No one beside me knows what year this is. I read it off a newspaper on a bollard.',
      ),
    },
    voss: {
      yes: line(
        'ch7.end.release.voss_yes',
        'Voss sits on a bollard and watches the water. He has no one to report to.',
      ),
      no: line(
        'ch7.end.release.voss_no',
        'Nobody from Meridian is on this quay. In 1971 there is no Meridian.',
      ),
    },
  },
  silence: {
    base: line('ch7.end.silence.base', 'The hum is gone. The ice is only ice.'),
    sana: {
      yes: line(
        'ch7.end.silence.sana_yes',
        'I do not know where Sana is. I know she is not in a cell. I made sure of that.',
      ),
      no: line('ch7.end.silence.sana_no', 'I left a door shut once. I think about it, walking.'),
    },
    voss: {
      yes: line('ch7.end.silence.voss_yes', 'I hope Voss got home. I let him.'),
      no: line('ch7.end.silence.voss_no', 'I do not look back. There is nothing to look back at.'),
    },
  },
};

export type EndingSlot = 'base' | 'sana_yes' | 'sana_no' | 'voss_yes' | 'voss_no';
export const ENDING_SLOTS: readonly EndingSlot[] = [
  'base',
  'sana_yes',
  'sana_no',
  'voss_yes',
  'voss_no',
];

/** One ending's lines by slot (the chapter 7 scripts and levels are built from this). */
export function endingSlots(e: Ending): Record<EndingSlot, EndingLine> {
  const t = TABLE[e];
  return {
    base: t.base,
    sana_yes: t.sana.yes,
    sana_no: t.sana.no,
    voss_yes: t.voss.yes,
    voss_no: t.voss.no,
  };
}

/** The epilogue's variant lines, in play order: base, then Sana's, then Voss's. */
export function endingLines(
  ending: Ending,
  flags: Readonly<Record<string, FlagValue>>,
): EndingLine[] {
  const t = TABLE[ending];
  return [
    t.base,
    flags.sanaHelped === true ? t.sana.yes : t.sana.no,
    flags.vossSpared === true ? t.voss.yes : t.voss.no,
  ];
}

/** Every line of every ending (catalogue and tests). */
export const ALL_ENDING_LINES: readonly EndingLine[] = ENDINGS.flatMap((e) => {
  const t = TABLE[e];
  return [t.base, t.sana.yes, t.sana.no, t.voss.yes, t.voss.no];
});
