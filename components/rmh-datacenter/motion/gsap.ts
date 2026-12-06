/**
 * GSAP + ScrollTrigger, registered once for RMH Datacenter. Import from here, never from 'gsap' directly. Only call
 * into it from effects: SSR renders every page statically and readable, and the motion is added on top.
 */
import { gsap } from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';

if (typeof window !== 'undefined') {
  gsap.registerPlugin(ScrollTrigger);
}

export { gsap, ScrollTrigger };
