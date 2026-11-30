/**
 * Chapter 6, "Drive Room" (plan H4.6). Ines has broken the loop and the corridor runs straight to the
 * engine room. Meridian's first party is already aboard, with tuned troopers; the oldest Lind waits at
 * the Drive console and explains the string; Voss arrives with the second wave; Sana comes across with
 * it and turns the lamps off. Sana's lines vary by the `sanaHelped` flag (ch2): helped, she came
 * willingly to stop Voss; not helped, she came for the keys and the Drive, colder, but the lamps still
 * go out. Voss is beaten, not killed: he surrenders, and the player's choice sets `vossSpared`.
 * Keys `ch6.<scene>.<n>`; the English catalogue is `locales/en/harmonic.json` (keep the defaults
 * identical).
 *
 * Scenes, in play order: `arrive`, `lamp` (the first pull), `lind1` (the string), `lind2` (the console),
 * `breach` (Voss), `sana_helped` | `sana_alone` (the lamps go off at line 3), `surrender`,
 * `spared` | `killed`, `end`.
 */
import { radio, say } from '../speakers';
import type { DialogueScript } from '../types';

export const CH6_SCRIPTS: DialogueScript[] = [
  {
    id: 'ch6.arrive',
    once: true,
    lines: [
      say('ines', 'ch6.arrive.1', 'The corridor runs straight. Nothing loops.'),
      radio('odile', 'ch6.arrive.2', 'Ines, the Meridian boat is alongside. They are aboard.'),
      radio('odile', 'ch6.arrive.3', 'Go to the engine room. It is the only place left to stand.'),
    ],
  },
  {
    id: 'ch6.lamp',
    once: true,
    lines: [
      say('ines', 'ch6.lamp.1', 'That lamp pulled him across. The beam is the tell.'),
      say('ines', 'ch6.lamp.2', 'Take the lamp-bearers first.'),
    ],
  },
  {
    id: 'ch6.lind1',
    once: true,
    lines: [
      say('lind', 'ch6.lind1.1', 'Do not touch the rail. The field is closed, but it listens.'),
      say('ines', 'ch6.lind1.2', 'You are Halvard Lind.'),
      say('lind', 'ch6.lind1.3', 'The last of him. You walk like your grandfather.'),
      say(
        'lind',
        'ch6.lind1.4',
        'In March 1971 we fired the Drive once. It was meant to carry us across without crossing.',
      ),
      say(
        'lind',
        'ch6.lind1.5',
        'It did not carry us. It took one moment and drew it out, like a string drawn tight.',
      ),
      say(
        'lind',
        'ch6.lind1.6',
        'The ship is that moment. Fifty-nine years long. We live along it.',
      ),
      say(
        'lind',
        'ch6.lind1.7',
        'Where the string is still, you can stand on it. Elsewhere it is noise.',
      ),
      say('ines', 'ch6.lind1.8', 'The crew.'),
      say('lind', 'ch6.lind1.9', 'Every one of them, at every age they will reach.'),
    ],
  },
  {
    id: 'ch6.lind2',
    once: true,
    lines: [
      say(
        'lind',
        'ch6.lind2.1',
        'I have had fifty-nine years to read my own sums. The error is mine.',
      ),
      say('lind', 'ch6.lind2.2', 'One sign, in one line. I wrote it on a Tuesday.'),
      say(
        'lind',
        'ch6.lind2.3',
        'The string can be anchored, released or stopped. This console does all three.',
      ),
      say('ines', 'ch6.lind2.4', 'Meridian wants the console.'),
      say('lind', 'ch6.lind2.5', 'Then they are close. They carry lamps. A lamp is a small drive.'),
    ],
  },
  {
    id: 'ch6.breach',
    once: true,
    lines: [
      say('voss', 'ch6.breach.1', 'Step away from the console, Ms. Vahl.'),
      say(
        'voss',
        'ch6.breach.2',
        'That engine ends wrecks. It ends convoys that never arrive. A trust will shelve it.',
      ),
      say('ines', 'ch6.breach.3', 'Your lamps drag these people into the room to fight me.'),
      say('voss', 'ch6.breach.4', 'They were already here. I am lighting them.'),
      say('voss', 'ch6.breach.5', 'Lamps on.'),
    ],
  },
  {
    id: 'ch6.sana_helped',
    once: true,
    lines: [
      say('voss', 'ch6.sana_helped.1', 'Kade. Put that board down.'),
      say(
        'sana',
        'ch6.sana_helped.2',
        'I came across with your second wave, Teo. I walked in behind you.',
      ),
      say('sana', 'ch6.sana_helped.3', 'Ines, the lamps share one carrier. Lamps off.'),
    ],
  },
  {
    id: 'ch6.sana_alone',
    once: true,
    lines: [
      say('voss', 'ch6.sana_alone.1', 'Kade. Put that board down.'),
      say(
        'sana',
        'ch6.sana_alone.2',
        'I came for the keys and the Drive. Not for her. Not for you.',
      ),
      say('sana', 'ch6.sana_alone.3', 'The lamps share one carrier. I wrote it. Lamps off.'),
    ],
  },
  {
    id: 'ch6.surrender',
    once: true,
    lines: [
      radio('voss', 'ch6.surrender.1', 'All posts, cease fire.'),
      say('voss', 'ch6.surrender.2', 'Enough. I am down.'),
      say('ines', 'ch6.surrender.3', 'The pistol on the deck.'),
      say('voss', 'ch6.surrender.4', 'You do not know what you are standing in front of.'),
      say('ines', 'ch6.surrender.5', 'I know what it did.'),
    ],
  },
  {
    id: 'ch6.spared',
    once: true,
    lines: [
      say('ines', 'ch6.spared.1', 'Stay where you are. The Trust will send someone for you.'),
      say('voss', 'ch6.spared.2', 'You are leaving it in the hands of a salvage engineer.'),
      say('ines', 'ch6.spared.3', 'I am leaving you alive. It is what I have to give.'),
    ],
  },
  {
    id: 'ch6.killed',
    once: true,
    lines: [say('sana', 'ch6.killed.1', 'He had stopped.'), say('ines', 'ch6.killed.2', 'I know.')],
  },
  {
    id: 'ch6.end',
    once: true,
    lines: [
      say('lind', 'ch6.end.1', 'The lamps are dark and the string is loose. It is quiet.'),
      say('lind', 'ch6.end.2', 'Come to the console when you are ready. I will set the board.'),
      say('ines', 'ch6.end.3', 'Show me.'),
    ],
  },
];
