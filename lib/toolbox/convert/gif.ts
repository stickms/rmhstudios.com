/**
 * A GIF's length in seconds, from its frame delays, so the clipper can draw its range for a GIF (an `<img>` does not
 * say how long it plays). Walks the blocks properly rather than scanning for byte patterns, which picture data can
 * imitate. Browsers play a delay under 2 hundredths as 10, and so does this. Pure.
 */
export function gifDuration(bytes: Uint8Array): number | null {
  const b = bytes;
  if (b.length < 13 || b[0] !== 0x47 || b[1] !== 0x49 || b[2] !== 0x46) return null; // "GIF"
  let i = 13;
  const flags = b[10]!;
  if (flags & 0x80) i += 3 * (1 << ((flags & 0x07) + 1)); // global colour table
  let centis = 0;
  let frames = 0;
  let pendingDelay = 0;
  const skipSubBlocks = () => {
    while (i < b.length) {
      const size = b[i]!;
      i += 1;
      if (size === 0) return;
      i += size;
    }
  };
  while (i < b.length) {
    const block = b[i]!;
    if (block === 0x3b) break; // trailer
    if (block === 0x21) {
      const label = b[i + 1];
      if (label === 0xf9 && b[i + 2] === 4) {
        pendingDelay = b[i + 4]! | (b[i + 5]! << 8);
        i += 8; // introducer, label, size, 4 bytes, terminator
        continue;
      }
      i += 2;
      skipSubBlocks();
    } else if (block === 0x2c) {
      const local = b[i + 9]!;
      i += 10;
      if (local & 0x80) i += 3 * (1 << ((local & 0x07) + 1));
      i += 1; // LZW minimum code size
      skipSubBlocks();
      frames++;
      centis += pendingDelay < 2 ? 10 : pendingDelay;
      pendingDelay = 0;
    } else {
      return frames > 0 ? centis / 100 : null;
    }
  }
  return frames > 1 ? centis / 100 : null;
}
