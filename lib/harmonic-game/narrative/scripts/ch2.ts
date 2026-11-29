/**
 * Chapter 2, "Listening Post" (plan H4.2). Ines goes through Meridian Recovery's antenna array to
 * the container cell where Sana Kade is held. Odile Brandt is on the Trust's radio; Commander Teo
 * Voss is only ever a voice on Meridian's PA and radio: a company man reading a schedule. Short,
 * literal lines. Keys `ch2.<scene>.<n>`; the English catalogue is `locales/en/harmonic.json`
 * (keep the defaults identical).
 *
 * Scenes: `fence` (the cut in the fence), `array` (the masts), `yard` (the pulse pistol), `ops`
 * (Voss on the PA, the window), `alert` (a squad has seen her), `sana` (the cell), `helped` /
 * `left` (the two choices), `mast` (the countdown; the chapter ends when it finishes).
 */
import { radio, say } from '../speakers';
import type { DialogueScript } from '../types';

export const CH2_SCRIPTS: DialogueScript[] = [
  {
    id: 'ch2.fence',
    once: true,
    lines: [
      radio('odile', 'ch2.fence.1', 'Ines. You are through the wire. Can you see the masts?'),
      say('ines', 'ch2.fence.2', 'Rows of them. Floodlights between. Cables run along the ice.'),
      radio(
        'odile',
        'ch2.fence.3',
        'That is the array. Meridian uses it to predict where the ship will appear.',
      ),
      radio('odile', 'ch2.fence.4', 'Their people are on the ground. Stay out of the light.'),
    ],
  },
  {
    id: 'ch2.array',
    once: true,
    lines: [
      say('ines', 'ch2.array.1', 'Sentries between the rows. They face away from the lane.'),
      radio(
        'odile',
        'ch2.array.2',
        'Keep low and keep moving. The cable runs will hide your legs.',
      ),
      radio('odile', 'ch2.array.3', 'There is a tower to the north. Assume it has a rifle.'),
    ],
  },
  {
    id: 'ch2.yard',
    once: true,
    lines: [
      say('ines', 'ch2.yard.1', 'A pulse pistol, left on a crate. Twelve rounds.'),
      radio('odile', 'ch2.yard.2', 'Use it only if you must. The rounds are loud.'),
    ],
  },
  {
    id: 'ch2.ops',
    once: true,
    lines: [
      radio('voss', 'ch2.ops.1', 'All posts, this is Voss. The window opens in under an hour.'),
      radio('voss', 'ch2.ops.2', 'Crews to the control mast on my word. No one leaves the array.'),
      radio('voss', 'ch2.ops.3', 'The detainee in cell two stays where she is. That is all.'),
      say('ines', 'ch2.ops.4', 'A window. A detainee. That is who I came for.'),
    ],
  },
  {
    id: 'ch2.alert',
    once: true,
    lines: [
      radio('voss', 'ch2.alert.1', 'Contact in the array. Squad leaders, report.'),
      radio('voss', 'ch2.alert.2', 'Hold your sectors. Do not chase.'),
    ],
  },
  {
    id: 'ch2.sana',
    once: true,
    lines: [
      say('sana', 'ch2.sana.1', 'You are not Meridian. Meridian does not come in quietly.'),
      say('ines', 'ch2.sana.2', 'Ines Vahl. The Calder Trust sent me. Are you Sana Kade?'),
      say('sana', 'ch2.sana.3', 'I was their resonance analyst. Now I am their problem.'),
      say('sana', 'ch2.sana.4', 'I said the Drive should not be tuned. They locked the door.'),
      say(
        'sana',
        'ch2.sana.5',
        'I have the tuning keys. Without them the control mast stays shut.',
      ),
      say(
        'sana',
        'ch2.sana.6',
        'Open the cell and I walk out with you. Or take the keys through the slot.',
      ),
    ],
  },
  {
    id: 'ch2.helped',
    once: true,
    lines: [
      say('sana', 'ch2.helped.1', 'Nine days in a box. Thank you.'),
      say('sana', 'ch2.helped.2', 'Here are the keys. I will follow your tracks to the mast.'),
      say('ines', 'ch2.helped.3', 'Stay close to the cables.'),
    ],
  },
  {
    id: 'ch2.left',
    once: true,
    lines: [
      say('sana', 'ch2.left.1', 'You are leaving me here.'),
      say('ines', 'ch2.left.2', 'I cannot carry you out past their lamps.'),
      say('sana', 'ch2.left.3', 'Then take the keys. They open the control mast.'),
      say('sana', 'ch2.left.4', 'Go. They always come for the keys.'),
    ],
  },
  {
    id: 'ch2.mast',
    once: true,
    lines: [
      say('ines', 'ch2.mast.1', 'Odile. The screen shows a count.'),
      radio('odile', 'ch2.mast.2', 'Read it to me.'),
      say('ines', 'ch2.mast.3', 'Forty minutes, and falling.'),
      radio('odile', 'ch2.mast.4', 'That is the next still point. The ship becomes solid there.'),
      say('ines', 'ch2.mast.5', 'Then I have forty minutes to reach the focus on the ice.'),
      radio('odile', 'ch2.mast.6', 'I will keep the line open.'),
    ],
  },
];
