/** The editor's own fonts: metric copies of Arial, Times New Roman and Courier New. Each is downloaded when text first needs it. */
import arimo from '@expo-google-fonts/arimo/400Regular/Arimo_400Regular.ttf?url';
import arimoItalic from '@expo-google-fonts/arimo/400Regular_Italic/Arimo_400Regular_Italic.ttf?url';
import arimoBold from '@expo-google-fonts/arimo/700Bold/Arimo_700Bold.ttf?url';
import arimoBoldItalic from '@expo-google-fonts/arimo/700Bold_Italic/Arimo_700Bold_Italic.ttf?url';
import cousine from '@expo-google-fonts/cousine/400Regular/Cousine_400Regular.ttf?url';
import cousineItalic from '@expo-google-fonts/cousine/400Regular_Italic/Cousine_400Regular_Italic.ttf?url';
import cousineBold from '@expo-google-fonts/cousine/700Bold/Cousine_700Bold.ttf?url';
import cousineBoldItalic from '@expo-google-fonts/cousine/700Bold_Italic/Cousine_700Bold_Italic.ttf?url';
import tinos from '@expo-google-fonts/tinos/400Regular/Tinos_400Regular.ttf?url';
import tinosItalic from '@expo-google-fonts/tinos/400Regular_Italic/Tinos_400Regular_Italic.ttf?url';
import tinosBold from '@expo-google-fonts/tinos/700Bold/Tinos_700Bold.ttf?url';
import tinosBoldItalic from '@expo-google-fonts/tinos/700Bold_Italic/Tinos_700Bold_Italic.ttf?url';
import type { TextItem } from '@/lib/toolbox/pdf/edits';
import type { Family } from '@/lib/toolbox/pdf/lines';
import { TrueType } from '@/lib/toolbox/pdf/ttf';
import type { DrawnText } from '@/lib/toolbox/pdf/write';

export type Face = Pick<TextItem, 'family' | 'bold' | 'italic'>;

/** Regular, italic, bold, bold italic. */
const FILES: Readonly<Record<Family, readonly [string, string, string, string]>> = {
  sans: [arimo, arimoItalic, arimoBold, arimoBoldItalic],
  serif: [tinos, tinosItalic, tinosBold, tinosBoldItalic],
  mono: [cousine, cousineItalic, cousineBold, cousineBoldItalic],
};
/** Names of our own, so a page theme's faces are never mistaken for them. After each, what draws the letters it lacks. */
const CSS: Readonly<Record<Family, string>> = {
  sans: '"RMH PDF Sans", Arial, sans-serif',
  serif: '"RMH PDF Serif", "Times New Roman", serif',
  mono: '"RMH PDF Mono", "Courier New", monospace',
};
export const cssFamily = (family: Family): string => CSS[family];
export const cssFont = ({ family, bold, italic }: Face, px: number): string => `${italic ? 'italic ' : ''}${bold ? 700 : 400} ${px}px ${CSS[family]}`;

const loaded = new Map<string, TrueType>();
const loading = new Map<string, Promise<TrueType>>();
const keyOf = ({ family, bold, italic }: Face) => FILES[family][(bold ? 2 : 0) + (italic ? 1 : 0)]!;

/** The font, once `loadFace` has brought it. */
export const faceNow = (face: Face): TrueType | null => loaded.get(keyOf(face)) ?? null;

export function loadFace(face: Face): Promise<TrueType> {
  const url = keyOf(face);
  let task = loading.get(url);
  if (!task) {
    task = (async () => {
      const response = await fetch(url);
      if (!response.ok) throw new Error(`font ${response.status}`);
      const file = await response.arrayBuffer();
      const name = CSS[face.family].split(',')[0]!.replaceAll('"', '');
      document.fonts.add(await new FontFace(name, file, { weight: face.bold ? '700' : '400', style: face.italic ? 'italic' : 'normal' }).load());
      const font = new TrueType(new Uint8Array(file));
      loaded.set(url, font);
      return font;
    })();
    task.catch(() => loading.delete(url));
    loading.set(url, task);
  }
  return task;
}

let pen: CanvasRenderingContext2D | null = null;

/** The size text is measured at. */
const MEASURED_AT = 100;

/** What the browser says of text on one line, in ems. */
export function metricsOf(text: string, item: Face & Partial<Pick<TextItem, 'tracking' | 'rtl'>>) {
  pen ??= document.createElement('canvas').getContext('2d');
  if (!pen) return { width: text.length * 0.5, left: 0, right: text.length * 0.5, top: 0.75, bottom: 0.25 };
  setPen(pen, item, MEASURED_AT);
  const m = pen.measureText(text);
  const em = (n: number) => n / MEASURED_AT;
  return { width: em(m.width), left: -em(m.actualBoundingBoxLeft), right: em(m.actualBoundingBoxRight), top: em(m.actualBoundingBoxAscent), bottom: em(m.actualBoundingBoxDescent) };
}

function setPen(ctx: CanvasRenderingContext2D, item: Face & Partial<Pick<TextItem, 'tracking' | 'rtl'>>, px: number): void {
  ctx.font = cssFont(item, px);
  ctx.textAlign = 'left';
  ctx.direction = item.rtl ? 'rtl' : 'ltr';
  if ('letterSpacing' in ctx) ctx.letterSpacing = `${(item.tracking ?? 0) * px}px`;
}

const pngOf = (canvas: HTMLCanvasElement) =>
  new Promise<Uint8Array>((resolve, reject) => canvas.toBlob((blob) => (blob ? void blob.arrayBuffer().then((b) => resolve(new Uint8Array(b)), reject) : reject(new Error('png'))), 'image/png'));

/** A line of text as a picture, four times as fine as the page shows it. */
export async function drawText(text: string, item: TextItem): Promise<DrawnText> {
  const m = metricsOf(text, item);
  const pad = 0.05;
  const box = { left: m.left - pad, right: m.right + pad, top: m.top + pad, bottom: m.bottom + pad };
  const px = Math.max(16, Math.min(item.size * 4, 300, 8000 / Math.max(1, box.right - box.left)));
  const canvas = document.createElement('canvas');
  canvas.width = Math.ceil((box.right - box.left) * px);
  canvas.height = Math.ceil((box.top + box.bottom) * px);
  const ctx = canvas.getContext('2d');
  if (!ctx) throw new Error('canvas');
  setPen(ctx, item, px);
  ctx.fillStyle = item.color;
  ctx.fillText(text, -box.left * px, box.top * px);
  return { png: await pngOf(canvas), left: box.left, right: box.left + canvas.width / px, top: box.top, bottom: canvas.height / px - box.top };
}
