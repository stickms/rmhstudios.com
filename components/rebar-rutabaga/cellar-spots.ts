/**
 * Where the cellar's second-pass pictures and shapes sit (cellar-decor.tsx draws them): per cent of their section,
 * wide screens first, phones in the `m` values. Grounds are the big toned sheets under the strata, laid as a collage
 * of pieces (each a different size, overhang and tilt, overlapping the next), never a column of equal full-width
 * strips; `mid` pictures sit under the text fields, in the gaps; `fore` pictures overlap the fields' edges and never a word. Neighbours never
 * repeat a shape.
 */
import type { MarkSpot, Spot } from './cellar-decor';

type Ground = Spot & { h: number; hm?: number };

export const HERO = {
  grounds: [
    { n: 'bg-arch', x: -6, y: -2, w: 96, h: 58, r: -2.4, xm: -18, ym: -1, wm: 150, hm: 46 },
    { n: 'bg-market', x: 30, y: 40, w: 78, h: 62, r: 3.1, xm: -8, ym: 40, wm: 128, hm: 34 },
    { n: 'bg-pier', x: -10, y: 64, w: 54, h: 40, r: -4.2, xm: -26, ym: 68, wm: 140, hm: 36 },
  ] satisfies Ground[],
  mid: [
    { n: 'insects', x: 60, y: 6, w: 22, xm: 50, ym: 3, wm: 46, mo: 'crawl', d: 1 },
    { n: 'grapevines', x: 1, y: 62, w: 9, xm: 82, ym: 50, wm: 16, mo: 'sway' },
    { n: 'treeroot', x: 89, y: 58, w: 10, xm: 78, ym: 66, wm: 22, mo: 'drift', d: 2 },
    { n: 'kantharos', x: 70, y: 84, w: 11, xm: 60, ym: 88, wm: 26, mo: 'pulse', d: 3 },
    { n: 'snuff', x: 46, y: 88, w: 7, xm: 6, ym: 90, wm: 18, mo: 'drift' },
  ] satisfies Spot[],
  fore: [
    { n: 'amphora2', x: 52, y: 33, w: 8, xm: 80, ym: 18, wm: 18, mo: 'sway', r: 6 },
    { n: 'scarab', x: 1, y: 47, w: 6, xm: 2, ym: 40, wm: 14, mo: 'crawl', r: -14 },
    { n: 'cabbage', x: 91, y: 28, w: 8, xm: 84, ym: 58, wm: 16, mo: 'pulse', tape: true },
  ] satisfies Spot[],
  marks: [
    { k: 'star', x: 30, y: 2, w: 8, c: 'yellow', r: 8 },
    { k: 'splat', x: 86, y: 1, w: 10, c: 'pink' },
    { k: 'bolt', x: 57, y: 52, w: 5, c: 'cobalt', r: -10 },
    { k: 'ribbon', x: 4, y: 93, w: 40, c: 'tomato', r: -3 },
    { k: 'scribble', x: 74, y: 49, w: 14, c: 'umber' },
    { k: 'confetti', x: 18, y: 58, w: 22, c: 'violet' },
    { k: 'arrow', x: 40, y: 76, w: 12, c: 'cream', r: 160, wide: true },
  ] satisfies MarkSpot[],
};

