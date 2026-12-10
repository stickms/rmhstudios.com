/**
 * The clinic walk's rooms: one per screen of scroll, in walking order. Words live in `ClinicPage.tsx` (every string goes
 * through `t()` with a literal key); this file holds what is not text: the room's anchor, the shape the shader draws in
 * it (`form`, the id `form()` in `shader.ts` switches on) and the Deeplink pages its links open.
 *
 * The side the form stands on alternates right, left, right (`sd()` in the shader), and the words take the other side:
 * the odd rooms (`words: 'end'`) set their words on the inline-end side.
 */
import type { DlTo } from '../shared';

/** Form ids, as `form()` in `shader.ts` reads them. */
export const FORM = { blob: 0, gyroscope: 1, orb: 2, eye: 3, spine: 4, blade: 5, lamp: 6, ball: 7 } as const;

export interface ClinicRoom {
  /** The section's id, and the hash a link to the room uses. */
  id: string;
  form: (typeof FORM)[keyof typeof FORM];
  /** Which side the words take on a wide screen. */
  words: 'start' | 'end';
  /** The Deeplink pages the room's links open, in the order the words name them. */
  links: readonly DlTo[];
}

export const CLINIC_ROOMS: readonly ClinicRoom[] = [
  { id: 'lobby', form: FORM.blob, words: 'start', links: ['/deeplink/charter'] },
  {
    id: 'research',
    form: FORM.gyroscope,
    words: 'end',
    links: ['/deeplink/co-scientist', '/deeplink/methods', '/deeplink/open-problems', '/deeplink/bibliography'],
  },
  { id: 'scan', form: FORM.orb, words: 'start', links: ['/deeplink/instrument'] },
  {
    id: 'optics',
    form: FORM.eye,
    words: 'end',
    links: ['/deeplink/capabilities/signal-quality', '/deeplink/capabilities/decoder-design'],
  },
  {
    id: 'neural',
    form: FORM.spine,
    words: 'start',
    links: ['/deeplink/atlas', '/deeplink/capabilities/calibration-drift'],
  },
  {
    id: 'foundry',
    form: FORM.blade,
    words: 'end',
    links: ['/deeplink/capabilities', '/deeplink/capabilities/closed-loop-simulation', '/deeplink/capabilities/dataset-audit'],
  },
  { id: 'theatre', form: FORM.lamp, words: 'start', links: ['/deeplink/ethics'] },
  {
    id: 'recovery',
    form: FORM.ball,
    words: 'end',
    links: ['/deeplink/capabilities/write-up', '/deeplink/glossary'],
  },
];

/** Metres of corridor between two rooms; the shader's `D`. */
export const ROOM_SPACING = 9;
