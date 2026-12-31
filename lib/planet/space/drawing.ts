import { COUNT, ellipses, FAMILY, MOST, PARTS, ribbon, width } from './fibres';
import type { Set } from './sets';
import views from './views.json';

export const viewOf = (set: Set): number[] => views[set];

/** Where the middle of a set's space stands on the page of 1600 by 1000, for the stylesheet. */
export const middleOf = (set: Set) => ({ '--x': String(views[set][8]), '--y': String(views[set][9]) });

/** How far from its middle a sheet is drawn, in the units of a page of 1600 by 1000 (`DISC` in fibres.rs). */
const DISC = 700;

/** A set's look at the space, in three sheets that turn against each other, as `web-rs/crates/ui/src/fibres.rs` draws it. */
export function drawing(set: Set): string {
  const view = [...viewOf(set)];
  view[8] = view[9] = 0;
  const parts = ellipses(view);
  const groups = { fr: '', fl: '', fa: '', fb: '' };
  for (let k = 0; k < COUNT; k++) {
    const [x, y, rx, ry, a, near] = parts.subarray(k * PARTS, (k + 1) * PARTS) as unknown as number[];
    if (!rx) continue;
    const family = k < FAMILY[0] ? 0 : 1;
    const wide = ribbon(family ? k - FAMILY[0] : k);
    const far = (MOST - rx!) / 1200;
    const at = `translate(${x!.toFixed(0)} ${y!.toFixed(0)})rotate(${(((a! * 180) / Math.PI) % 180).toFixed(1)})`;
    groups[wide ? (family ? 'fl' : 'fr') : family ? 'fb' : 'fa'] +=
      `<ellipse rx="${rx!.toFixed(0)}" ry="${ry!.toFixed(0)}" transform="${at}" stroke-width="${width(family, wide, near!).toFixed(1)}"` +
      (far < 0.99 ? ` opacity="${far.toFixed(2)}"/>` : '/>');
  }
  const { fr, fl, fa, fb } = groups;
  const sheets = [`<g class="fr">${fr}</g><g class="fl">${fl}</g>`, fa, fb].map((drawn, n) => {
    // It melts at its rim, once, as it is painted: nothing the browser puts together again on every frame. What is masked
    // reaches past the sheet on every side, because Chromium leaves a hairline where a mask's own shape ends.
    const rim = `rim-${set}-${n}`;
    const [all, past] = [2 * DISC, DISC + 200];
    return (
      `<i><svg viewBox="-${DISC} -${DISC} ${all} ${all}"><radialGradient id="${rim}-g" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="${DISC}">` +
      `<stop offset=".62" stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient>` +
      `<mask id="${rim}" maskUnits="userSpaceOnUse" x="-${past}" y="-${past}" width="${2 * past}" height="${2 * past}">` +
      `<circle r="${2 * past}" fill="url(#${rim}-g)"/></mask><g mask="url(#${rim})">${drawn}</g></svg></i>`
    );
  });
  return `<div>${sheets.join('')}</div>`;
}
