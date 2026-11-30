/**
 * Chapter 7, "Harmonic" (plan H4.7): the console scene and the three epilogues. Keys `ch7.<scene>.<n>`;
 * the English catalogue is `locales/en/harmonic.json` (keep the defaults identical). The closing lines
 * of each epilogue come from `narrative/endings.ts` (`ch7.end.<ending>.<slot>`), one script per slot,
 * id = key, so the level plays exactly what `endingLines(ending, flags)` returns.
 *
 * Scenes: `console` (Lind, at the Drive), `sana_yes` / `sana_no` and `voss_yes` / `voss_no` (the flags
 * change what is said, never what is possible), `options` (the three choices and their costs),
 * `seq.<ending>` (the beat before the level changes); epilogues `anchor.*`, `release.*`, `silence.*`.
 */
import { ENDINGS } from '../flags';
import { ENDING_SLOTS, endingSlots } from '../endings';
import { radio, say } from '../speakers';
import type { DialogueScript } from '../types';

/** How long each closing line stays up (ms): they are the last words of the run. */
const CLOSING_LINE_MS = 5200;

/** One narration script per ending slot: id = line key. */
const endingScripts = (): DialogueScript[] =>
  ENDINGS.flatMap((e) =>
    ENDING_SLOTS.map((slot) => {
      const l = endingSlots(e)[slot];
      return {
        id: l.key,
        once: true,
        lines: [say('ines', l.key, l.defaultValue, CLOSING_LINE_MS)],
      };
    }),
  );

