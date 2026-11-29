/**
 * Chapter 3, "Still Point" (plan H4.3). Ines starts at the control mast with the keys; Sana Kade is
 * at the console. Sana's lines vary by the `sanaHelped` flag (ch2): helped, she came along willingly;
 * not helped, she let herself out and followed the keys, colder. Voss speaks on the PA (radio
 * channel), Odile Brandt on the Trust's radio. Keys `ch3.<scene>.<n>`; the English catalogue is
 * `locales/en/harmonic.json` (keep the defaults identical).
 *
 * Scenes, in play order: `mast` -> `mast_helped` | `mast_alone` -> `attune` (the count starts),
 * `wave1`, `hut`, `sniper`, `focus` (arrival), `cohere`, `farewell_helped` | `farewell_alone`,
 * `run` (the gangway), `fail`, `deck` (the end).
 */
import { radio, say } from '../speakers';
import type { DialogueScript } from '../types';

export const CH3_SCRIPTS: DialogueScript[] = [
  {
    id: 'ch3.mast',
    once: true,
    lines: [
      say('ines', 'ch3.mast.1', 'The keys turn. The mast is awake.'),
      radio('odile', 'ch3.mast.2', 'Then the count is real. Is Sana Kade with you?'),
    ],
  },
  {
    id: 'ch3.mast_helped',
    once: true,
    lines: [
      say('sana', 'ch3.mast_helped.1', 'I am here. I followed your tracks, as I said.'),
      say('sana', 'ch3.mast_helped.2', 'I wrote the attunement. I can start it from this desk.'),
      say('ines', 'ch3.mast_helped.3', 'Start it.'),
    ],
  },
  {
    id: 'ch3.mast_alone',
    once: true,
    lines: [
      say('sana', 'ch3.mast_alone.1', 'I came by the cable runs. I did not follow you.'),
      say('sana', 'ch3.mast_alone.2', 'I followed the keys. They are what Voss wants.'),
      say(
        'sana',
        'ch3.mast_alone.3',
        'I can start the attunement from this desk. That is all I owe you.',
      ),
    ],
  },
  {
    id: 'ch3.attune',
    once: true,
    lines: [
      say(
        'sana',
        'ch3.attune.1',
        'Attunement running. The window opens in four minutes, not forty.',
      ),
      say(
        'sana',
        'ch3.attune.2',
        'The focus is east across the ice. It has to be finished there, by hand.',
      ),
      say('ines', 'ch3.attune.3', 'Voss will see the array light up.'),
      say('sana', 'ch3.attune.4', 'He will. Go. I will take the cable trench and meet you.'),
      radio(
        'odile',
        'ch3.attune.5',
        'Four minutes, Ines. Use the cover. Do not stand in the open.',
      ),
    ],
  },
  {
    id: 'ch3.wave1',
    once: true,
    lines: [
      radio(
        'voss',
        'ch3.wave1.1',
        'All posts, this is Voss. The array has been tuned from the control mast.',
      ),
      radio('voss', 'ch3.wave1.2', 'Converge on the focus. Whoever is out there, stop them.'),
      radio('voss', 'ch3.wave1.3', 'Nobody fires on the array itself.'),
    ],
  },
  {
    id: 'ch3.hut',
    once: true,
    lines: [
      say('ines', 'ch3.hut.1', 'A relay shed. The heater is on.'),
      radio('odile', 'ch3.hut.2', 'Warm up. You will need your hands steady.'),
    ],
  },
  {
    id: 'ch3.sniper',
    once: true,
    lines: [
      radio('odile', 'ch3.sniper.1', 'There is a red line on the platform ahead. That is a rifle.'),
      say('ines', 'ch3.sniper.2', 'Then I stay behind the ridges.'),
    ],
  },
  {
    id: 'ch3.focus',
    once: true,
    lines: [
      say('sana', 'ch3.focus.1', 'You made it. Look at the hull.'),
      say('ines', 'ch3.focus.2', 'It is flickering faster.'),
      say(
        'sana',
        'ch3.focus.3',
        'Each pass is closer to solid. When it holds, the gangway is yours.',
      ),
      radio('voss', 'ch3.focus.4', 'Ms. Kade. Step away from the console. No one has to be hurt.'),
      say('sana', 'ch3.focus.5', 'He means that. He will still shoot.'),
      radio('odile', 'ch3.focus.6', 'Ines, whatever that ship is, it is about to be real.'),
    ],
  },
  {
    id: 'ch3.cohere',
    once: true,
    lines: [
      say('sana', 'ch3.cohere.1', 'It is holding. Go. Through the gate and up the gangway.'),
      radio('voss', 'ch3.cohere.2', 'Seal the compound. That ship does not leave with her.'),
      say('ines', 'ch3.cohere.3', 'Sana. Come with me.'),
    ],
  },
  {
    id: 'ch3.farewell_helped',
    once: true,
    lines: [
      say(
        'sana',
        'ch3.farewell_helped.1',
        'I came this far because you asked. Go the rest of the way.',
      ),
      say('sana', 'ch3.farewell_helped.2', 'Someone has to hold the tuning steady. Only I can.'),
      say('ines', 'ch3.farewell_helped.3', 'I will come back for you.'),
      say('sana', 'ch3.farewell_helped.4', 'Then be quick. Climb.'),
    ],
  },
  {
    id: 'ch3.farewell_alone',
    once: true,
    lines: [
      say('sana', 'ch3.farewell_alone.1', 'I did not come for you. I came to finish this.'),
      say('sana', 'ch3.farewell_alone.2', 'The tuning drifts without a hand on it. Mine.'),
      say('ines', 'ch3.farewell_alone.3', 'They will take you.'),
      say('sana', 'ch3.farewell_alone.4', 'Perhaps. Climb.'),
    ],
  },
  {
    id: 'ch3.run',
    once: true,
    lines: [
      radio('odile', 'ch3.run.1', 'Ninety seconds. The gangway sheds sections behind you.'),
      radio('odile', 'ch3.run.2', 'Do not stop.'),
    ],
  },
  {
    id: 'ch3.fail',
    once: true,
    lines: [radio('odile', 'ch3.fail.1', 'The window closed. Go back to the foot of the gangway.')],
  },
  {
    id: 'ch3.deck',
    once: true,
    lines: [
      say('ines', 'ch3.deck.1', 'The deck is solid. It is cold and it is real.'),
      say('ines', 'ch3.deck.2', 'The ice is falling away under us.'),
      radio('sana', 'ch3.deck.3', 'Go well, Ines.'),
      radio('odile', 'ch3.deck.4', 'The ship is under way. Hold on to something.'),
    ],
  },
];