export const RACKS = {
  grounds: [
    { n: 'bg-racks', x: -8, y: -1, w: 112, h: 44, r: 2.6, xm: 0, ym: 0, wm: 170, hm: 35 },
    { n: 'bg-pier', x: 16, y: 31, w: 94, h: 72, r: -3.4, xm: 0, ym: 34, wm: 170, hm: 34 },
    { n: 'bg-well', x: -12, y: 52, w: 82, h: 52, r: 4.1, xm: -8, ym: 65, wm: 170, hm: 36 },
  ] satisfies Ground[],
  mid: [
    { n: 'joseon', x: 88, y: 13, w: 9, xm: 76, ym: 12, wm: 20, mo: 'drift', d: 2 },
    { n: 'romanbottle', x: 1, y: 22, w: 10, xm: 2, ym: 24, wm: 20, mo: 'sway' },
    { n: 'glassbottle', x: 89, y: 33, w: 9, xm: 80, ym: 34, wm: 18, mo: 'pulse', d: 1 },
    { n: 'mercury', x: 2, y: 42, w: 6, xm: 4, ym: 45, wm: 12, mo: 'sway' },
    { n: 'pharmacy', x: 88, y: 52, w: 10, xm: 78, ym: 55, wm: 20, mo: 'drift', d: 3 },
    { n: 'cooler', x: 0, y: 61, w: 12, xm: 2, ym: 64, wm: 24, mo: 'pulse' },
    { n: 'bizen', x: 86, y: 69, w: 13, xm: 72, ym: 73, wm: 28, mo: 'drift', d: 2 },
    { n: 'achira', x: 1, y: 79, w: 11, xm: 4, ym: 82, wm: 22, mo: 'pulse' },
    { n: 'corkscrew', x: 58, y: 95.5, w: 22, xm: 40, ym: 97, wm: 50, mo: 'swim', r: -6 },
  ] satisfies Spot[],
  fore: [
    { n: 'ladybird', x: 91, y: 89, w: 7, xm: 84, ym: 92, wm: 14, mo: 'crawl', r: 20 },
    { n: 'amphora', x: 2, y: 92, w: 8, xm: 4, ym: 94, wm: 14, mo: 'sway', r: -8 },
  ] satisfies Spot[],
  marks: [
    { k: 'star', x: 84, y: 2, w: 10, c: 'yellow', r: -6 },
    { k: 'splat', x: 1, y: 30, w: 10, c: 'tomato' },
    { k: 'bolt', x: 93, y: 44, w: 5, c: 'acid', r: 12 },
    { k: 'confetti', x: 38, y: 49, w: 26, c: 'pink' },
    { k: 'scribble', x: 0, y: 70, w: 13, c: 'cream' },
    { k: 'arrow', x: 82, y: 81, w: 12, c: 'cobalt', r: 200 },
    { k: 'ribbon', x: 14, y: 97, w: 38, c: 'orange', r: 2 },
  ] satisfies MarkSpot[],
};

export const WATER = {
  grounds: [
    { n: 'bg-sea', x: -4, y: -1, w: 110, h: 64, r: -2.2, xm: -26, ym: -1, wm: 160, hm: 62 },
    { n: 'bg-harbor', x: 46, y: 34, w: 62, h: 68, r: 3.6, xm: 4, ym: 46, wm: 120, hm: 56 },
    { n: 'bg-wheel', x: -9, y: 54, w: 60, h: 48, r: -4.4, xm: -34, ym: 64, wm: 112, hm: 38 },
  ] satisfies Ground[],
  mid: [
    { n: 'octopus', x: 38, y: 68, w: 18, xm: 46, ym: 74, wm: 46, mo: 'swim', d: 2 },
    { n: 'fishplate', x: 78, y: 3, w: 15, xm: 66, ym: 2, wm: 32, mo: 'spin', d: 1 },
    { n: 'shell', x: 2, y: 87, w: 18, xm: 2, ym: 90, wm: 42, mo: 'drift' },
    { n: 'lingzhi', x: 50, y: 1, w: 10, xm: 4, ym: 1, wm: 24, mo: 'pulse' },
  ] satisfies Spot[],
  fore: [
    { n: 'rockvase', x: 91, y: 46, w: 7, xm: 86, ym: 40, wm: 13, mo: 'sway', r: 8 },
    { n: 'nautiluscup', x: 60, y: 82, w: 8, xm: 82, ym: 84, wm: 15, mo: 'pulse', r: -6 },
  ] satisfies Spot[],
  marks: [
    { k: 'splat', x: 30, y: 4, w: 10, c: 'cyan' },
    { k: 'bolt', x: 47, y: 40, w: 4, c: 'magenta', r: -8 },
    { k: 'ribbon', x: 0, y: 51, w: 36, c: 'mint', r: -4 },
    { k: 'confetti', x: 68, y: 60, w: 24, c: 'yellow' },
    { k: 'star', x: 88, y: 86, w: 9, c: 'pink', r: 14 },
    { k: 'scribble', x: 22, y: 76, w: 12, c: 'acid', wide: true },
  ] satisfies MarkSpot[],
};

