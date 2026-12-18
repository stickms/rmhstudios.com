/**
 * Getting a finished file somewhere without downloading it: onto the clipboard, into the system share sheet, or dragged
 * out of the page. Browsers only put a few kinds of file on the clipboard: every one takes a PNG and text, Chromium
 * also takes some others it lists through `ClipboardItem.supports`, and none takes a video, a GIF or a sound. A still
 * picture in another format is redrawn as a PNG so it can still be pasted; the rest go through sharing or a drag.
 */
import type { DragEvent as ReactDragEvent } from 'react';
import type { QueueResult } from './use-file-queue';

export type ClipboardRoute = 'file' | 'png' | 'text' | 'none';

const TEXT = /^(text\/|application\/(json|yaml|x-yaml|toml|xml))/;
/** Still pictures the canvas can redraw. A GIF is left out: redrawing it would keep only its first frame. */
const STILL = /^image\/(jpeg|webp|avif|bmp|x-icon|vnd\.microsoft\.icon|svg\+xml|png)$/;

/** How this browser can copy a file of `type`, if it can. `still` marks a one-frame GIF, which copies as a PNG. */
export function clipboardRoute(type: string, still = false): ClipboardRoute {
  if (typeof navigator === 'undefined' || !navigator.clipboard) return 'none';
  const mime = type.split(';')[0]!.trim();
  if (TEXT.test(mime)) return 'text';
  if (typeof ClipboardItem === 'undefined' || typeof navigator.clipboard.write !== 'function') return 'none';
  if (mime === 'image/png') return 'file';
  const supports = (ClipboardItem as unknown as { supports?: (t: string) => boolean }).supports;
  if (supports && supports(mime) && mime.startsWith('image/') && mime !== 'image/gif') return 'file';
  return STILL.test(mime) || (still && mime === 'image/gif') ? 'png' : 'none';
}

async function blobOf(result: QueueResult): Promise<Blob> {
  return (await fetch(result.url)).blob();
}

async function asPng(result: QueueResult): Promise<Blob> {
  const bitmap = await createImageBitmap(await blobOf(result));
  const canvas = document.createElement('canvas');
  canvas.width = bitmap.width;
  canvas.height = bitmap.height;
  canvas.getContext('2d')!.drawImage(bitmap, 0, 0);
  bitmap.close();
  return new Promise((resolve, reject) => canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('png'))), 'image/png'));
}

/**
 * Copy `result` to the clipboard by `route`. The blob is handed over as a promise so the write starts inside the click
 * (Safari refuses a write that starts after an await).
 */
export async function copyResult(result: QueueResult, route: ClipboardRoute): Promise<void> {
  switch (route) {
    case 'text':
      await navigator.clipboard.writeText(await (await blobOf(result)).text());
      return;
    case 'file':
      await navigator.clipboard.write([new ClipboardItem({ [result.type.split(';')[0]!]: blobOf(result) })]);
      return;
    case 'png':
      await navigator.clipboard.write([new ClipboardItem({ 'image/png': asPng(result) })]);
      return;
    default:
      throw new Error('This file cannot be copied');
  }
}

/** Whether the system share sheet takes a file of this type and name (phones, Safari, Edge). */
export function canShareFile(result: Pick<QueueResult, 'name' | 'type'>): boolean {
  if (typeof navigator === 'undefined' || typeof navigator.canShare !== 'function' || typeof File === 'undefined') return false;
  try {
    return navigator.canShare({ files: [new File([], result.name, { type: result.type })] });
  } catch {
    return false;
  }
}

/** Open the share sheet with the file. Resolves false when the visitor closes it. */
export async function shareResult(result: QueueResult): Promise<boolean> {
  const file = new File([await blobOf(result)], result.name, { type: result.type });
  try {
    await navigator.share({ files: [file] });
    return true;
  } catch (err) {
    if (err instanceof DOMException && err.name === 'AbortError') return false;
    throw err;
  }
}

/**
 * Chromium saves a file dropped from the page onto the desktop or into a folder when the drag carries `DownloadURL`;
 * other browsers ignore it, and a picture still drags as itself.
 */
export function setDragOut(event: DragEvent | ReactDragEvent, result: QueueResult): void {
  event.dataTransfer?.setData('DownloadURL', `${result.type || 'application/octet-stream'}:${result.name}:${result.url}`);
}
