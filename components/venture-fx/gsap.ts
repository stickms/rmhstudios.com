/**
 * GSAP + ScrollTrigger for the venture effects kit, registered once. Kit components import from here, never from
 * 'gsap' directly. Registration is idempotent, so a site that registers ScrollTrigger itself is fine. Only call into
 * it from effects: server HTML must be static and readable.
 */
import { gsap } from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';

if (typeof window !== 'undefined') {
  gsap.registerPlugin(ScrollTrigger);
}

export { gsap, ScrollTrigger };
