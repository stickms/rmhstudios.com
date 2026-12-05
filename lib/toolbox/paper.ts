/** Paper sizes and aspect ratios. */

export interface PaperSize {
  id: string;
  /** Width and height in millimetres, portrait. */
  mm: [number, number];
}

export const PAPER_SIZES: readonly PaperSize[] = [
  { id: 'A0', mm: [841, 1189] },
  { id: 'A1', mm: [594, 841] },
  { id: 'A2', mm: [420, 594] },
  { id: 'A3', mm: [297, 420] },
  { id: 'A4', mm: [210, 297] },
  { id: 'A5', mm: [148, 210] },
  { id: 'A6', mm: [105, 148] },
  { id: 'A7', mm: [74, 105] },
  { id: 'B4', mm: [250, 353] },
  { id: 'B5', mm: [176, 250] },
  { id: 'Letter', mm: [215.9, 279.4] },
  { id: 'Legal', mm: [215.9, 355.6] },
  { id: 'Tabloid', mm: [279.4, 431.8] },
  { id: 'Executive', mm: [184.15, 266.7] },
];

export const mmToInches = (mm: number): number => mm / 25.4;

/** Pixels across `mm` at `dpi`. */
export const mmToPixels = (mm: number, dpi: number): number => Math.round((mm / 25.4) * dpi);

const gcd = (a: number, b: number): number => (b === 0 ? a : gcd(b, a % b));

/**
 * The simplest ratio for a width and height. Whole numbers reduce exactly (1920x1080 is 16:9);
 * otherwise the nearest small ratio within 1% is used (1366x768 is 16:9), else the reduced
 * exact figures.
 */
export function aspectRatio(width: number, height: number): [number, number] | null {
  if (!(width > 0) || !(height > 0)) return null;
  if (Number.isInteger(width) && Number.isInteger(height)) {
    const g = gcd(width, height);
    const exact: [number, number] = [width / g, height / g];
    if (exact[0] <= 50 && exact[1] <= 50) return exact;
  }
  const target = width / height;
  for (let d = 1; d <= 20; d++) {
    const n = Math.round(target * d);
    if (n > 0 && Math.abs(n / d - target) / target <= 0.01) {
      const g = gcd(n, d);
      return [n / g, d / g];
    }
  }
  return Number.isInteger(width) && Number.isInteger(height) ? [width / gcd(width, height), height / gcd(width, height)] : null;
}

/** The height that keeps the shape when the width becomes `newWidth`. */
export const scaleHeight = (width: number, height: number, newWidth: number): number => (newWidth * height) / width;
/** The width that keeps the shape when the height becomes `newHeight`. */
export const scaleWidth = (width: number, height: number, newHeight: number): number => (newHeight * width) / height;
