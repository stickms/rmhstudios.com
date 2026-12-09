/**
 * Caps: a label the calculator sets in capitals (`rmhcalc-t-label`: RAD, REASONING, HISTORY, NOT SAVED), read in its
 * own case.
 *
 * The capitals are CSS (`text-transform`), so a translation keeps its own case, but Chrome exposes the transformed
 * text to assistive technology and some screen readers spell a word in capitals letter by letter. So the painted
 * words are `aria-hidden` and a visually hidden twin (`.rmhcalc-sr`, `text-transform: none`) carries the same words
 * for a reader. A heading, a region named by it, a caption and a row's name all read "Reasoning", not "REASONING".
 * The twin holds the same text as the painted words, so a voice-control user can say what they see.
 */
import type { ReactNode } from 'react';

export function Caps({ children }: { children: ReactNode }) {
  return (
    <>
      <span aria-hidden="true">{children}</span>
      <span className="rmhcalc-sr">{children}</span>
    </>
  );
}
