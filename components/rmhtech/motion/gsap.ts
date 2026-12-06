/**
 * GSAP + ScrollTrigger, registered once for the Adaptive Intelligence microsite.
 * Import from here, never from 'gsap' directly. Only call into it from effects:
 * SSR renders every page statically and readable, and motion is added on top.
 */
import { gsap } from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';

if (typeof window !== 'undefined') {
  gsap.registerPlugin(ScrollTrigger);
}

export { gsap, ScrollTrigger };
