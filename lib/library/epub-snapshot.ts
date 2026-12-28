/**
 * RMH Studios — Library, a picture of one screen of an EPUB section (client-only).
 *
 * The section is on screen in the rendition's frame. Its own document goes into an SVG `<foreignObject>` with its
 * stylesheets, fonts and pictures written into it, and the browser draws that SVG. The text is laid out by the same
 * engine under the same rules as in the frame, so each screen of the picture holds the lines the frame shows there, and
 * the pages `epub-layout.ts` counted are the pages drawn.
 *
 * A screenshot library did this before by copying each element with its computed styles. The copy ignored how far the
 * section was scrolled, so every page of a chapter was the chapter's first (17 to 28 December 2026); its lines drifted
 * from the frame's, and it lost pictures inside an SVG, which most covers are.
 */

import { FACES, facesFor } from './book-style';

const XHTML = 'http://www.w3.org/1999/xhtml';
const SVG = 'http://www.w3.org/2000/svg';
/** What XML cannot hold, which a book's text sometimes does. */
// eslint-disable-next-line no-control-regex
const NOT_XML = /[\u0000-\u0008\u000b\u000c\u000e-\u001f\ud800-\udfff\ufffe\uffff]/gu;
/** WebKit and Gecko can report an SVG loaded before the pictures in it are decoded; drawing again a moment later fills them in. */
const REDRAW_MS = 100;

/** A file of the book, by the `blob:` address epub-ts gave it. */
export type LoadBlob = (url: string) => Promise<Blob>;

const fetchBlob: LoadBlob = async (url) => (await fetch(url)).blob();

function dataUrl(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result as string);
    reader.onerror = () => reject(reader.error ?? new Error('unreadable'));
    reader.readAsDataURL(blob);
  });
}

const cssOf = (root: HTMLElement, except: Element) =>
  [...root.querySelectorAll('style')].map((el) => (el === except ? '' : (el.textContent ?? ''))).join('\n');

const faceFiles = new Map<string, Promise<string>>();

async function inlineFaces(css: string, load: LoadBlob): Promise<string> {
  const files = new Map<string, string>();
  for (const [, url] of css.matchAll(/url\('([^']+)'\)/g)) {
    let file = faceFiles.get(url!);
    if (!file) {
      file = load(url!).then(dataUrl);
      faceFiles.set(url!, file);
      file.catch(() => faceFiles.delete(url!));
    }
    files.set(url!, await file.catch(() => 'data:,'));
  }
  return css.replace(/url\('([^']+)'\)/g, (_, url) => `url('${files.get(url)}')`);
}

/** The section as markup that needs nothing outside itself. An SVG drawn as a picture may load nothing. */
export async function sectionMarkup(doc: Document, load: LoadBlob = fetchBlob): Promise<string> {
  const root = doc.documentElement.cloneNode(true) as HTMLElement;
  root.querySelectorAll('script, base, meta, title, iframe, object, embed').forEach((el) => el.remove());
  for (const link of root.querySelectorAll<HTMLLinkElement>('link')) {
    const href = link.getAttribute('href') ?? '';
    const sheet = /\bstylesheet\b/i.test(link.rel) && /^(blob|data):/.test(href);
    const css = sheet
      ? await load(href)
          .then((blob) => blob.text())
          .catch(() => '')
      : '';
    const style = doc.createElement('style');
    style.textContent = css;
    if (link.media) style.media = link.media;
    link.replaceWith(style);
  }
  // The reader's own face, cut down to the scripts this section is written in. The files are the site's, not the book's.
  const faces = root.querySelector(`style[${FACES}]`);
  if (faces) {
    const italic =
      root.querySelector('i, em, cite, dfn, var, address') !== null || /italic|oblique/.test(cssOf(root, faces));
    faces.textContent = await inlineFaces(facesFor(faces.textContent ?? '', root.textContent ?? '', italic), load);
  }
  // In the frame a page's `overflow: hidden` belongs to the frame's window. Here the page is a plain box and would cut
  // its own text off after the first screen; the box around it does the cutting.
  for (const el of [root, root.querySelector('body')]) el?.style.setProperty('overflow', 'visible', 'important');

  const markup = new XMLSerializer().serializeToString(root).replace(NOT_XML, '');
  const files = new Map<string, string>();
  for (const url of new Set(markup.match(/blob:[^\s"'()<>&]+/g) ?? [])) {
    files.set(url, await load(url).then(dataUrl, () => 'data:,'));
  }
  return markup.replace(/blob:[^\s"'()<>&]+/g, (url) => files.get(url) ?? 'data:,');
}

export interface ScreenPicture {
  /** The size of a screen, in CSS px. */
  width: number;
  height: number;
  background: string;
  /** Bitmap pixels per CSS px. */
  scale: number;
}

/** The markup of the section now in the frame, kept for the section's other screens. */
export class SectionSnapshot {
  private kept: { doc: Document; style: string; markup: Promise<string> } | null = null;

  /** `box` is the scrolled box the rendition shows the section's frame in. */
  async draw(box: HTMLElement, picture: ScreenPicture): Promise<HTMLCanvasElement> {
    const { width, height, background, scale } = picture;
    const frame = box.querySelector('iframe');
    const doc = frame?.contentDocument;
    if (!frame || !doc?.body) throw new Error('no section on screen');
    // A right-to-left or a fixed page gets its size written onto it after it is shown.
    const style = `${doc.documentElement.style.cssText}|${doc.body.style.cssText}`;
    if (this.kept?.doc !== doc || this.kept.style !== style) this.kept = { doc, style, markup: sectionMarkup(doc) };
    const markup = await this.kept.markup;

    const at = frame.getBoundingClientRect();
    const from = box.getBoundingClientRect();
    const rem = doc.defaultView?.getComputedStyle(doc.documentElement).fontSize ?? '16px';
    const svg =
      `<svg xmlns="${SVG}" width="${width}" height="${height}" style="font-size:${rem}">` +
      `<foreignObject x="0" y="0" width="${width}" height="${height}">` +
      `<div xmlns="${XHTML}" style="position:relative;width:${width}px;height:${height}px;overflow:hidden;background:${background}">` +
      `<div style="font-size:medium;width:${frame.clientWidth}px;height:${frame.clientHeight}px;` +
      `transform:translate(${at.left - from.left}px,${at.top - from.top}px)">${markup}</div>` +
      `</div></foreignObject></svg>`;

    const image = new Image();
    image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
    await image.decode();
    const canvas = document.createElement('canvas');
    canvas.width = Math.round(width * scale);
    canvas.height = Math.round(height * scale);
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('no 2D context');
    const paint = () => {
      ctx.fillStyle = background;
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.drawImage(image, 0, 0, canvas.width, canvas.height);
    };
    paint();
    if (/data:(image|font|application)\//.test(markup) && !/Chrom(e|ium)\//.test(navigator.userAgent)) {
      for (let again = 0; again < 2; again += 1) {
        await new Promise((resolve) => setTimeout(resolve, REDRAW_MS));
        paint();
      }
    }
    return canvas;
  }
}
