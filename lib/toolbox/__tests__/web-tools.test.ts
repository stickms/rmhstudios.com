import { describe, expect, it } from 'vitest';
import { emailPayload, phonePayload, qrMatrix, qrPath, qrSvgString, vcardPayload, wifiPayload } from '@/lib/toolbox/qr';
import { FORMAT_EXTENSION, fitWithin, formatBytes, outputName } from '@/lib/toolbox/image-resize';
import { VISIONS, simulate, simulateImageData } from '@/lib/toolbox/colorblind';
import { optimizeSvg } from '@/lib/toolbox/svg-optimize';
import { minifyCss, minifyHtml, minifyJson } from '@/lib/toolbox/code-format';
import { borderRadius, boxShadow, flexCss, fluidClamp, gradient, withOpacity } from '@/lib/toolbox/css-gen';
import { FORMAT_KINDS, formatFor, localeNames } from '@/lib/toolbox/locale-format';
import { evaluateLines, formatResult } from '@/lib/toolbox/calc';

describe('qr', () => {
  it('encodes text into a square matrix of the right version', () => {
    const r = qrMatrix('hello', 'M');
    expect(r.ok).toBe(true);
    if (r.ok) {
      expect(r.matrix).toHaveLength(21);
      expect(r.matrix.every((row) => row.length === 21)).toBe(true);
      // The three finder squares are always dark in their corners.
      expect(r.matrix[0]![0]).toBe(true);
      expect(r.matrix[0]![20]).toBe(true);
      expect(r.matrix[20]![0]).toBe(true);
    }
  });

  it('grows with the data and the error-correction level', () => {
    const size = (text: string, level: 'L' | 'H') => {
      const r = qrMatrix(text, level);
      return r.ok ? r.matrix.length : 0;
    };
    expect(size('x'.repeat(200), 'L')).toBeGreaterThan(size('x', 'L'));
    expect(size('x'.repeat(100), 'H')).toBeGreaterThan(size('x'.repeat(100), 'L'));
  });

  it('handles non-Latin text and refuses empty or oversized input', () => {
    expect(qrMatrix('héllo 😀 日本語', 'M').ok).toBe(true);
    expect(qrMatrix('', 'M')).toEqual({ ok: false, reason: 'empty' });
    expect(qrMatrix('x'.repeat(5000), 'H')).toEqual({ ok: false, reason: 'too-long' });
  });

  it('writes a compact SVG', () => {
    const r = qrMatrix('hello', 'M');
    if (!r.ok) throw new Error('matrix');
    const { d, size } = qrPath(r.matrix, 4);
    expect(size).toBe(29);
    expect(d.startsWith('M4 4h7')).toBe(true);
    const svg = qrSvgString(r.matrix, 4, 256);
    expect(svg).toContain('viewBox="0 0 29 29"');
    expect(svg).toContain('width="256"');
  });

  it('builds payloads with the right escaping', () => {
    expect(wifiPayload('My;Net', 'pa:ss,word', 'WPA', false)).toBe('WIFI:T:WPA;S:My\\;Net;P:pa\\:ss\\,word;;');
    expect(wifiPayload('a\\b', 'x', 'WPA', false)).toBe('WIFI:T:WPA;S:a\\\\b;P:x;;');
    expect(wifiPayload('Open', '', 'nopass', true)).toBe('WIFI:T:nopass;S:Open;H:true;;');
    expect(vcardPayload({ name: 'Ada, Lovelace', phone: '+1 (555) 010-9999', email: 'ada@example.com', organization: '', url: '' })).toBe(
      'BEGIN:VCARD\nVERSION:3.0\nFN:Ada\\, Lovelace\nTEL:+15550109999\nEMAIL:ada@example.com\nEND:VCARD',
    );
    expect(emailPayload('a@b.c', 'Hi there', 'x&y')).toBe('mailto:a@b.c?subject=Hi%20there&body=x%26y');
    expect(emailPayload('a@b.c', '', '')).toBe('mailto:a@b.c');
    expect(phonePayload('+44 20 7946 0958')).toBe('tel:+442079460958');
  });
});

