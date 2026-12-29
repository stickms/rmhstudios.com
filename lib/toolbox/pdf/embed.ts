/** Puts the editor's fonts into a file, each with only the letters its text used. */
import { PDFName, PDFString, type PDFContext, type PDFRef } from '@cantoo/pdf-lib';
import { emptyFont, type TrueType } from './ttf';

const code = (n: number) => n.toString(16).padStart(4, '0').toUpperCase();
const utf16 = (text: string) => Array.from({ length: text.length }, (_, i) => code(text.charCodeAt(i))).join('');

/** What a reader copies and searches: the text each code stands for. */
function readings(context: PDFContext, texts: readonly (readonly [number, string])[]): PDFRef {
  const blocks: string[] = [];
  for (let i = 0; i < texts.length; i += 100) {
    const some = texts.slice(i, i + 100);
    blocks.push(`${some.length} beginbfchar\n${some.map(([n, text]) => `<${code(n)}> <${utf16(text)}>`).join('\n')}\nendbfchar`);
  }
  return context.register(
    context.flateStream(`/CIDInit /ProcSet findresource begin
12 dict begin
begincmap
/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def
/CMapName /Adobe-Identity-UCS def
/CMapType 2 def
1 begincodespacerange
<0000> <FFFF>
endcodespacerange
${blocks.join('\n')}
endcmap
CMapName currentdict /CMap defineresource pop
end
end`),
  );
}

interface Description {
  name: string;
  file: Uint8Array<ArrayBuffer>;
  widths: readonly (readonly [number, number])[];
  texts: readonly (readonly [number, string])[];
  ascent: number;
  descent: number;
  flags: number;
}

function write(context: PDFContext, ref: PDFRef, d: Description): void {
  const file = context.flateStream(d.file, { Length1: d.file.length });
  const descriptor = context.register(
    context.obj({
      Type: 'FontDescriptor', FontName: d.name, Flags: d.flags, FontBBox: [-500, d.descent, 1500, d.ascent], ItalicAngle: d.flags & 64 ? -12 : 0,
      Ascent: d.ascent, Descent: d.descent, CapHeight: Math.round(d.ascent * 0.8), StemV: 80, FontFile2: context.register(file),
    }),
  );
  const inner = context.obj({
    Type: 'Font', Subtype: 'CIDFontType2', BaseFont: d.name, CIDToGIDMap: 'Identity', DW: 500, FontDescriptor: descriptor,
    W: d.widths.flatMap(([n, width]) => [n, [Math.round(width)]]),
  });
  inner.set(PDFName.of('CIDSystemInfo'), context.obj({ Registry: PDFString.of('Adobe'), Ordering: PDFString.of('Identity'), Supplement: 0 }));
  context.assign(ref, context.obj({ Type: 'Font', Subtype: 'Type0', BaseFont: d.name, Encoding: 'Identity-H', DescendantFonts: [context.register(inner)], ToUnicode: readings(context, d.texts) }));
}

/** Six letters that mark a font as a part of one. A file edited twice must not have two parts of the same name. */
const tag = () => String.fromCharCode(...crypto.getRandomValues(new Uint8Array(6)).map((n) => 65 + (n % 26)));

export class EmbeddedFont {
  readonly ref: PDFRef;
  private readonly used = new Map<number, string>();

  constructor(
    private readonly context: PDFContext,
    readonly font: TrueType,
    private readonly name: string,
    private readonly flags: number,
  ) {
    this.ref = context.nextRef();
  }

  /** The bytes that show `text`, two for each character. */
  encode(text: string): Uint8Array {
    const glyphs = Array.from(text, (c) => {
      const glyph = this.font.glyph(c);
      if (!this.used.has(glyph)) this.used.set(glyph, c);
      return glyph;
    });
    return Uint8Array.from(glyphs.flatMap((g) => [g >> 8, g & 255]));
  }

  /** Writes the font, once everything that uses it is set. */
  finish(): void {
    const glyphs = [...this.used].sort((a, b) => a[0] - b[0]);
    write(this.context, this.ref, {
      name: `${tag()}+${this.name}`,
      file: this.font.subset(this.used.keys()),
      widths: glyphs.map(([g]) => [g, this.font.advance(g) * 1000]),
      texts: glyphs,
      ascent: Math.round(this.font.ascent * 1000),
      descent: Math.round(this.font.descent * 1000),
      flags: this.flags,
    });
  }
}

/** Every letter half an em wide, and none of them drawn. */
export class HiddenFont {
  readonly ref: PDFRef;
  private readonly used = new Map<string, number>();

  constructor(private readonly context: PDFContext) {
    this.ref = context.nextRef();
  }

  encode(text: string): Uint8Array {
    return Uint8Array.from(
      Array.from(text).flatMap((c) => {
        const n = this.used.get(c) ?? this.used.size + 1;
        this.used.set(c, n);
        return [n >> 8, n & 255];
      }),
    );
  }

  finish(): void {
    write(this.context, this.ref, {
      name: `${tag()}+Hidden`,
      file: emptyFont(this.used.size + 1),
      widths: [],
      texts: [...this.used].map(([c, n]) => [n, c]),
      ascent: 800,
      descent: -200,
      flags: 4,
    });
  }
}
