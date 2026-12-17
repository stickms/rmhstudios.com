/**
 * The kitchen page's palette (the maximalist redesign, "Kitchen"): tomato red, teal, lemon, ultramarine and plum,
 * fighting, with a plum-black ink, a cream and a shrimp pink. `rr-kitchen.css` writes the same hexes as custom
 * properties on `.rp-p-kitchen`; every pair below is a text colour on the flat field it sits on, and
 * `__tests__/kitchen.max.test.tsx` holds each to 4.5:1.
 */
export const K = {
  tomato: '#f04a2c',
  teal: '#10a197',
  lemon: '#ffe03a',
  ultra: '#2a2fd0',
  plum: '#5a1350',
  ink: '#1a0718',
  cream: '#fff5d6',
  shrimp: '#ffb3c7',
} as const;

/** [text, field] */
export const KITCHEN_PAIRS: readonly (readonly [string, string])[] = [
  [K.ink, K.tomato],
  [K.ink, K.teal],
  [K.ink, K.lemon],
  [K.ink, K.cream],
  [K.ink, K.shrimp],
  [K.cream, K.ultra],
  [K.cream, K.plum],
  [K.lemon, K.ultra],
  [K.lemon, K.plum],
  [K.cream, K.ink],
  [K.lemon, K.ink],
  [K.plum, K.lemon],
  [K.plum, K.cream],
  [K.ultra, K.cream],
  [K.ultra, K.lemon],
];
