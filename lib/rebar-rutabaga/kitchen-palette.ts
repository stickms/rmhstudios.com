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
  // the second pass's clashing six (owner, 2026-12-17: "even more colors")
  pink: '#ff5aa8',
  mint: '#7af0c8',
  tangerine: '#ff8c1a',
  violet: '#8a3ffc',
  chartreuse: '#c8f03c',
  sky: '#5ec8ff',
} as const;

/**
 * The darkest tone of each paper scan behind the text (the shade end of its duotone in images.recipes.json): text is
 * measured against the busiest part of the paper, which is its darkest for dark ink and its lightest for light ink.
 */
export const PAPER = {
  ledger: '#dcc9a0',
  lemon: '#efc92c',
  shrimp: '#f39bb4',
  tomato: '#f2553a',
  teal: '#12a59a',
  pink: '#ff5aa8',
  mint: '#6eeac0',
  tangerine: '#ff8c1a',
  chartreuse: '#c2ea34',
  sky: '#56c2f8',
  // light ink on the dark papers: measured on their lightest tone
  plumLight: '#6a2061',
  ultraLight: '#3a40e0',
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
  [K.ink, K.pink],
  [K.ink, K.mint],
  [K.ink, K.tangerine],
  [K.ink, K.chartreuse],
  [K.ink, K.sky],
  [K.cream, K.violet],
  [K.ink, PAPER.ledger],
  [K.ink, PAPER.lemon],
  [K.ink, PAPER.shrimp],
  [K.ink, PAPER.tomato],
  [K.ink, PAPER.teal],
  [K.ink, PAPER.pink],
  [K.ink, PAPER.mint],
  [K.ink, PAPER.tangerine],
  [K.ink, PAPER.chartreuse],
  [K.ink, PAPER.sky],
  [K.cream, PAPER.plumLight],
  [K.lemon, PAPER.plumLight],
  [K.cream, PAPER.ultraLight],
  [K.lemon, PAPER.ultraLight],
  // the ransom title's words on the lemon scan, the path-set kicker on the ledger, the LED label on the plum scan
  [K.plum, PAPER.lemon],
  [K.ultra, PAPER.lemon],
  [K.ultra, PAPER.ledger],
  [K.shrimp, PAPER.plumLight],
];
