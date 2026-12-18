/**
 * The picture formats the browser's canvas cannot write, written by hand, and the size a converted picture gets. Pure,
 * so the toolbox suite tests the bytes.
 */

export interface Size {
  width: number;
  height: number;
}

/**
 * The size a picture is drawn at: an exact width and/or height when given (the other side follows the aspect
 * ratio), else the longest side held to `maxSide`. Never larger than the source unless an exact size asks for it.
 */
export function targetSize(source: Size, opts: { maxSide: number; width: number; height: number }): Size {
  const { width: w, height: h } = source;
  if (opts.width > 0 && opts.height > 0) return { width: Math.round(opts.width), height: Math.round(opts.height) };
  if (opts.width > 0) return { width: Math.round(opts.width), height: Math.max(1, Math.round((h * opts.width) / w)) };
  if (opts.height > 0) return { width: Math.max(1, Math.round((w * opts.height) / h)), height: Math.round(opts.height) };
  const longest = Math.max(w, h);
  if (opts.maxSide <= 0 || longest <= opts.maxSide) return { width: w, height: h };
  const k = opts.maxSide / longest;
  return { width: Math.max(1, Math.round(w * k)), height: Math.max(1, Math.round(h * k)) };
}

/** `#rrggbb` as three bytes; white when the text is not a colour. */
export function hexToRgb(hex: string): [number, number, number] {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex);
  return m ? [parseInt(m[1]!, 16), parseInt(m[2]!, 16), parseInt(m[3]!, 16)] : [255, 255, 255];
}

/**
 * A 24-bit BMP of RGBA pixels, transparent pixels laid over `background`. Rows run bottom to top and are padded to
 * four bytes, as the format asks.
 */
export function encodeBmp(rgba: Uint8ClampedArray, width: number, height: number, background: [number, number, number]): Uint8Array {
  const rowSize = Math.ceil((width * 3) / 4) * 4;
  const dataSize = rowSize * height;
  const out = new Uint8Array(54 + dataSize);
  const view = new DataView(out.buffer);
  out[0] = 0x42; // B
  out[1] = 0x4d; // M
  view.setUint32(2, out.length, true);
  view.setUint32(10, 54, true);
  view.setUint32(14, 40, true);
  view.setInt32(18, width, true);
  view.setInt32(22, height, true);
  view.setUint16(26, 1, true);
  view.setUint16(28, 24, true);
  view.setUint32(34, dataSize, true);
  view.setInt32(38, 2835, true); // 72 dpi
  view.setInt32(42, 2835, true);
  const [br, bg, bb] = background;
  for (let y = 0; y < height; y++) {
    const src = (height - 1 - y) * width * 4;
    let dst = 54 + y * rowSize;
    for (let x = 0; x < width; x++) {
      const i = src + x * 4;
      const a = rgba[i + 3]! / 255;
      out[dst++] = Math.round(rgba[i + 2]! * a + bb * (1 - a));
      out[dst++] = Math.round(rgba[i + 1]! * a + bg * (1 - a));
      out[dst++] = Math.round(rgba[i]! * a + br * (1 - a));
    }
  }
  return out;
}

/**
 * An ICO holding one PNG per size (the form every system since Windows Vista reads). A 256-pixel entry is written as 0
 * in the directory, as the format asks.
 */
export function encodeIco(images: readonly { size: number; png: Uint8Array }[]): Uint8Array {
  const headerSize = 6 + 16 * images.length;
  const total = headerSize + images.reduce((sum, image) => sum + image.png.length, 0);
  const out = new Uint8Array(total);
  const view = new DataView(out.buffer);
  view.setUint16(0, 0, true);
  view.setUint16(2, 1, true);
  view.setUint16(4, images.length, true);
  let offset = headerSize;
  images.forEach((image, i) => {
    const entry = 6 + i * 16;
    out[entry] = image.size >= 256 ? 0 : image.size;
    out[entry + 1] = image.size >= 256 ? 0 : image.size;
    view.setUint16(entry + 4, 1, true);
    view.setUint16(entry + 6, 32, true);
    view.setUint32(entry + 8, image.png.length, true);
    view.setUint32(entry + 12, offset, true);
    out.set(image.png, offset);
    offset += image.png.length;
  });
  return out;
}
