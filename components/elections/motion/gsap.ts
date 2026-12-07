/**
 * GSAP + ScrollTrigger for RMH Elections, registered once. Import from here,
 * never from 'gsap' directly. Only call into it from effects: the server renders
 * every page complete and readable, and motion is added on top.
 */
import { gsap } from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';

if (typeof window !== 'undefined') {
  gsap.registerPlugin(ScrollTrigger);
}

export { gsap, ScrollTrigger };
