/**
 * The tools a visitor pinned to the top of the Toolbox hub (owner, 2026-12-18: "allow users to pin tools they use a lot
 * at the top"). Saved to the account with the rest of the layout (owner, 2026-12-18: "toolbox pins … should be saved to
 * the db per profile (or locally if not signed in)"), with this device's copy under `TOOLBOX_PINS_KEY`; the hook that
 * reads and writes them is `components/toolbox/use-pinned-tools.ts`. Client-safe and pure, so the toolbox suite tests it.
 */
import { LAYOUT_TOOLPINS_KEY } from '@/lib/home-widgets';
import { TOOLS } from './catalog';

export const TOOLBOX_PINS_KEY = LAYOUT_TOOLPINS_KEY;

const KNOWN = new Set(TOOLS.map((tool) => tool.slug));

/** Tools folded into another: a pin on the old one carries over to the tool that does its job now. */
const MERGED: Readonly<Record<string, string>> = {
  // The image compressor and resizer became part of the file compressor (2026-12-18).
  image: 'compress',
};

/** A stored value as a list of known slugs, in pin order, without repeats. Anything else reads as no pins. */
export function parseToolPins(raw: unknown): string[] {
  if (!Array.isArray(raw)) return [];
  const out: string[] = [];
  for (const stored of raw) {
    const value = typeof stored === 'string' ? (MERGED[stored] ?? stored) : stored;
    if (typeof value === 'string' && KNOWN.has(value) && !out.includes(value)) out.push(value);
  }
  return out;
}

/** `pins` with `slug` added at the end, or taken out if it was there. */
export function toggleToolPin(pins: readonly string[], slug: string): string[] {
  if (pins.includes(slug)) return pins.filter((pin) => pin !== slug);
  return KNOWN.has(slug) ? [...pins, slug] : [...pins];
}
