/**
 * The coin wheel as two pictures, for while it turns: its spokes, printed once from the page's own SVG in the colours it
 * computed to, and the ring they smear into. A frame then draws two images and the pointer (wheel-spin.ts), where a turning SVG layer
 * had Firefox repaint the page's background behind it (REFERENCES.md).
 */
import type { SmearRing } from './wheel-motion';

export interface WheelPrint {
  /** `blur` is 0 at a readable speed and 1 at full speed; `flap` turns the pointer. Both angles are in degrees. */
  draw: (angle: number, blur: number, flap: number) => void;
}

/** The drawing's box: 360 units about the middle. */
const BOX = 360;
/** The pointer, in CSS pixels, as `.td-pointer` draws it: its box, how far it stands over the dial, and its pivot. */
const POINTER = { w: 14, h: 22, over: 13, pivot: 3 };
const TURN = Math.PI / 180;

export function printWheel(canvas: HTMLCanvasElement, svg: SVGSVGElement, rings: readonly SmearRing[]): WheelPrint | null {
  const ctx = canvas.getContext('2d');
  const px = Math.min(2, window.devicePixelRatio || 1);
  const size = Math.round(svg.getBoundingClientRect().width * px);
  if (!ctx || !size) return null;
  const sheet = () => {
    const c = document.createElement('canvas');
    c.width = c.height = size;
    const g = c.getContext('2d');
    g?.setTransform(size / BOX, 0, 0, size / BOX, size / 2, size / 2);
    return g;
  };
  const spokes = sheet();
  const smear = sheet();
  if (!spokes || !smear) return null;

  const svgStyle = getComputedStyle(svg);
  spokes.lineCap = 'round';
  spokes.lineWidth = Number.parseFloat(svgStyle.strokeWidth) || 1;
  for (const path of svg.querySelectorAll('path')) {
    spokes.strokeStyle = getComputedStyle(path).stroke;
    spokes.stroke(new Path2D(path.getAttribute('d')!));
  }

  // Rings from the outside in, each cut out of the one before so none is drawn over another.
  smear.fillStyle = svgStyle.color;
  for (const { from, to, share } of rings) {
    smear.globalAlpha = share;
    smear.beginPath();
    smear.arc(0, 0, to, 0, 2 * Math.PI);
    smear.arc(0, 0, from, 0, 2 * Math.PI, true);
    smear.fill();
  }

  // The canvas stands out past the dial all round, by the same share as in today.css, for the pointer.
  const room = Math.round(size * 0.05);
  const full = size + 2 * room;
  canvas.width = canvas.height = full;
  const half = size / 2;
  return {
    draw: (angle, blur, flap) => {
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.clearRect(0, 0, full, full);
      if (blur > 0) {
        ctx.globalAlpha = blur;
        ctx.drawImage(smear.canvas, room, room);
      }
      ctx.translate(room + half, room + half);
      ctx.rotate(angle * TURN);
      ctx.globalAlpha = 1 - blur * 0.78;
      ctx.drawImage(spokes.canvas, -half, -half);
      ctx.setTransform(px, 0, 0, px, room + half, room + (POINTER.pivot - POINTER.over) * px);
      ctx.rotate(flap * TURN);
      ctx.globalAlpha = 1;
      ctx.fillStyle = svgStyle.color;
      ctx.beginPath();
      ctx.moveTo(-POINTER.w / 2, -POINTER.pivot);
      ctx.lineTo(POINTER.w / 2, -POINTER.pivot);
      ctx.lineTo(0, POINTER.h - POINTER.pivot);
      ctx.fill();
    },
  };
}
