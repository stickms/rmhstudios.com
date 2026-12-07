/**
 * GSAP + ScrollTrigger for the RMH Fashion microsite, registered once. Import
 * from here, never from 'gsap' directly. Only call into it from effects: SSR
 * renders every page statically and readable, and the scripts only add motion.
 */
import { gsap } from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';

if (typeof window !== 'undefined') {
  gsap.registerPlugin(ScrollTrigger);
}

export { gsap, ScrollTrigger };
