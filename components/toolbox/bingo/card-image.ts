/**
 * A bingo card as a PNG, drawn on a canvas in the proportions of bingo.css. The type is measured with the page's own
 * font here, so words wrap by their real width and not by the estimate the page uses.
 */
import { fitText, headerLetters, wrapText, type BingoCard, type BingoSetup } from '@/lib/toolbox/bingo';
import { PAPER, cellRatio, inkOn, maxFit, titleSize } from './card-style';

const WIDTH = 1200;

export interface CardImageText {
  free: string;
  card: string;
  set: string;
}

/** `accent` at `share` over white, as `color-mix(in srgb, …)` gives. */
function tint(accent: string, share: number): string {
  const n = Number.parseInt(accent.slice(1), 16);
  const mix = (c: number) => Math.round(c * share + 255 * (1 - share));
  return `rgb(${mix((n >> 16) & 255)} ${mix((n >> 8) & 255)} ${mix(n & 255)})`;
}

export async function cardImage(
  card: BingoCard,
  setup: Pick<BingoSetup, 'title' | 'header' | 'accent'>,
  text: CardImageText,
): Promise<Blob> {
  await document.fonts.ready;
  const canvas = document.createElement('canvas');
  const ctx = canvas.getContext('2d');
  if (!ctx) throw new Error('No canvas');
  const family = getComputedStyle(document.body).fontFamily || 'sans-serif';
  const cq = WIDTH / 100;
  const pad = 4.5 * cq;
  const inner = WIDTH - pad * 2;
  const cell = inner / card.cols;
  const cellHeight = cell * cellRatio(card);
  const edge = 0.22 * cq;
  const header = setup.header.trim();
  const letters = headerLetters(header, card.cols);

  const font = (weight: number, size: number) => {
    ctx.font = `${weight} ${size}px ${family}`;
  };
  const measure = (weight: number) => (s: string) => {
    font(weight, 100);
    return ctx.measureText(s).width / 100;
  };
  const line = (s: string, x: number, y: number) => {
    // Centred on the capitals, not the em box, which is what the eye reads as the middle of a square.
    const m = ctx.measureText('H');
    ctx.fillText(s, x, y + (m.actualBoundingBoxAscent - m.actualBoundingBoxDescent) / 2);
  };

  const title = setup.title.trim();
  const titlePx = titleSize(title) * cq;
  const titleLines = title ? wrapText(title, inner / titlePx, measure(600)).lines : [];
  const titleHeight = title ? titleLines.length * titlePx * 1.15 + 3 * cq : 0;
  const headHeight = letters ? 13.5 * cq : header ? 12 * cq : 0;

  canvas.width = WIDTH;
  canvas.height = Math.ceil(pad * 2 + titleHeight + headHeight + card.rows * cellHeight + 5.2 * cq);
  ctx.fillStyle = PAPER.paper;
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.textAlign = 'center';
  ctx.textBaseline = 'alphabetic';
  ctx.strokeStyle = PAPER.line;
  ctx.lineWidth = edge;

  let y = pad;
  if (title) {
    ctx.fillStyle = PAPER.ink;
    font(600, titlePx);
    titleLines.forEach((l, i) => line(l, WIDTH / 2, y + (i + 0.5) * titlePx * 1.15));
    y += titleHeight;
  }
  if (headHeight) {
    if (letters) {
      font(700, 6 * cq);
      letters.forEach((l, i) => {
        const x = pad + (i + 0.5) * cell;
        ctx.fillStyle = setup.accent;
        ctx.beginPath();
        ctx.arc(x, y + 5.5 * cq, 5.5 * cq, 0, Math.PI * 2);
        ctx.fill();
        ctx.fillStyle = inkOn(setup.accent);
        line(l, x, y + 5.5 * cq);
      });
    } else {
      ctx.fillStyle = setup.accent;
      ctx.beginPath();
      ctx.roundRect(pad, y, inner, 9.5 * cq, 4.75 * cq);
      ctx.fill();
      ctx.fillStyle = inkOn(setup.accent);
      const width = measure(700)(header);
      font(700, Math.min(5.6 * cq, (inner * 0.9) / Math.max(0.1, width)));
      line(header, WIDTH / 2, y + 4.75 * cq);
    }
    y += headHeight;
  }

  const bodyHeight = card.rows * cellHeight;
  ctx.save();
  ctx.beginPath();
  ctx.roundRect(pad, y, inner, bodyHeight, 2.6 * cq);
  ctx.clip();
  card.cells.forEach((c, i) => {
    const x = pad + (i % card.cols) * cell;
    const top = y + Math.floor(i / card.cols) * cellHeight;
    if (c.type !== 'item') {
      ctx.fillStyle = tint(setup.accent, c.type === 'blank' ? 0.16 : 0.1);
      ctx.fillRect(x, top, cell, cellHeight);
    }
    ctx.strokeRect(x, top, cell, cellHeight);
    if (c.type === 'blank') return;
    const value = c.type === 'free' ? text.free : c.value;
    const weight = c.type === 'free' ? 600 : 500;
    const fit = fitText(value, { max: maxFit(value), height: cellRatio(card), measure: measure(weight) });
    const size = fit.size * cell;
    ctx.fillStyle = PAPER.ink;
    font(weight, size);
    fit.lines.forEach((l, n) =>
      line(l, x + cell / 2, top + cellHeight / 2 + (n - (fit.lines.length - 1) / 2) * size * 1.15),
    );
  });
  ctx.restore();
  ctx.beginPath();
  ctx.roundRect(pad, y, inner, bodyHeight, 2.6 * cq);
  ctx.stroke();

  ctx.fillStyle = PAPER.quiet;
  ctx.font = `400 ${2.5 * cq}px ${getComputedStyle(document.documentElement).getPropertyValue('--site-font-mono') || 'monospace'}`;
  ctx.textAlign = 'left';
  line(text.card, pad + cq, y + bodyHeight + 3.8 * cq);
  ctx.textAlign = 'right';
  line(text.set, WIDTH - pad - cq, y + bodyHeight + 3.8 * cq);

  return new Promise((resolve, reject) =>
    canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new Error('No picture'))), 'image/png'),
  );
}