describe('image-resize', () => {
  it('fits inside a box without scaling up', () => {
    expect(fitWithin({ width: 4000, height: 3000 }, 1000, 0)).toEqual({ width: 1000, height: 750 });
    expect(fitWithin({ width: 4000, height: 3000 }, 1000, 500)).toEqual({ width: 667, height: 500 });
    expect(fitWithin({ width: 800, height: 600 }, 2000, 2000)).toEqual({ width: 800, height: 600 });
    expect(fitWithin({ width: 800, height: 600 }, 0, 0)).toEqual({ width: 800, height: 600 });
    expect(fitWithin({ width: 10, height: 1 }, 1, 0)).toEqual({ width: 1, height: 1 });
  });

  it('formats bytes and names the output', () => {
    expect(formatBytes(96)).toBe('96 B');
    expect(formatBytes(2048)).toBe('2 KB');
    expect(formatBytes(1_572_864)).toBe('1.5 MB');
    expect(outputName('holiday.photo.PNG', { width: 800, height: 600 }, 'image/webp')).toBe('holiday.photo-800x600.webp');
    expect(FORMAT_EXTENSION['image/jpeg']).toBe('jpg');
  });
});

describe('colorblind', () => {
  it('leaves white and greys alone', () => {
    for (const v of VISIONS) {
      expect(simulate({ r: 255, g: 255, b: 255 }, v)).toEqual({ r: 255, g: 255, b: 255 });
      const grey = simulate({ r: 128, g: 128, b: 128 }, v);
      expect(Math.abs(grey.r - 128)).toBeLessThanOrEqual(1);
      expect(Math.abs(grey.g - 128)).toBeLessThanOrEqual(1);
      expect(Math.abs(grey.b - 128)).toBeLessThanOrEqual(1);
    }
  });

  it('makes red and green look alike for red-green types, and red darker under protanopia', () => {
    const red = simulate({ r: 255, g: 0, b: 0 }, 'protanopia');
    expect(red.r).toBeLessThan(120);
    const a = simulate({ r: 200, g: 60, b: 40 }, 'deuteranopia');
    const b = simulate({ r: 60, g: 160, b: 40 }, 'deuteranopia');
    expect(Math.abs(a.r - b.r)).toBeLessThan(110);
    expect(simulate({ r: 255, g: 0, b: 0 }, 'achromatopsia')).toEqual({ r: 127, g: 127, b: 127 });
  });

  it('transforms image data in place, matching the single-colour function', () => {
    const data = new Uint8ClampedArray([255, 0, 0, 200, 10, 200, 90, 255]);
    simulateImageData(data, 'tritanopia');
    const [a, b] = [simulate({ r: 255, g: 0, b: 0 }, 'tritanopia'), simulate({ r: 10, g: 200, b: 90 }, 'tritanopia')];
    expect([...data]).toEqual([a.r, a.g, a.b, 200, b.r, b.g, b.b, 255]);
  });
});

describe('svg-optimize', () => {
  const svg = `<?xml version="1.0" encoding="UTF-8"?>
<!-- made in an editor -->
<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" viewBox="0 0 24.000 24.000" width="24" height="24">
  <title>Icon</title>
  <metadata>junk</metadata>
  <path inkscape:label="x" d="M 12.123456 0.500000 L 3.000 4.250" fill="#000"/>
</svg>`;

  it('removes what is never drawn and rounds numbers', () => {
    const r = optimizeSvg(svg, { precision: 2, keepAccessibleText: false });
    expect(r.ok).toBe(true);
    if (r.ok) {
      expect(r.svg).toBe('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><path d="M 12.12 .5 L 3 4.25" fill="#000"/></svg>');
      expect(r.after).toBeLessThan(r.before);
    }
  });

  it('can keep the title for accessibility, and rejects non-SVG', () => {
    const r = optimizeSvg(svg, { precision: 3, keepAccessibleText: true });
    expect(r.ok && r.svg.includes('<title>Icon</title>')).toBe(true);
    expect(optimizeSvg('<div/>', { precision: 2, keepAccessibleText: false })).toEqual({ ok: false });
  });
});

describe('code-format minifiers', () => {
  it('minifies CSS without touching strings', () => {
    const css = `/* c */\n.a  {\n  margin: 0px 0.5em;\n  content: "a  b ; c";\n  color: #fff;\n}\n\n.b > .c, .d { padding: 0 }`;
    expect(minifyCss(css)).toBe('.a{margin:0 .5em;content:"a  b ; c";color:#fff}.b>.c,.d{padding:0}');
  });

  it('minifies HTML but leaves pre and script alone', () => {
    const html = '<div>\n  <!-- note -->\n  <p>  hi   there </p>\n  <pre>  keep\n  this </pre>\n  <script> var a =  1; </script>\n</div>';
    expect(minifyHtml(html)).toBe('<div><p> hi there </p><pre>  keep\n  this </pre><script> var a =  1; </script></div>');
  });

  it('minifies JSON and reports errors', () => {
    expect(minifyJson('{ "a": [1, 2],\n "b": null }')).toEqual({ ok: true, text: '{"a":[1,2],"b":null}' });
    expect(minifyJson('{ bad').ok).toBe(false);
  });
});

