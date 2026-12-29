/**
 * TrueType fonts as a PDF takes them: which characters one has, how wide each is, and a copy
 * with only the letters used, so a word added to a page adds a few kilobytes and not half a megabyte.
 */
const LETTER = 4;

const view = (b: Uint8Array) => new DataView(b.buffer, b.byteOffset, b.byteLength);

/** Tables kept in the copy: what a PDF reader needs to draw letters it is given by number. */
const KEPT = ['cvt ', 'fpgm', 'glyf', 'head', 'hhea', 'hmtx', 'loca', 'maxp', 'prep'];

function checksum(b: Uint8Array): number {
  let sum = 0;
  for (let i = 0; i < b.length; i += 4) sum = (sum + (((b[i] ?? 0) << 24) | ((b[i + 1] ?? 0) << 16) | ((b[i + 2] ?? 0) << 8) | (b[i + 3] ?? 0))) >>> 0;
  return sum;
}

/** A font file of `tables`, by name. */
export function buildFont(tables: ReadonlyMap<string, Uint8Array>): Uint8Array<ArrayBuffer> {
  const names = [...tables.keys()].sort();
  const count = names.length;
  const power = Math.floor(Math.log2(count));
  const padded = (n: number) => (n + 3) & ~3;
  const out = new Uint8Array(12 + 16 * count + names.reduce((n, k) => n + padded(tables.get(k)!.length), 0));
  const v = view(out);
  v.setUint32(0, 0x00010000);
  v.setUint16(4, count);
  v.setUint16(6, 16 << power);
  v.setUint16(8, power);
  v.setUint16(10, 16 * count - (16 << power));
  let at = 12 + 16 * count;
  names.forEach((name, i) => {
    const table = tables.get(name)!;
    const entry = 12 + 16 * i;
    for (let c = 0; c < 4; c++) out[entry + c] = name.charCodeAt(c);
    v.setUint32(entry + 4, checksum(table));
    v.setUint32(entry + 8, at);
    v.setUint32(entry + 12, table.length);
    out.set(table, at);
    at += padded(table.length);
  });
  return out;
}

export class TrueType {
  private readonly tables = new Map<string, Uint8Array>();
  private readonly glyphOf: ReadonlyMap<number, number>;
  private readonly em: number;
  private readonly widths: number;
  readonly glyphs: number;
  /** In ems, from the line. The descent is below it, so negative. */
  readonly ascent: number;
  readonly descent: number;

  constructor(file: Uint8Array) {
    const v = view(file);
    for (let i = 0; i < v.getUint16(4); i++) {
      const at = 12 + 16 * i;
      this.tables.set(String.fromCharCode(...file.subarray(at, at + 4)), file.subarray(v.getUint32(at + 8), v.getUint32(at + 8) + v.getUint32(at + 12)));
    }
    this.em = this.table('head').getUint16(18);
    this.ascent = this.table('hhea').getInt16(4) / this.em;
    this.descent = this.table('hhea').getInt16(6) / this.em;
    this.widths = this.table('hhea').getUint16(34);
    this.glyphs = this.table('maxp').getUint16(4);
    this.glyphOf = this.readCharacters();
  }

  private table(name: string): DataView {
    const table = this.tables.get(name);
    if (!table) throw new Error(`font has no ${name}`);
    return view(table);
  }

  private readCharacters(): Map<number, number> {
    const v = this.table('cmap');
    const out = new Map<number, number>();
    for (let i = 0; i < v.getUint16(2); i++) {
      const platform = v.getUint16(4 + 8 * i);
      const at = v.getUint32(8 + 8 * i);
      if (platform !== 3 && platform !== 0) continue;
      const format = v.getUint16(at);
      if (format === 12) {
        for (let g = 0; g < v.getUint32(at + 12); g++) {
          const [from, to, glyph] = [0, 4, 8].map((o) => v.getUint32(at + 16 + 12 * g + o)) as [number, number, number];
          for (let c = from; c <= to; c++) out.set(c, glyph + c - from);
        }
      } else if (format === 4) {
        const segments = v.getUint16(at + 6) / 2;
        const ends = at + 14;
        const starts = ends + segments * 2 + 2;
        for (let s = 0; s < segments; s++) {
          const [from, to] = [v.getUint16(starts + 2 * s), v.getUint16(ends + 2 * s)];
          const delta = v.getUint16(starts + segments * 2 + 2 * s);
          const offsetAt = starts + segments * 4 + 2 * s;
          const offset = v.getUint16(offsetAt);
          for (let c = from; c <= to && c < 0xffff; c++) {
            const raw = offset ? v.getUint16(offsetAt + offset + 2 * (c - from)) : c;
            const glyph = offset && !raw ? 0 : (raw + delta) & 0xffff;
            if (glyph) out.set(c, glyph);
          }
        }
      }
    }
    return out;
  }

