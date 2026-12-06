import { useGsapScope } from './useGsapScope';
import { hasFinePointer } from './prefers';
import { glyphOffset, wordmarkLayout } from './wordmark-math';

const W = 1000;
const H = 150;
// A fixed Latin logotype (the ADVANCE table is Latin-only), so it is not translated.
const NAME = 'RMH PMC';

/**
 * Oversized engraved wordmark for the footer. Decorative (aria-hidden): the
 * brand name is already in the page. Each glyph is its own <text>, clipped by the
 * SVG's bottom edge, rising as the footer scrolls in (scrubbed). On a fine
 * pointer, crossing a glyph fills it with sodium for 600ms. Complete in server HTML.
 */
export function Wordmark() {
  const glyphs = wordmarkLayout(NAME, W);
  const ref = useGsapScope<SVGSVGElement>(({ gsap, reduced }) => {
    const svg = ref.current;
    if (!svg || reduced) return;
    const nodes = Array.from(svg.querySelectorAll<SVGTextElement>('.wordmark-glyph'));
    if (!nodes.length) return;
    const rtl = document.documentElement.dir === 'rtl' || getComputedStyle(svg).direction === 'rtl';
    const tl = gsap.timeline({ scrollTrigger: { trigger: svg, start: 'top bottom', end: 'bottom bottom', scrub: 0.6 } });
    nodes.forEach((node, i) => {
      tl.from(node, { yPercent: 100, duration: 1, ease: 'none' }, glyphOffset(i, nodes.length, rtl));
    });
    if (!hasFinePointer()) return;
    const timers = new Map<Element, number>();
    const enter = (e: Event) => {
      const node = e.currentTarget as SVGTextElement;
      node.classList.add('is-lit');
      window.clearTimeout(timers.get(node));
      timers.set(node, window.setTimeout(() => node.classList.remove('is-lit'), 600));
    };
    nodes.forEach((n) => n.addEventListener('pointerenter', enter));
    svg.classList.add('is-live');
    return () => {
      nodes.forEach((n) => n.removeEventListener('pointerenter', enter));
      timers.forEach((id) => window.clearTimeout(id));
      svg.classList.remove('is-live');
      nodes.forEach((n) => n.classList.remove('is-lit'));
    };
  });
  return (
    <svg ref={ref} className="wordmark" viewBox={`0 0 ${W} ${H}`} aria-hidden="true" focusable="false" preserveAspectRatio="xMidYMax meet">
      {glyphs.map((g) => (
        <text key={g.index} className="wordmark-glyph" x={g.x} y={H - 2} textLength={g.width} lengthAdjust="spacingAndGlyphs">
          {g.char}
        </text>
      ))}
    </svg>
  );
}
