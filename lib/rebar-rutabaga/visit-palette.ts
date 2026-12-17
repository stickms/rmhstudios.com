/**
 * The Visit page's palette (the maximalist redesign, "Visit"): the spec's sea green, coral, sunflower, navy and fuchsia,
 * and, for the second pass, tangerine, cobalt, lime, lilac, oxblood and mint clashing with them, over an ink and a
 * paper. `rr-visit.css` writes the same hexes as custom properties on `.rp-p-visit`. Text never sits on a picture: it
 * sits on a paper scan toned into one of these (the `PAPERS` range is the darkest and lightest tone of each scan, from
 * `public/rebar-rutabaga/collage/visit/images.recipes.json`) or on a flat field. `__tests__/visit.max.test.tsx` holds
 * every pair below to 4.5:1, against both ends of a paper's range.
 */
export const V = {
  sea: '#0f9d83',
  coral: '#ff6b57',
  sun: '#ffc61a',
  navy: '#14205a',
  fuchsia: '#e3167f',
  /** Fuchsia deep enough to carry paper-coloured text. */
  fuchsiaDeep: '#b8005f',
  tangerine: '#ff8a00',
  cobalt: '#2747e0',
  lime: '#b8e62e',
  lilac: '#c59bff',
  oxblood: '#6d0f2a',
  mint: '#a8f0d8',
  ink: '#0a0f2e',
  paper: '#fff3d6',
} as const;

/** Each paper scan behind text: [darkest tone, lightest tone] of its duotone. */
export const PAPERS = {
  cream: ['#dcc38e', '#fff8e8'],
  news: ['#d9cbb0', '#fffaf0'],
  pink: ['#ffb3d2', '#fff0f6'],
  mint: ['#9fe8cf', '#effff8'],
  sun: ['#ffc21a', '#ffe98f'],
  navy: ['#091238', '#24398a'],
} as const;

/** [text, field]: every text colour on every field it is set on. */
export const VISIT_PAIRS: readonly (readonly [string, string])[] = [
  // ink on the light fields and on both ends of every light paper
  [V.ink, V.sea],
  [V.ink, V.coral],
  [V.ink, V.sun],
  [V.ink, V.tangerine],
  [V.ink, V.lime],
  [V.ink, V.lilac],
  [V.ink, V.mint],
  [V.ink, V.paper],
  ...(['cream', 'news', 'pink', 'mint', 'sun'] as const).flatMap((k) => PAPERS[k].map((tone) => [V.ink, tone] as const)),
  // navy on the light papers (the outlined numerals and the sign's lettering)
  ...(['cream', 'news', 'mint', 'sun'] as const).flatMap((k) => PAPERS[k].map((tone) => [V.navy, tone] as const)),
  [V.navy, V.sun],
  [V.navy, V.coral],
  [V.navy, V.lime],
  // oxblood stamps on the light papers
  [V.oxblood, PAPERS.cream[0]],
  [V.oxblood, PAPERS.news[0]],
  [V.oxblood, V.paper],
  [V.oxblood, V.sun],
  // light text on the dark fields and both ends of the navy paper
  [V.paper, V.navy],
  [V.sun, V.navy],
  [V.paper, PAPERS.navy[0]],
  [V.paper, PAPERS.navy[1]],
  [V.sun, PAPERS.navy[0]],
  [V.sun, PAPERS.navy[1]],
  [V.mint, PAPERS.navy[1]],
  [V.paper, V.oxblood],
  [V.sun, V.oxblood],
  [V.paper, V.cobalt],
  [V.paper, V.fuchsiaDeep],
  [V.paper, V.ink],
  [V.sun, V.ink],
  [V.lime, V.ink],
  [V.coral, V.ink],
  [V.mint, V.ink],
  // the picture-filled address: the fill's lightest tone (#24308f) on the sunflower field
  ['#24308f', V.sun],
];
