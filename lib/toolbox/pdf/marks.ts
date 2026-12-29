/**
 * What pdf.js says a page draws, reduced to what the editor needs and in the order it is drawn. pdf.js knows every
 * font's encoding and widths, and the page's own operators (`operators.ts`) say where each piece came from: put side by
 * side, they give each letter's place on the page and its bytes in the file.
 */
export interface GlyphMark {
  /** The text it stands for: one character, or several for a ligature. */
  text: string;
  /** The character that draws it in the font pdf.js gave the browser. */
  drawnBy: string;
  /** Its advance, in ems along the line. */
  advance: number;
  /** Whether word spacing is added after it. */
  space: boolean;
}

export interface TextMark {
  /** pdf.js's name for the font, the same on every page of a document. */
  font: string;
  /** `#rrggbb`, or null for a pattern. */
  fill: string | null;
  /** Letters, and the numbers between them that move the pen. */
  items: readonly (GlyphMark | number)[];
}

export interface PictureMark {
  /** Painted in the fill colour through a one-bit stencil. */
  stencil: boolean;
  /** What pdf.js needs to give its pixels. */
  source: unknown;
}

export interface FontMark {
  vertical: boolean;
  /** Whether the browser can draw with it by its name in CSS. */
  drawable: boolean;
}

export interface PageMarks {
  texts: readonly TextMark[];
  pictures: readonly PictureMark[];
  fonts: Readonly<Record<string, FontMark>>;
}

/** The part of pdf.js's list and names this reads. */
export interface OperatorList {
  fnArray: readonly number[];
  argsArray: readonly unknown[];
}
export type OperatorCodes = Readonly<Record<string, number>>;

/** A font as pdf.js hands it over. */
export interface LoadedFont {
  vertical?: boolean;
  isType3Font?: boolean;
  missingFile?: boolean;
  fontMatrix?: readonly number[] | null;
}

interface PdfjsGlyph {
  unicode?: string;
  fontChar?: string;
  width?: number | null;
  vmetric?: readonly number[] | null;
  isSpace?: boolean;
}

export function readMarks(list: OperatorList, codes: OperatorCodes, fontOf: (name: string) => LoadedFont | null): PageMarks {
  const nameOf = new Map(Object.entries(codes).map(([name, code]) => [code, name]));
  const texts: TextMark[] = [];
  const pictures: PictureMark[] = [];
  const fonts: Record<string, FontMark> = {};
  const scales = new Map<string, number>();
  let state: { font: string; fill: string | null } = { font: '', fill: '#000000' };
  const stack: (typeof state)[] = [];

  for (const [i, code] of list.fnArray.entries()) {
    const args = (list.argsArray[i] ?? []) as unknown[];
    switch (nameOf.get(code)) {
      case 'save':
      case 'paintFormXObjectBegin':
        stack.push(state);
        break;
      case 'restore':
      case 'paintFormXObjectEnd':
        state = stack.pop() ?? state;
        break;
      case 'setFillRGBColor':
        state = { ...state, fill: typeof args[0] === 'string' ? args[0] : '#000000' };
        break;
      case 'setFillColorN':
        state = { ...state, fill: null };
        break;
      case 'setGState':
        for (const [key, value] of (args[0] ?? []) as [string, unknown][]) if (key === 'Font') state = { ...state, font: String((value as unknown[])[0]) };
        break;
      case 'setFont':
        state = { ...state, font: String(args[0]) };
        break;
      case 'showText': {
        const { font } = state;
        if (!fonts[font]) {
          const loaded = fontOf(font);
          fonts[font] = { vertical: Boolean(loaded?.vertical), drawable: Boolean(loaded) && !loaded?.isType3Font && !loaded?.missingFile };
          scales.set(font, (loaded?.isType3Font && loaded.fontMatrix?.[0]) || 0.001);
        }
        const { vertical } = fonts[font];
        const scale = scales.get(font)!;
        const items = ((args[0] ?? []) as (PdfjsGlyph | number | null)[])
          .filter((g) => g !== null)
          .map((g): GlyphMark | number =>
            typeof g === 'number' ? g : { text: g.unicode ?? '', drawnBy: g.fontChar ?? '', advance: ((vertical ? g.vmetric?.[0] : g.width) || 0) * scale, space: Boolean(g.isSpace) },
          );
        texts.push({ ...state, items });
        break;
      }
      case 'paintImageXObject':
      case 'paintInlineImageXObject':
        pictures.push({ stencil: false, source: args[0] });
        break;
      case 'paintImageMaskXObject':
      case 'paintSolidColorImageMask':
        pictures.push({ stencil: true, source: args[0] });
        break;
      default:
    }
  }
  return { texts, pictures, fonts };
}
