import { COUNT, ellipses, FAMILY, MOST, PARTS, ribbon, width } from './fibres';
import { viewOf, type Set } from './sets';

/** A set's look at the space as the inside of an SVG of 1600 by 1000, as `web-rs/crates/ui/src/fibres.rs` draws it. */
export function drawing(set: Set): string {
  const parts = ellipses(viewOf(set));
  const groups: Record<'fr' | 'fl' | 'ft', string> = { fr: '', fl: '', ft: '' };
  for (let k = 0; k < COUNT; k++) {
    const [x, y, rx, ry, a, near] = parts.subarray(k * PARTS, (k + 1) * PARTS) as unknown as number[];
    if (!rx) continue;
    const family = k < FAMILY[0] ? 0 : 1;
    const wide = ribbon(family ? k - FAMILY[0] : k);
    const far = (MOST - rx!) / 1200;
    const at = `translate(${x!.toFixed(0)} ${y!.toFixed(0)})rotate(${(((a! * 180) / Math.PI) % 180).toFixed(1)})`;
    groups[wide ? (family ? 'fl' : 'fr') : 'ft'] +=
      `<ellipse rx="${rx!.toFixed(0)}" ry="${ry!.toFixed(0)}" transform="${at}" stroke-width="${width(family, wide, near!).toFixed(1)}"` +
      (far < 0.99 ? ` opacity="${far.toFixed(2)}"/>` : '/>');
  }
  return Object.entries(groups)
    .map(([name, drawn]) => `<g class="${name}">${drawn}</g>`)
    .join('');
}
