/**
 * The marquee races: the handful of statewide contests a pools coupon prints first. From the cycle's data when it has
 * races (the closest ones, President, Senate and governor), otherwise a fixed list so the coupon is never blank.
 * Client-safe and pure.
 */
import { PAINTABLE, raceKey, type Picks } from './predict';
import { OFFICE_NAME, type Office, type Race } from './types';

export interface MarqueeBox {
  /** Stable key: the race key when it comes from data, otherwise the fixed entry's own. */
  id: string;
  /** The key a painted pick is stored under, when the box maps to a real race. */
  pickKey: string | null;
  office: Office;
  /** USPS code, null for a box that stands for a whole office. */
  state: string | null;
}

/** The seven states the last presidential count was decided in; used only before the feed lists races. */
export const BATTLEGROUND_STATES = ['PA', 'MI', 'WI', 'AZ', 'GA', 'NV', 'NC'] as const;

const CLOSENESS: string[] = ['tossup', 'lean-dem', 'lean-rep', 'likely-dem', 'likely-rep', 'solid-dem', 'solid-rep'];
const OFFICE_ORDER: Record<string, number> = { president: 0, senate: 1, governor: 2 };

const rank = (r: Race): number => {
  const i = r.rating ? CLOSENESS.indexOf(r.rating) : -1;
  return i < 0 ? CLOSENESS.length : i;
};

export function marqueeBoxes(races: Race[] | undefined, offices: Office[], limit = 8): MarqueeBox[] {
  const statewide = (races ?? []).filter((r) => PAINTABLE.includes(r.office) && !r.district);
  if (statewide.length) {
    return [...statewide]
      .sort(
        (a, b) =>
          rank(a) - rank(b) ||
          (OFFICE_ORDER[a.office] ?? 9) - (OFFICE_ORDER[b.office] ?? 9) ||
          a.state.localeCompare(b.state),
      )
      .slice(0, limit)
      .map((r) => ({ id: r.id, pickKey: raceKey(r), office: r.office, state: r.state }));
  }
  if (offices.includes('president')) {
    return BATTLEGROUND_STATES.slice(0, limit).map((state) => ({
      id: `P-${state}`,
      pickKey: null,
      office: 'president' as Office,
      state,
    }));
  }
  return offices
    .filter((o) => PAINTABLE.includes(o))
    .map((o) => ({ id: o, pickKey: null, office: o, state: null }));
}

/** How many of the boxes carry a call in the painted map. */
export function calledCount(boxes: MarqueeBox[], picks: Picks): number {
  return boxes.filter((b) => b.pickKey && picks[b.pickKey]).length;
}

export const officeLabel = (o: Office): string => OFFICE_NAME[o];