export const DOWN = {
  grounds: [
    { n: 'bg-vault', x: -5, y: -1, w: 108, h: 33, r: 1.9, xm: -4, ym: 0, wm: 170, hm: 31 },
    { n: 'bg-milky', x: -11, y: 26, w: 70, h: 46, r: -3.3, xm: -10, ym: 27, wm: 124, hm: 24 },
    { n: 'bg-well', x: 52, y: 21, w: 56, h: 52, r: 4.4, xm: -12, ym: 45, wm: 130, hm: 28 },
    { n: 'bg-night', x: 28, y: 48, w: 34, h: 18, r: -5.2, xm: 22, ym: 53, wm: 76, hm: 13 },
    { n: 'bg-fire', x: -14, y: 66, w: 122, h: 36, r: -1.8, xm: -6, ym: 69, wm: 172, hm: 32 },
  ] satisfies Ground[],
  mid: [
    { n: 'romanlamp', x: 2, y: 3, w: 10, xm: 60, ym: 1, wm: 26, mo: 'swim' },
    { n: 'hanlamp', x: 46, y: 40, w: 9, xm: 70, ym: 40, wm: 22, mo: 'pulse', d: 2 },
    { n: 'snuff', x: 3, y: 70, w: 7, xm: 4, ym: 72, wm: 16, mo: 'drift' },
    { n: 'nautiluscup', x: 70, y: 92, w: 7, xm: 70, ym: 93, wm: 16, mo: 'pulse', d: 1 },
  ] satisfies Spot[],
  fore: [
    { n: 'glassbottle', x: 93, y: 60, w: 6, xm: 86, ym: 61, wm: 12, mo: 'sway', r: 10 },
    { n: 'mercury', x: 94, y: 80, w: 5, xm: 88, ym: 82, wm: 10, mo: 'sway', r: -12 },
    { n: 'ladybird', x: 30, y: 96, w: 6, xm: 20, ym: 97, wm: 12, mo: 'crawl', r: -24 },
  ] satisfies Spot[],
  marks: [
    { k: 'star', x: 40, y: 1, w: 9, c: 'acid', r: 4 },
    { k: 'scribble', x: 84, y: 4, w: 12, c: 'cyan' },
    { k: 'splat', x: 90, y: 34, w: 10, c: 'magenta' },
    { k: 'confetti', x: 18, y: 49, w: 22, c: 'pink' },
    { k: 'bolt', x: 55, y: 62, w: 5, c: 'cyan', r: 6 },
    { k: 'arrow', x: 44, y: 75, w: 10, c: 'yellow', r: 30, wide: true },
    { k: 'ribbon', x: 4, y: 83, w: 44, c: 'violet', r: -2 },
  ] satisfies MarkSpot[],
};

export const END = {
  grounds: [
    { n: 'bg-galaxy', x: -6, y: -7, w: 64, h: 114, r: -2.1, xm: -24, ym: -1, wm: 150, hm: 54 },
    { n: 'bg-wheel', x: 50, y: -8, w: 56, h: 116, r: 2.8, xm: -12, ym: 46, wm: 136, hm: 56 },
  ] satisfies Ground[],
  mid: [
    { n: 'hanlamp', x: 38, y: 6, w: 10, xm: 62, ym: 2, wm: 28, mo: 'pulse' },
    { n: 'kantharos', x: 60, y: 46, w: 9, xm: 4, ym: 70, wm: 24, mo: 'drift' },
    { n: 'fishlamp', x: 86, y: 6, w: 10, xm: 70, ym: 72, wm: 26, mo: 'swim' },
    { n: 'joseon', x: 4, y: 58, w: 6, xm: 40, ym: 76, wm: 14, mo: 'sway' },
    { n: 'scarab', x: 47, y: 62, w: 6, xm: 86, ym: 40, wm: 12, mo: 'crawl', r: 30 },
    { n: 'cooler', x: 74, y: 70, w: 9, xm: 22, ym: 86, wm: 22, mo: 'pulse' },
    { n: 'romanlamp', x: 24, y: 74, w: 10, xm: 60, ym: 88, wm: 24, mo: 'swim' },
  ] satisfies Spot[],
  marks: [
    { k: 'star', x: 50, y: 30, w: 10, c: 'magenta', r: -10 },
    { k: 'confetti', x: 4, y: 2, w: 24, c: 'acid' },
    { k: 'bolt', x: 75, y: 20, w: 4, c: 'yellow', r: 16 },
    { k: 'ribbon', x: 30, y: 70, w: 40, c: 'cyan', r: -3 },
    { k: 'splat', x: 88, y: 60, w: 10, c: 'orange' },
    { k: 'scribble', x: 8, y: 80, w: 14, c: 'pink' },
  ] satisfies MarkSpot[],
};
