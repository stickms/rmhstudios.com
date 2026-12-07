/**
 * GSAP + ScrollTrigger for the Royal Mews, registered once. Import from here,
 * never from 'gsap' directly. Only call into it from effects: server HTML must
 * render every page complete and readable with no script at all.
 */
import { gsap } from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';

if (typeof window !== 'undefined') {
  gsap.registerPlugin(ScrollTrigger);
}

export { gsap, ScrollTrigger };
