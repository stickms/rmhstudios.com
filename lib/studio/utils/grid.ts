/**
 * Snap a beat position to the nearest grid line.
 */
export function snapToGrid(beat: number, snapValue: number, enabled: boolean): number {
  if (!enabled || snapValue <= 0) return beat;
  return Math.round(beat / snapValue) * snapValue;
}

/**
 * Convert a pixel x-coordinate to a beat position.
 */
export function pixelToBeat(px: number, pixelsPerBeat: number, scrollX: number): number {
  return (px + scrollX) / pixelsPerBeat;
}

/**
 * Get the number of pixels per beat based on zoom level.
 * At zoom 1.0, one beat = 40px.
 */
export function getPixelsPerBeat(zoomX: number): number {
  return 40 * zoomX;
}

/**
 * Format a beat position as bars.beats.ticks string.
 */
export function formatBeatPosition(beat: number, beatsPerBar: number): string {
  const bar = Math.floor(beat / beatsPerBar) + 1;
  const beatInBar = Math.floor(beat % beatsPerBar) + 1;
  const tick = Math.floor((beat % 1) * 100);
  return `${bar}.${beatInBar}.${tick.toString().padStart(2, '0')}`;
}
