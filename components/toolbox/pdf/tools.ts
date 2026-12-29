import type { InkItem } from '@/lib/toolbox/pdf/edits';

/** What a press on a page does. */
export type Tool = 'edit' | 'text' | 'draw' | 'erase';
export type Drawing = Pick<InkItem, 'shape' | 'color' | 'width'>;

/** What each kind of line starts as. */
export const PENS: Readonly<Record<InkItem['shape'], Drawing>> = {
  pen: { shape: 'pen', color: '#1a3fae', width: 2 },
  marker: { shape: 'marker', color: '#ffe14d', width: 14 },
  line: { shape: 'line', color: '#c62828', width: 2 },
  box: { shape: 'box', color: '#c62828', width: 2 },
};
export const THINNEST = 0.5;
export const THICKEST = 30;
