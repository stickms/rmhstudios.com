/**
 * The reservations page's palette (the maximalist redesign, "Reservations"): a carnival ledger in scarlet, royal
 * purple, gold, emerald and candy pink, with five more that clash with them after the owner's second pass (tangerine,
 * cyan, lime, cobalt, oxblood), a deep emerald, a violet-black ink and a cream. `rr-reservations.css` writes the same
 * hexes as custom properties on `.rp-p-res`; every pair below is a text colour on the flat field (or the darkest
 * point of the toned paper scan) it sits on, and `__tests__/reservations.max.test.tsx` holds each to 4.5:1.
 */
export const RV = {
  scarlet: '#ff1f45',
  purple: '#2c0a8c',
  gold: '#ffc21a',
  emerald: '#13b86b',
  candy: '#ff8fcf',
  tang: '#ff7a1a',
  cyan: '#22c8ee',
  lime: '#b8f23f',
  cobalt: '#1838d6',
  oxblood: '#6d0f2a',
  deepem: '#064d31',
  ink: '#16051c',
  cream: '#fff4dc',
  /** The darkest tone of the paper scans (`paper-*` in the collage folder): text is measured against it. */
  paperCream: '#eedcc2',
  paperCandy: '#ffcce6',
  paperGold: '#ffe190',
  paperMint: '#c8f2d9',
} as const;

/** [text, field] */
export const RESERVATIONS_PAIRS: readonly (readonly [string, string])[] = [
  [RV.ink, RV.scarlet],
  [RV.ink, RV.gold],
  [RV.ink, RV.emerald],
  [RV.ink, RV.candy],
  [RV.ink, RV.cream],
  [RV.ink, RV.tang],
  [RV.ink, RV.cyan],
  [RV.ink, RV.lime],
  [RV.cream, RV.purple],
  [RV.cream, RV.cobalt],
  [RV.cream, RV.oxblood],
  [RV.cream, RV.deepem],
  [RV.gold, RV.purple],
  [RV.gold, RV.oxblood],
  [RV.candy, RV.purple],
  [RV.lime, RV.purple],
  [RV.cream, RV.ink],
  [RV.gold, RV.ink],
  [RV.purple, RV.cream],
  [RV.purple, RV.gold],
  [RV.oxblood, RV.gold],
  [RV.ink, RV.paperCream],
  [RV.ink, RV.paperCandy],
  [RV.ink, RV.paperGold],
  [RV.ink, RV.paperMint],
  [RV.purple, RV.paperCream],
  [RV.oxblood, RV.paperCandy],
  [RV.deepem, RV.paperMint],
  // names on the night tickets, stamps on gold paper, the rules' title on the deep emerald
  [RV.purple, RV.paperCandy],
  [RV.purple, RV.paperGold],
  [RV.purple, RV.paperMint],
  [RV.oxblood, RV.paperGold],
  [RV.oxblood, RV.paperCream],
  [RV.gold, RV.deepem],
];