describe('css-gen', () => {
  it('writes shadows with opacity', () => {
    expect(withOpacity('#000000', 25)).toBe('rgba(0, 0, 0, 0.25)');
    expect(withOpacity('#ff0000', 100)).toBe('#ff0000');
    expect(boxShadow([{ x: 0, y: 4, blur: 12, spread: 0, color: '#000000', opacity: 20, inset: false }, { x: 1, y: 1, blur: 0, spread: 2, color: '#ffffff', opacity: 100, inset: true }])).toBe(
      '0px 4px 12px 0px rgba(0, 0, 0, 0.2), inset 1px 1px 0px 2px #ffffff',
    );
    expect(boxShadow([])).toBe('none');
  });

  it('writes gradients with sorted stops', () => {
    const stops = [{ color: '#fff', position: 100 }, { color: '#000', position: 0 }];
    expect(gradient('linear', 135, stops)).toBe('linear-gradient(135deg, #000 0%, #fff 100%)');
    expect(gradient('radial', 0, stops)).toBe('radial-gradient(circle, #000 0%, #fff 100%)');
    expect(gradient('conic', 90, stops)).toBe('conic-gradient(from 90deg, #000 0%, #fff 100%)');
  });

  it('writes the shortest border radius', () => {
    expect(borderRadius({ topLeft: 8, topRight: 8, bottomRight: 8, bottomLeft: 8 }, 'px')).toBe('8px');
    expect(borderRadius({ topLeft: 8, topRight: 0, bottomRight: 8, bottomLeft: 0 }, 'px')).toBe('8px 0');
    expect(borderRadius({ topLeft: 1, topRight: 2, bottomRight: 3, bottomLeft: 2 }, '%')).toBe('1% 2% 3%');
    expect(borderRadius({ topLeft: 1, topRight: 2, bottomRight: 3, bottomLeft: 4 }, 'px')).toBe('1px 2px 3px 4px');
  });

  it('computes fluid clamp() so the endpoints are exact', () => {
    const css = fluidClamp({ minPx: 16, maxPx: 24, minViewport: 320, maxViewport: 1280, rootPx: 16 })!;
    expect(css).toBe('clamp(1rem, 0.8333rem + 0.8333vw, 1.5rem)');
    // 0.8333rem + 0.8333vw at 320px is 13.33 + 2.67 = 16px; at 1280px it is 13.33 + 10.67 = 24px.
    expect(fluidClamp({ minPx: 24, maxPx: 16, minViewport: 320, maxViewport: 1280, rootPx: 16 })).toContain('- 0.8333vw');
    expect(fluidClamp({ minPx: 16, maxPx: 24, minViewport: 800, maxViewport: 800, rootPx: 16 })).toBeNull();
  });

  it('writes flexbox, leaving out defaults', () => {
    expect(flexCss({ direction: 'row', wrap: 'nowrap', justify: 'flex-start', align: 'stretch', gap: 0 })).toBe('display: flex;');
    expect(flexCss({ direction: 'column', wrap: 'wrap', justify: 'space-between', align: 'center', gap: 12 })).toBe(
      'display: flex;\nflex-direction: column;\nflex-wrap: wrap;\njustify-content: space-between;\nalign-items: center;\ngap: 12px;',
    );
  });
});

