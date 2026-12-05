/**
 * GSAP + ScrollTrigger, registered once. Import from here, never from 'gsap'
 * directly, so registration happens exactly once. Only call into it from
 * effects: SSR must render every page statically and readable.
 */
import { gsap } from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';

if (typeof window !== 'undefined') {
  gsap.registerPlugin(ScrollTrigger);
}

export { gsap, ScrollTrigger };
