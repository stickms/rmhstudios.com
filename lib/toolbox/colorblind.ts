/**
 * Colour-vision simulation with the Machado, Oliveira and Fernandes (2009) matrices at full
 * severity, applied in linear RGB. Achromatopsia is plain luminance. These approximate what a
 * person with dichromacy sees; they are a design aid, not a diagnosis.
 */

export type Vision = 'protanopia' | 'deuteranopia' | 'tritanopia' | 'achromatopsia';
export const VISIONS: readonly Vision[] = ['protanopia', 'deuteranopia', 'tritanopia', 'achromatopsia'];

type Matrix = readonly [number, number, number, number, number, number, number, number, number];

const MATRICES: Record<Exclude<Vision, 'achromatopsia'>, Matrix> = {
  protanopia: [0.152286, 1.052583, -0.204868, 0.114503, 0.786281, 0.099216, -0.003882, -0.048116, 1.051998],
  deuteranopia: [0.367322, 0.860646, -0.227968, 0.280085, 0.672501, 0.047413, -0.01182, 0.04294, 0.968881],
  tritanopia: [1.255528, -0.076749, -0.178779, -0.078411, 0.930809, 0.147602, 0.004733, 0.691367, 0.3039],
};

const toLinear = (c: number) => {
  const s = c / 255;
  return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
};
const fromLinear = (c: number) => {
  const v = c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055;
  return Math.round(Math.min(1, Math.max(0, v)) * 255);
};

export interface Rgb {
  r: number;
  g: number;
  b: number;
}

export function simulate({ r, g, b }: Rgb, vision: Vision): Rgb {
  const lr = toLinear(r);
  const lg = toLinear(g);
  const lb = toLinear(b);
  if (vision === 'achromatopsia') {
    const y = fromLinear(0.2126 * lr + 0.7152 * lg + 0.0722 * lb);
    return { r: y, g: y, b: y };
  }
  const m = MATRICES[vision];
  return {
    r: fromLinear(m[0] * lr + m[1] * lg + m[2] * lb),
    g: fromLinear(m[3] * lr + m[4] * lg + m[5] * lb),
    b: fromLinear(m[6] * lr + m[7] * lg + m[8] * lb),
  };
}

/** Simulate every pixel of RGBA image data in place; alpha is left alone. A lookup table keeps big images fast. */
export function simulateImageData(data: Uint8ClampedArray, vision: Vision): void {
  const lin = new Float32Array(256);
  for (let i = 0; i < 256; i++) lin[i] = toLinear(i);
  const m = vision === 'achromatopsia' ? null : MATRICES[vision];
  for (let i = 0; i < data.length; i += 4) {
    const lr = lin[data[i] as number] as number;
    const lg = lin[data[i + 1] as number] as number;
    const lb = lin[data[i + 2] as number] as number;
    if (!m) {
      const y = fromLinear(0.2126 * lr + 0.7152 * lg + 0.0722 * lb);
      data[i] = data[i + 1] = data[i + 2] = y;
    } else {
      data[i] = fromLinear(m[0] * lr + m[1] * lg + m[2] * lb);
      data[i + 1] = fromLinear(m[3] * lr + m[4] * lg + m[5] * lb);
      data[i + 2] = fromLinear(m[6] * lr + m[7] * lg + m[8] * lb);
    }
  }
}
