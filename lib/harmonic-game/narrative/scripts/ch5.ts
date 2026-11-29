/**
 * Chapter 5, "The Long Corridor" (plan H4.5). Ines at the engine room door, Pavel just lost in a
 * skip. Odile Brandt reaches her by radio from 2030, with gaps (written as "..."). On the fourth
 * pass Ines hears her own voice on the radio, an hour ahead: `ch5.voice.2` is that line, and the
 * last pass (`ch5.straighten`) says it again under the SAME key, so it is literally the same words.
 * Keys `ch5.<scene>.<n>`; the English catalogue is `locales/en/harmonic.json` (keep defaults identical).
 *
 * Scenes, in play order: `start` -> `pass2` -> `pass3` (the Chorus) -> `chorus_done` -> `voice` ->
 * `pass5` -> `straighten` -> `end`.
 */
import { radio, say } from '../speakers';
import type { DialogueScript } from '../types';

/** The line Ines hears on the radio in pass 4 and says herself in pass 5. */
export const OWN_VOICE_KEY = 'ch5.voice.2';
export const OWN_VOICE_DEFAULT = 'It is the same wall. I only have to move it.';

export const CH5_SCRIPTS: DialogueScript[] = [
  {
    id: 'ch5.start',
    once: true,
    lines: [
      say(
        'ines',
        'ch5.start.1',
        'Pavel is gone. The engine room is behind this door, and it is shut.',
      ),
      say('ines', 'ch5.start.2', 'The only way on is this corridor.'),
      radio('odile', 'ch5.start.3', 'Ines. I have you for a second. Is Pavel with you?'),
      say('ines', 'ch5.start.4', 'No. He is somewhere I cannot follow.'),
    ],
  },
  {
    id: 'ch5.pass2',
    once: true,
    lines: [
      radio(
        'odile',
        'ch5.pass2.1',
        'Ines... the carrier is wandering. I only have every third word.',
      ),
      say('ines', 'ch5.pass2.2', 'I hear you in pieces too.'),
      radio(
        'odile',
        'ch5.pass2.3',
        'The corridor. It is the same... but the year on the wall is...',
      ),
      say('ines', 'ch5.pass2.4', 'It is 1984. It was 1971 a minute ago.'),
    ],
  },
  {
    id: 'ch5.pass3',
    once: true,
    lines: [
      say('ines', 'ch5.pass3.1', 'Three of them, in a line. One man, standing in three places.'),
      radio('odile', 'ch5.pass3.2', 'Ines... count the footsteps. Only one... has weight.'),
      say('ines', 'ch5.pass3.3', 'Then I listen with the fork first.'),
    ],
  },
  {
    id: 'ch5.chorus_done',
    once: true,
    lines: [
      say('ines', 'ch5.chorus_done.1', 'One of them had weight. The rest let go of him.'),
      say('ines', 'ch5.chorus_done.2', 'The gate is open.'),
    ],
  },
  {
    id: 'ch5.voice',
    once: true,
    lines: [
      radio('odile', 'ch5.voice.1', 'Ines... someone else is on this channel.'),
      radio('ines', OWN_VOICE_KEY, OWN_VOICE_DEFAULT),
      radio('odile', 'ch5.voice.3', 'That was your voice, Ines.'),
      say('ines', 'ch5.voice.4', 'I have not said that.'),
      radio('odile', 'ch5.voice.5', 'The carrier is stamped an hour from now.'),
    ],
  },
  {
    id: 'ch5.pass5',
    once: true,
    lines: [
      say(
        'ines',
        'ch5.pass5.1',
        'Ice on the walls. The lamps are nearly dead. This is the last pass.',
      ),
      say('ines', 'ch5.pass5.2', 'There is a bulkhead here that no other year has.'),
    ],
  },
  {
    id: 'ch5.straighten',
    once: true,
    lines: [
      say('ines', OWN_VOICE_KEY, OWN_VOICE_DEFAULT),
      radio('odile', 'ch5.straighten.2', 'Ines... that is the line. Exactly as it came in.'),
      say('ines', 'ch5.straighten.3', 'Then it was true. The corridor is not turning back.'),
    ],
  },
  {
    id: 'ch5.end',
    once: true,
    lines: [
      say('ines', 'ch5.end.1', 'The corridor runs straight. The Drive is at the end of it.'),
      radio('odile', 'ch5.end.2', 'Whatever you moved is holding, Ines. Go on.'),
    ],
  },
];
