/**
 * Ink text: large type filled with the site's live shader ink. The ONLY way to write ink text:
 * `<Ink as="h1" className="rc-t-mega">…</Ink>`.
 *
 * It renders `as` with classes `rc-shift rc-ink` plus `className`, so the server HTML and every still state (before the
 * field loads, reduced motion, Still, forced colours, print, a view transition, no WebGL) show the CSS gradient. Once
 * the field is running it adds an `aria-hidden` copy canvas as the last child and, after the first copy into it,
 * `data-rc-live` on the element: the text stays real DOM text, knocked out against the field by blend modes
 * (styles/ink.css). Three-free: the field is loaded by the controller (InkProvider), never from here.
 */
import { createElement, useEffect, useRef, useSyncExternalStore } from 'react';
import type { HTMLAttributes, ReactNode } from 'react';
import { armedStore, register, unregister } from './registry';

export interface InkProps extends HTMLAttributes<HTMLElement> {
  as?: 'h1' | 'h2' | 'h3' | 'p' | 'span' | 'time' | 'div';
  /** The ground the text sits on. Default: read from the nearest panel tone. */
  tone?: 'paper' | 'deep';
  /** The end wordmark's richer treatment: its own higher-resolution window, stronger noise, pointer tilt and glow. */
  hero?: boolean;
  /** For `as="time"`. */
  dateTime?: string;
  children?: ReactNode;
}

const serverArmed = () => false;

export function Ink({ as = 'span', tone, hero = false, className = '', children, ...rest }: InkProps) {
  const ref = useRef<HTMLElement | null>(null);
  const armed = useSyncExternalStore(armedStore.subscribe, armedStore.get, serverArmed);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const entry = register(el, { tone, hero });
    return () => unregister(entry);
  }, [tone, hero]);
  return createElement(
    as,
    {
      ...rest,
      ref,
      className: `rc-shift rc-ink ${className}`.trim(),
      'data-rc-tone': tone,
      'data-rc-hero': hero ? '' : undefined,
    },
    children,
    armed ? <canvas className="rc-ink-cv" aria-hidden="true" /> : null,
  );
}
