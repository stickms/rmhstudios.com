/**
 * The degree bezel round the docked globe (Orbit): fine ticks every 5 degrees, longer every 30, longest at the four
 * quarters, and no numbers (nothing under 12px is text on this site). It is a picture: `aria-hidden`, no pointer.
 * lib/globe/view.ts turns it a few degrees with a fine pointer's x through `--bezel-turn`; under Still it stays put.
 * Drawn once on the server as two paths, so it costs no script and about 1.5 kB of markup.
 */

const n1 = (v: number) => v.toFixed(1);

function ticks(filter: (deg: number) => boolean, inner: (deg: number) => number, outer: number): string {
  let d = '';
  for (let deg = 0; deg < 360; deg += 5) {
    if (!filter(deg)) continue;
    const a = (deg * Math.PI) / 180;
    const s = Math.sin(a);
    const c = -Math.cos(a);
    const r0 = inner(deg);
    d += `M${n1(s * r0)} ${n1(c * r0)}L${n1(s * outer)} ${n1(c * outer)}`;
  }
  return d;
}

const MINOR = ticks((deg) => deg % 30 !== 0, () => 88, 95);
const MAJOR = ticks((deg) => deg % 30 === 0, (deg) => (deg % 90 === 0 ? 78 : 83), 98);

export function GlobeBezel({ bezelRef }: { bezelRef?: (el: SVGSVGElement | null) => void }) {
  return (
    <svg ref={bezelRef} className="globe-nav__bezel" viewBox="-100 -100 200 200" aria-hidden focusable="false">
      <path className="globe-nav__bezel-minor" d={MINOR} />
      <path className="globe-nav__bezel-major" d={MAJOR} />
    </svg>
  );
}
