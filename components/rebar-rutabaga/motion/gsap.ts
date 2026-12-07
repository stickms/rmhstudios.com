/**
 * GSAP + ScrollTrigger for the banquet site, registered once. Import from here,
 * never from 'gsap' directly. Only call into it from effects: server HTML must
 * render every page whole, lit and readable.
 */
import { gsap } from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';

if (typeof window !== 'undefined') {
  gsap.registerPlugin(ScrollTrigger);
}

export { gsap, ScrollTrigger };