export const CH7_SCRIPTS: DialogueScript[] = [
  {
    id: 'ch7.console',
    once: true,
    lines: [
      say('lind', 'ch7.console.1', 'You came. Good. The string is nearly spent.'),
      say('ines', 'ch7.console.2', 'Lind. How long?'),
      say('lind', 'ch7.console.3', 'Twenty minutes by your clock. The ship cannot hold longer.'),
      say(
        'lind',
        'ch7.console.4',
        'There are three things I can do. I will not choose. I chose once already.',
      ),
    ],
  },
  {
    id: 'ch7.sana_yes',
    once: true,
    lines: [
      say('sana', 'ch7.sana_yes.1', 'I will not tell you what to do. I only want it to be yours.'),
      say('ines', 'ch7.sana_yes.2', 'It will be.'),
    ],
  },
  {
    id: 'ch7.sana_no',
    once: true,
    lines: [
      say(
        'sana',
        'ch7.sana_no.1',
        'You did not open my door. I came anyway. I will not tell you what to choose.',
      ),
      say('ines', 'ch7.sana_no.2', 'That is fair.'),
    ],
  },
  {
    id: 'ch7.voss_yes',
    once: true,
    lines: [
      say(
        'lind',
        'ch7.voss_yes.1',
        'The commander is in the cargo hold. He asked me to say he will not stand in your way.',
      ),
      say('ines', 'ch7.voss_yes.2', 'Then he is better than his orders.'),
    ],
  },
  {
    id: 'ch7.voss_no',
    once: true,
    lines: [
      say('lind', 'ch7.voss_no.1', 'No one will come down the ladder now. Meridian has gone dark.'),
    ],
  },
  {
    id: 'ch7.options',
    once: true,
    lines: [
      say('lind', 'ch7.options.1', 'Anchor. I pull the ship all the way into your year.'),
      say(
        'lind',
        'ch7.options.2',
        'The crew settle into one moment each, and are gone. The ship stays, a wreck in fresh paint. The Trust keeps it.',
      ),
      say('lind', 'ch7.options.3', 'Release. I let the string finish its jump.'),
      say(
        'lind',
        'ch7.options.4',
        'The ship arrives in 1971, where it was aimed. The crew are alive. So are you, fifty-nine years early, and unknown.',
      ),
      say('lind', 'ch7.options.5', 'Silence. I stop the Drive in the middle of the string.'),
      say(
        'lind',
        'ch7.options.6',
        'Every still point collapses. The ship, the crew and the Drive go with it. You wake on the ice where you began.',
      ),
      say('lind', 'ch7.options.7', 'The panels are in front of you. Press one when you are ready.'),
    ],
  },
  {
    id: 'ch7.seq.anchor',
    once: true,
    lines: [
      say('ines', 'ch7.seq.anchor.1', 'Anchor.'),
      say('lind', 'ch7.seq.anchor.2', 'Then hold the rail. I will pull.'),
    ],
  },
  {
    id: 'ch7.seq.release',
    once: true,
    lines: [
      say('ines', 'ch7.seq.release.1', 'Release.'),
      say('lind', 'ch7.seq.release.2', 'Then let go of the year you came from.'),
    ],
  },
  {
    id: 'ch7.seq.silence',
    once: true,
    lines: [
      say('ines', 'ch7.seq.silence.1', 'Silence.'),
      say('lind', 'ch7.seq.silence.2', 'Then be very still. I will close the string.'),
    ],
  },

  // ── Anchor: the ship on the ice ──────────────────────────────────────────────────────────────
  {
    id: 'ch7.anchor.arrive',
    once: true,
    lines: [
      radio(
        'odile',
        'ch7.anchor.arrive.1',
        'Ines. The Trust trucks are on the ice. They can see the ship.',
      ),
      say('ines', 'ch7.anchor.arrive.2', 'So can I.'),
      radio('odile', 'ch7.anchor.arrive.3', 'Is it standing?'),
      say('ines', 'ch7.anchor.arrive.4', 'It is sitting. It is not going anywhere.'),
    ],
  },
  {
    id: 'ch7.anchor.deck',
    once: true,
    lines: [
      say('pavel', 'ch7.anchor.deck.1', 'Ines. I left my watch on the rail for you.'),
      say('ines', 'ch7.anchor.deck.2', 'I am here.'),
      say('pavel', 'ch7.anchor.deck.3', 'Good. That was all I was waiting for.'),
    ],
  },
  {
    id: 'ch7.anchor.watch',
    once: true,
    lines: [
      say('ines', 'ch7.anchor.watch.1', 'A steel watch, the glass cracked. It is keeping time.'),
      radio('odile', 'ch7.anchor.watch.2', 'Is that his?'),
      say('ines', 'ch7.anchor.watch.3', 'It was. It is mine now.'),
    ],
  },

  // ── Release: Port Calder, 1971 ───────────────────────────────────────────────────────────────
  {
    id: 'ch7.release.pavel',
    once: true,
    lines: [
      say('pavel', 'ch7.release.pavel.1', 'You were aboard. I do not know you.'),
      say('ines', 'ch7.release.pavel.2', 'No. I know you.'),
      say(
        'pavel',
        'ch7.release.pavel.3',
        'Then you have the advantage. Pavel Vahl, second engineer.',
      ),
      say('ines', 'ch7.release.pavel.4', 'Ines. Ines Vahl.'),
      say(
        'pavel',
        'ch7.release.pavel.5',
        'The same name. A cousin from the north? We will sort it out at the office.',
      ),
      say('ines', 'ch7.release.pavel.6', 'Yes. At the office.'),
    ],
  },
  {
    id: 'ch7.release.office',
    once: true,
    lines: [say('ines', 'ch7.release.office.1', 'The harbour register is open on the desk.')],
  },
  {
    id: 'ch7.release.log',
    once: true,
    lines: [
      say('odile', 'ch7.release.log.1', 'Trust archive. Log of O. Brandt. Last entry.'),
      say(
        'odile',
        'ch7.release.log.2',
        'Port Calder harbour register, 1971, arrivals page. Line nine: Vahl, I., salvage engineer. Came in with the Saint Ilse. Reason given: none.',
      ),
      say(
        'odile',
        'ch7.release.log.3',
        'I have looked at the page for an hour. She is in the record, so she is somewhere in the record.',
      ),
    ],
  },

  // ── Silence: the ice before chapter 1 ────────────────────────────────────────────────────────
  {
    id: 'ch7.silence.wake',
    once: true,
    lines: [
      say('ines', 'ch7.silence.wake.1', 'The wreck. The plane is where I left it.'),
      say('ines', 'ch7.silence.wake.2', 'No ship. No mast. No sound at all.'),
      say('ines', 'ch7.silence.wake.3', 'I remember all of it. Nobody else will.'),
    ],
  },
  {
    id: 'ch7.silence.walk',
    once: true,
    lines: [say('ines', 'ch7.silence.walk.1', 'The array was east. I do not go east.')],
  },

  ...endingScripts(),
];
