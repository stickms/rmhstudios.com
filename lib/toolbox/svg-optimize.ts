/**
 * A conservative SVG minifier: it removes what a renderer never uses (comments, editor metadata,
 * the XML prolog, whitespace between tags) and rounds numbers in path data. It does not merge
 * paths or rewrite shapes, so what it returns draws the same picture.
 */

export interface SvgOptions {
  /** Decimal places kept in numbers inside path data and coordinates. */
  precision: number;
  /** Keep `<title>` and `<desc>`, which assistive technology reads. */
  keepAccessibleText: boolean;
}

export type SvgResult = { ok: true; svg: string; before: number; after: number } | { ok: false };

const roundNumbers = (value: string, places: number): string =>
  value.replace(/-?\d*\.\d+(?:e[-+]?\d+)?/gi, (n) => {
    const rounded = Number(Number(n).toFixed(places));
    return String(rounded).replace(/^(-?)0\./, '$1.');
  });

export function optimizeSvg(input: string, o: SvgOptions): SvgResult {
  const before = new TextEncoder().encode(input).length;
  let s = input.trim();
  if (!/<svg[\s>]/i.test(s)) return { ok: false };
  s = s
    .replace(/<\?xml[\s\S]*?\?>/gi, '')
    .replace(/<!DOCTYPE[\s\S]*?>/gi, '')
    .replace(/<!--[\s\S]*?-->/g, '')
    .replace(/<metadata[\s\S]*?<\/metadata>/gi, '')
    .replace(/<sodipodi:[^>]*\/>/gi, '')
    .replace(/<sodipodi:[\s\S]*?<\/sodipodi:[^>]*>/gi, '')
    .replace(/<inkscape:[\s\S]*?<\/inkscape:[^>]*>/gi, '')
    .replace(/\s(?:xmlns:(?:inkscape|sodipodi|dc|cc|rdf)|inkscape:[\w-]+|sodipodi:[\w-]+)="[^"]*"/gi, '');
  if (!o.keepAccessibleText) s = s.replace(/<title[\s\S]*?<\/title>/gi, '').replace(/<desc[\s\S]*?<\/desc>/gi, '');
  // Round numbers in path data and in the coordinate attributes that hold plain numbers or lists of them.
  s = s.replace(/\s(d|points|transform|viewBox|x|y|x1|x2|y1|y2|cx|cy|r|rx|ry|width|height)="([^"]*)"/g, (_, name: string, value: string) => ` ${name}="${roundNumbers(value, o.precision)}"`);
  s = s
    .replace(/>\s+</g, '><')
    .replace(/\s{2,}/g, ' ')
    .replace(/\s+\/>/g, '/>')
    .replace(/\s+>/g, '>')
    .trim();
  const after = new TextEncoder().encode(s).length;
  return { ok: true, svg: s, before, after };
}