describe('locale-format', () => {
  const input = { value: 1234567.891, currency: 'EUR', instant: Date.UTC(2026, 11, 1, 15, 30), items: ['a', 'b', 'c'] };

  it('formats numbers the way each locale writes them', () => {
    expect(formatFor('en-US', 'number', input)).toBe('1,234,567.891');
    expect(formatFor('de-DE', 'number', input)).toBe('1.234.567,891');
    expect(formatFor('en-US', 'currency', input)).toBe('€1,234,567.89');
    expect(formatFor('en-US', 'compact', input)).toBe('1.2M');
    expect(formatFor('en-US', 'percent', { ...input, value: 12.5 })).toBe('12.5%');
  });

  it('formats dates, relative time, lists and plurals', () => {
    expect(formatFor('en-US', 'date-short', input)).toBe('12/1/26');
    expect(formatFor('en-GB', 'date-short', input)).toBe('01/12/2026');
    expect(formatFor('en-US', 'date-long', input)).toBe('Tuesday, December 1, 2026');
    expect(formatFor('en-US', 'relative', { ...input, value: -1 })).toBe('yesterday');
    expect(formatFor('en-US', 'list', input)).toBe('a, b, and c');
    expect(formatFor('en-US', 'plural', { ...input, value: 1 })).toBe('one');
    expect(formatFor('ar-EG', 'plural', { ...input, value: 2 })).toBe('two');
  });

  it('returns null for what the browser cannot do, and covers every kind', () => {
    expect(formatFor('not a locale!!', 'number', input)).toBeNull();
    expect(formatFor('en-US', 'currency', { ...input, currency: 'zz' })).toBeNull();
    for (const k of FORMAT_KINDS) expect(formatFor('en-US', k, input), k).not.toBeNull();
    expect(localeNames('de-DE', 'en').translated).toMatch(/German/);
  });
});

describe('calc', () => {
  const run = (text: string) => evaluateLines(text);
  const value = (text: string) => {
    const r = run(text).at(-1)!;
    return r.kind === 'value' ? r.value : r;
  };

  it('does arithmetic with the usual precedence', () => {
    expect(value('2 + 3 * 4')).toBe(14);
    expect(value('(2 + 3) * 4')).toBe(20);
    expect(value('2 ^ 3 ^ 2')).toBe(512);
    expect(value('-2 ^ 2')).toBe(-4);
    expect(value('10 / 4')).toBe(2.5);
    expect(value('7 % 3')).toBe(1);
    expect(value('1_000 + 2_000')).toBe(3000);
    expect(value('1.5e3')).toBe(1500);
    expect(value('6 × 7 ÷ 2')).toBe(21);
  });

  it('knows constants and functions', () => {
    expect(value('sqrt(16) + abs(-3)')).toBe(7);
    expect(value('round(pi, 2)')).toBe(3.14);
    expect(value('max(1, 9, 4) - min(2, 3)')).toBe(7);
    expect(value('log(1000)')).toBeCloseTo(3);
    expect(value('2 * π')).toBeCloseTo(6.283185307);
    expect(value('pow(2, 10)')).toBe(1024);
  });

  it('handles percentages', () => {
    expect(value('50%')).toBe(0.5);
    expect(value('20% of 150')).toBe(30);
    expect(value('200 * 15%')).toBe(30);
  });

  it('keeps named values and ans across lines, and skips comments', () => {
    const r = run('# budget\nrent = 1200\nfood = 400\nrent + food\nans * 12\n\n// done');
    expect(r.map((l) => l.kind)).toEqual(['comment', 'value', 'value', 'value', 'value', 'blank', 'comment']);
    expect(r[3]).toEqual({ kind: 'value', value: 1600 });
    expect(r[4]).toEqual({ kind: 'value', value: 19_200 });
    expect(r[1]).toEqual({ kind: 'value', value: 1200, name: 'rent' });
  });

  it('reports errors by kind', () => {
    expect(value('1 / 0')).toEqual({ kind: 'error', error: 'divide-by-zero' });
    expect(value('2 +')).toEqual({ kind: 'error', error: 'syntax' });
    expect(value('foo + 1')).toEqual({ kind: 'error', error: 'unknown-name', detail: 'foo' });
    expect(value('sqrt(1, 2)')).toEqual({ kind: 'error', error: 'bad-argument', detail: 'sqrt' });
    expect(value('sqrt(-1)')).toEqual({ kind: 'error', error: 'not-finite' });
    expect(value('2 $ 3')).toMatchObject({ kind: 'error', error: 'syntax' });
    expect(value('pi = 3')).toMatchObject({ kind: 'error', error: 'syntax' });
    expect(value('(1 + 2')).toEqual({ kind: 'error', error: 'syntax' });
  });

  it('is not eval', () => {
    expect(value('process.exit()')).toMatchObject({ kind: 'error' });
    expect(value('constructor')).toMatchObject({ kind: 'error', error: 'unknown-name' });
  });

  it('formats results without binary noise', () => {
    expect(formatResult(0.1 + 0.2)).toBe('0.3');
    expect(formatResult(1234567.891)).toBe('1,234,567.891');
    expect(formatResult(1 / 3)).toBe('0.3333333333');
  });
});