  /** The glyph for a character, or 0 when the font has none. */
  glyph(character: string): number {
    return this.glyphOf.get(character.codePointAt(0) ?? 0) ?? 0;
  }

  /** In ems. */
  advance(glyph: number): number {
    return this.table('hmtx').getUint16(4 * Math.min(glyph, this.widths - 1)) / this.em;
  }

  private outline(glyph: number): Uint8Array {
    const long = this.table('head').getInt16(50) === 1;
    const loca = this.table('loca');
    const at = (i: number) => (long ? loca.getUint32(4 * i) : loca.getUint16(2 * i) * 2);
    return this.tables.get('glyf')!.subarray(at(glyph), at(glyph + 1));
  }

  /** The letters `glyph` is built from, for one that is an "e" and an accent. */
  private partsOf(glyph: number): number[] {
    const outline = this.outline(glyph);
    if (outline.length < 10 || view(outline).getInt16(0) >= 0) return [];
    const v = view(outline);
    const parts: number[] = [];
    for (let at = 10; ; ) {
      const flags = v.getUint16(at);
      parts.push(v.getUint16(at + 2));
      at += 4 + (flags & 1 ? 4 : 2) + (flags & 8 ? 2 : flags & 0x40 ? 4 : flags & 0x80 ? 8 : 0);
      if (!(flags & 0x20)) return parts;
    }
  }

  /** The font with only `glyphs` drawn. Each keeps its number; the others are empty. */
  subset(glyphs: Iterable<number>): Uint8Array<ArrayBuffer> {
    const wanted = new Set<number>([0]);
    const queue = [...glyphs];
    for (let glyph = queue.pop(); glyph !== undefined; glyph = queue.pop()) {
      if (wanted.has(glyph) || glyph >= this.glyphs) continue;
      wanted.add(glyph);
      queue.push(...this.partsOf(glyph));
    }
    const count = Math.max(...wanted) + 1;
    const outlines = Array.from({ length: count }, (_, i) => (wanted.has(i) ? this.outline(i) : new Uint8Array(0)));
    const pad = (n: number) => Math.ceil(n / LETTER) * LETTER;
    const glyf = new Uint8Array(outlines.reduce((n, o) => n + pad(o.length), 0));
    const loca = new Uint8Array(4 * (count + 1));
    let at = 0;
    outlines.forEach((outline, i) => {
      view(loca).setUint32(4 * i, at);
      glyf.set(outline, at);
      at += pad(outline.length);
    });
    view(loca).setUint32(4 * count, at);
    const head = this.tables.get('head')!.slice();
    view(head).setInt16(50, 1);
    view(head).setUint32(8, 0);
    const maxp = this.tables.get('maxp')!.slice();
    view(maxp).setUint16(4, count);
    const hhea = this.tables.get('hhea')!.slice();
    view(hhea).setUint16(34, count);
    const hmtx = new Uint8Array(4 * count);
    const old = this.table('hmtx');
    for (let i = 0; i < count; i++) {
      if (!wanted.has(i)) continue;
      view(hmtx).setUint16(4 * i, old.getUint16(4 * Math.min(i, this.widths - 1)));
      view(hmtx).setInt16(4 * i + 2, i < this.widths ? old.getInt16(4 * i + 2) : old.getInt16(4 * this.widths + 2 * (i - this.widths)));
    }
    const tables = new Map<string, Uint8Array>(Object.entries({ glyf, loca, head, maxp, hhea, hmtx }));
    for (const name of KEPT) {
      const table = this.tables.get(name);
      if (table && !tables.has(name)) tables.set(name, table);
    }
    return buildFont(tables);
  }
}

/** A font of `count` letters that draw nothing: for words that are there to be searched and copied, over a picture of them. */
export function emptyFont(count: number): Uint8Array<ArrayBuffer> {
  const head = new Uint8Array(54);
  const h = view(head);
  h.setUint32(0, 0x00010000);
  h.setUint32(12, 0x5f0f3cf5);
  h.setUint16(18, 1000);
  h.setInt16(50, 1);
  const hhea = new Uint8Array(36);
  view(hhea).setUint32(0, 0x00010000);
  view(hhea).setInt16(4, 800);
  view(hhea).setInt16(6, -200);
  view(hhea).setUint16(10, 500);
  view(hhea).setUint16(34, 1);
  const maxp = new Uint8Array(32);
  view(maxp).setUint32(0, 0x00010000);
  view(maxp).setUint16(4, count);
  view(maxp).setUint16(14, 2);
  // The first width stands for all, and the rest is a two-byte bearing each.
  const hmtx = new Uint8Array(4 + 2 * (count - 1));
  view(hmtx).setUint16(0, 500);
  return buildFont(new Map(Object.entries({ head, hhea, maxp, hmtx, loca: new Uint8Array(4 * (count + 1)), glyf: new Uint8Array(4) })));
}
