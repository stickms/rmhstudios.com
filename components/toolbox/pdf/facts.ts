/** What the editor knows of the files that are open, without the code that reads them. */
import type { EditedPage, FieldValue } from '@/lib/toolbox/pdf/edits';
import type { Point, Rect } from '@/lib/toolbox/pdf/geometry';
import type { Frame, TextLine } from '@/lib/toolbox/pdf/lines';
import type { Turn } from '@/lib/toolbox/pdf/place';

export type OpenFailure =
  | 'connection'
  | 'unreadable'
  /** It opens with a password only. */
  | 'password'
  /** It opens, and its owner's password is needed to change it. */
  | 'owner'
  | 'wrong';

export class OpenError extends Error {
  constructor(readonly reason: OpenFailure) {
    super(reason);
  }
}

export interface FormField {
  id: string;
  name: string;
  kind: 'text' | 'area' | 'check' | 'radio' | 'choice';
  rect: Rect;
  value: FieldValue;
  /** What a radio button stands for. */
  option: string;
  options: readonly { value: string; label: string }[];
  maxLength: number | undefined;
}

export interface PageFacts {
  frame: Frame;
  lines: readonly TextLine[];
  /** One picture fills it, and it has no text to be seen. */
  scan: boolean;
  /** Its pictures take up enough of it to have words worth reading. */
  pictures: boolean;
  fields: readonly FormField[];
}

/** A page's size in its file's own points, and the turn the file gives it. */
export interface PageSize {
  width: number;
  height: number;
  turn: Turn;
}

export const readKey = (page: Pick<EditedPage, 'source' | 'index'>): string => `${page.source}:${page.index}`;

/** The box around a line of the page's own text. */
export function cornersOfLine(l: TextLine): Point[] {
  const [cos, sin] = [Math.cos(l.angle), Math.sin(l.angle)];
  const at = (x: number, y: number): Point => ({ x: l.x + x * cos - y * sin, y: l.y + x * sin + y * cos });
  const from = l.rtl ? -l.width : 0;
  return [at(from, -0.85 * l.size), at(from + l.width, -0.85 * l.size), at(from + l.width, 0.25 * l.size), at(from, 0.25 * l.size)];
}

