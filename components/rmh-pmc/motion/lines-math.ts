/**
 * Groups word indices into the visual lines the browser wrapped them onto.
 * `tops` is each word's offsetTop in reading order; a word starts a new line
 * when it sits more than `tolerance` px below the previous word (sub-pixel and
 * baseline-shift jitter inside one line stays together).
 */
export function groupLines(tops: readonly number[], tolerance = 2): number[][] {
  const lines: number[][] = [];
  let lineTop = Number.NEGATIVE_INFINITY;
  tops.forEach((top, i) => {
    if (lines.length === 0 || top - lineTop > tolerance) {
      lines.push([i]);
      lineTop = top;
    } else {
      lines[lines.length - 1]!.push(i);
    }
  });
  return lines;
}
