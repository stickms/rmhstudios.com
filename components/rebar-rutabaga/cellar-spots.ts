/**
 * Where the cellar's second-pass pictures and shapes sit (cellar-decor.tsx draws them): per cent of their section,
 * wide screens first, phones in the `m` values. Grounds are the big toned sheets under the strata; `mid` pictures sit
 * under the text fields, in the gaps; `fore` pictures overlap the fields' edges and never a word. Neighbours never
 * repeat a shape.
 */
import type { MarkSpot, Spot } from './cellar-decor';

type Ground = Spot & { h: number; hm?: number };

export const HERO = {
  grounds: [
    { n: 'bg-arch', x: 0, y: 0, w: 100, h: 56, hm: 46 },
    { n: 'bg-market', x: 34, y: 50, w: 66, h: 50, xm: 0, ym: 44, wm: 100, hm: 30 },
    { n: 'bg-pier', x: 0, y: 70, w: 40, h: 30, xm: 0, ym: 72, wm: 100, hm: 28 },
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
    { n: 'bg-racks', x: 0, y: 0, w: 100, h: 35 },
    { n: 'bg-pier', x: 0, y: 34, w: 100, h: 34 },
    { n: 'bg-well', x: 0, y: 67, w: 100, h: 33 },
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
    { n: 'bg-sea', x: 0, y: 0, w: 100, h: 62 },
    { n: 'bg-harbor', x: 54, y: 40, w: 46, h: 60, xm: 30, ym: 50, wm: 70, hm: 50 },
    { n: 'bg-wheel', x: 0, y: 56, w: 48, h: 44, xm: 0, ym: 66, wm: 60, hm: 34 },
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
    { n: 'bg-vault', x: 0, y: 0, w: 100, h: 30 },
    { n: 'bg-milky', x: 0, y: 28, w: 62, h: 42, xm: 0, ym: 28, wm: 100, hm: 22 },
    { n: 'bg-well', x: 58, y: 24, w: 42, h: 48, xm: 0, ym: 46, wm: 100, hm: 26 },
    { n: 'bg-night', x: 30, y: 50, w: 30, h: 14, xm: 30, ym: 54, wm: 70, hm: 12 },
    { n: 'bg-fire', x: 0, y: 68, w: 100, h: 32, ym: 70, hm: 30 },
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
    { n: 'bg-galaxy', x: 0, y: 0, w: 55, h: 100, xm: 0, ym: 0, wm: 100, hm: 50 },
    { n: 'bg-wheel', x: 54, y: 0, w: 46, h: 100, xm: 0, ym: 48, wm: 100, hm: 52 },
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
