/**
 * The clinic walk's rooms: one per screen of scroll, in walking order. Words live in `ClinicPage.tsx` (every string goes
 * through `t()` with a literal key); this file holds what is not text: the room's anchor, the object that stands in it
 * (`form`, built in `stage/objects/`) and the Deeplink pages its links open.
 *
 * The object stands on the right, then the left, then the right (`plinthAt()` in `stage/building.ts`, from the floor plan in
 * `stage/route.ts`, which also says where each room is and how the walk gets from one to the next), and the words take the
 * other side: the odd rooms (`words: 'end'`) set their words on the inline-end side.
 */
import type { DlTo } from '../shared';

/** The object in each room: a cybernetic forearm, the Co-scientist chip in its dock, a scanner ring, an ocular implant, the chrome spine, a blade, a surgical light and a calibration injector. */
export const FORM = {
  forearm: 'forearm',
  chip: 'chip',
  scanner: 'scanner',
  eye: 'eye',
  spine: 'spine',
  blade: 'blade',
  lamp: 'lamp',
  injector: 'injector',
} as const;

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
  { id: 'lobby', form: FORM.forearm, words: 'start', links: ['/deeplink/overview', '/deeplink/charter'] },
  {
    id: 'research',
    form: FORM.chip,
    words: 'end',
    links: ['/deeplink/co-scientist', '/deeplink/methods', '/deeplink/open-problems', '/deeplink/bibliography'],
  },
  { id: 'scan', form: FORM.scanner, words: 'start', links: ['/deeplink/instrument'] },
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
    form: FORM.injector,
    words: 'end',
    links: ['/deeplink/capabilities/write-up', '/deeplink/glossary'],
  },
];

/**
 * The room a Deeplink address belongs to: the room whose words link to it. A capability or a plate that no room names
 * belongs to the room of its kind (the Foundry, the Neural lab), and anything else to the Lobby. The frame on every
 * subpage reads this to name the room and to lead back to it.
 */
export function roomOfPath(pathname: string): ClinicRoom {
  const path = pathname.replace(/\/+$/, '') || '/deeplink';
  const named = CLINIC_ROOMS.find((r) => (r.links as readonly string[]).includes(path));
  if (named) return named;
  const kind = path.startsWith('/deeplink/capabilities/') ? 'foundry' : path.startsWith('/deeplink/atlas/') ? 'neural' : 'lobby';
  return CLINIC_ROOMS.find((r) => r.id === kind)!;
}

/** The hash of a room on the walk, as the walk's own sections write it. */
export const roomAnchor = (id: string) => `clinic-${id}`;
