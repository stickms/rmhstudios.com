/**
 * Local, offline image generator for the sample seed (scripts/seed-sample.ts).
 *
 * Everything is drawn as SVG and rasterised with sharp: soft gradients, blobs,
 * hills, orbits and grids in a handful of palettes, so covers, photos, avatars
 * and banners look deliberate without fetching anything. Output is
 * deterministic for a given seed.
 */
import sharp from 'sharp';
import { mulberry32 } from '@/lib/core/rng';

export type ImageStyle = 'blobs' | 'landscape' | 'orbits' | 'grid' | 'waves' | 'cover' | 'avatar';

interface Palette {
  bg: [string, string];
  ink: string;
  accents: [string, string, string];
}

const PALETTES: Palette[] = [
  { bg: ['#1d2b53', '#7e2553'], ink: '#fff1e8', accents: ['#ff77a8', '#ffccaa', '#29adff'] },
  { bg: ['#0f3d3e', '#100f0f'], ink: '#f1f1e6', accents: ['#e2dcc8', '#3fa796', '#f2a154'] },
  { bg: ['#ffd6a5', '#ff8fab'], ink: '#2b2d42', accents: ['#fb6f92', '#ffe5ec', '#8d99ae'] },
  { bg: ['#264653', '#2a9d8f'], ink: '#fefae0', accents: ['#e9c46a', '#f4a261', '#e76f51'] },
  { bg: ['#03045e', '#0077b6'], ink: '#caf0f8', accents: ['#90e0ef', '#00b4d8', '#ffb703'] },
  { bg: ['#f1faee', '#a8dadc'], ink: '#1d3557', accents: ['#e63946', '#457b9d', '#1d3557'] },
  { bg: ['#3d0c11', '#d63230'], ink: '#fff8f0', accents: ['#f39237', '#fffbdb', '#40bcd8'] },
  { bg: ['#22223b', '#4a4e69'], ink: '#f2e9e4', accents: ['#c9ada7', '#9a8c98', '#f2cc8f'] },
  { bg: ['#fefae0', '#dda15e'], ink: '#283618', accents: ['#606c38', '#bc6c25', '#283618'] },
  { bg: ['#10002b', '#5a189a'], ink: '#e0aaff', accents: ['#c77dff', '#ff9e00', '#9d4edd'] },
  { bg: ['#0b132b', '#1c2541'], ink: '#e0fbfc', accents: ['#5bc0be', '#ffd166', '#ef476f'] },
  { bg: ['#ede0d4', '#b08968'], ink: '#3a2a20', accents: ['#7f5539', '#e6ccb2', '#9c6644'] },
];

export function hashSeed(text: string): number {
  let h = 2166136261;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

function esc(s: string): string {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
}

/** Break a title into lines of at most `max` characters. */
function wrap(text: string, max: number): string[] {
  const words = text.split(/\s+/);
  const lines: string[] = [];
  let line = '';
  for (const w of words) {
    if ((line + ' ' + w).trim().length > max && line) {
      lines.push(line);
      line = w;
    } else line = (line + ' ' + w).trim();
  }
  if (line) lines.push(line);
  return lines;
}

export interface ImageSpec {
  seed: string;
  width: number;
  height: number;
  style: ImageStyle;
  /** Cover title (cover style) or initials (avatar style). */
  title?: string;
  subtitle?: string;
  palette?: number;
}

export function svgFor(spec: ImageSpec): string {
  const { width: w, height: h } = spec;
  const rand = mulberry32(hashSeed(spec.seed));
  const p = PALETTES[(spec.palette ?? Math.floor(rand() * PALETTES.length)) % PALETTES.length]!;
  const [a1, a2, a3] = p.accents;
  const pick = () => p.accents[Math.floor(rand() * 3)]!;
  const r = (min: number, max: number) => min + rand() * (max - min);
  const parts: string[] = [];
  const defs = `
    <linearGradient id="bg" x1="0" y1="0" x2="${r(0.3, 1).toFixed(2)}" y2="1">
      <stop offset="0" stop-color="${p.bg[0]}"/><stop offset="1" stop-color="${p.bg[1]}"/>
    </linearGradient>
    <filter id="blur"><feGaussianBlur stdDeviation="${Math.round(Math.min(w, h) / 14)}"/></filter>
    <filter id="soft"><feGaussianBlur stdDeviation="${Math.round(Math.min(w, h) / 120) + 1}"/></filter>
    <radialGradient id="glow"><stop offset="0" stop-color="${a2}" stop-opacity="0.9"/><stop offset="1" stop-color="${a2}" stop-opacity="0"/></radialGradient>`;
  parts.push(`<rect width="${w}" height="${h}" fill="url(#bg)"/>`);

  const style = spec.style;
  if (style === 'blobs' || style === 'cover' || style === 'avatar') {
    const n = style === 'avatar' ? 3 : 5;
    const blobs: string[] = [];
    for (let i = 0; i < n; i++) {
      blobs.push(
        `<circle cx="${r(0, w).toFixed(0)}" cy="${r(0, h).toFixed(0)}" r="${r(Math.min(w, h) * 0.18, Math.min(w, h) * 0.45).toFixed(0)}" fill="${pick()}" opacity="${r(0.45, 0.85).toFixed(2)}"/>`,
      );
    }
    parts.push(`<g filter="url(#blur)">${blobs.join('')}</g>`);
  }
  if (style === 'landscape') {
    const horizon = h * r(0.5, 0.66);
    parts.push(
      `<circle cx="${r(w * 0.2, w * 0.8).toFixed(0)}" cy="${(horizon - h * r(0.08, 0.25)).toFixed(0)}" r="${(Math.min(w, h) * 0.32).toFixed(0)}" fill="url(#glow)"/>`,
    );
    parts.push(
      `<circle cx="${r(w * 0.25, w * 0.75).toFixed(0)}" cy="${(horizon - h * r(0.1, 0.2)).toFixed(0)}" r="${(Math.min(w, h) * r(0.06, 0.1)).toFixed(0)}" fill="${a2}"/>`,
    );
    for (let layer = 0; layer < 3; layer++) {
      const base = horizon + layer * h * 0.1;
      let d = `M0 ${h} L0 ${base.toFixed(0)}`;
      const steps = 6 + layer * 2;
      for (let i = 1; i <= steps; i++) {
        d += ` L${((w / steps) * i).toFixed(0)} ${(base - r(0, h * (0.18 - layer * 0.04))).toFixed(0)}`;
      }
      d += ` L${w} ${h} Z`;
      const fill = layer === 0 ? a3 : layer === 1 ? a1 : p.bg[0];
      parts.push(`<path d="${d}" fill="${fill}" opacity="${(0.55 + layer * 0.2).toFixed(2)}" filter="url(#soft)"/>`);
    }
  }
  if (style === 'orbits') {
    const cx = w * r(0.35, 0.65);
    const cy = h * r(0.35, 0.65);
    parts.push(`<circle cx="${cx}" cy="${cy}" r="${Math.min(w, h) * 0.5}" fill="url(#glow)" opacity="0.5"/>`);
    for (let i = 1; i <= 5; i++) {
      const rr = Math.min(w, h) * 0.08 * i;
      parts.push(`<circle cx="${cx}" cy="${cy}" r="${rr}" fill="none" stroke="${p.ink}" stroke-opacity="0.25" stroke-width="${Math.max(1, w / 500)}"/>`);
      const ang = r(0, Math.PI * 2);
      parts.push(`<circle cx="${cx + Math.cos(ang) * rr}" cy="${cy + Math.sin(ang) * rr}" r="${Math.min(w, h) * r(0.01, 0.035)}" fill="${pick()}"/>`);
    }
    for (let i = 0; i < 60; i++) {
      parts.push(`<circle cx="${r(0, w)}" cy="${r(0, h)}" r="${r(0.5, 2.2) * (w / 800)}" fill="${p.ink}" opacity="${r(0.3, 0.9).toFixed(2)}"/>`);
    }
  }
  if (style === 'grid') {
    const cols = 6 + Math.floor(rand() * 4);
    const cell = w / cols;
    const rows = Math.ceil(h / cell);
    for (let y = 0; y < rows; y++) {
      for (let x = 0; x < cols; x++) {
        if (rand() < 0.55) continue;
        const shape = rand();
        const px = x * cell;
        const py = y * cell;
        const fill = pick();
        if (shape < 0.4) parts.push(`<rect x="${px + cell * 0.1}" y="${py + cell * 0.1}" width="${cell * 0.8}" height="${cell * 0.8}" rx="${cell * 0.18}" fill="${fill}" opacity="0.85"/>`);
        else if (shape < 0.75) parts.push(`<circle cx="${px + cell / 2}" cy="${py + cell / 2}" r="${cell * 0.38}" fill="${fill}" opacity="0.85"/>`);
        else parts.push(`<path d="M${px + cell * 0.1} ${py + cell * 0.9} L${px + cell / 2} ${py + cell * 0.1} L${px + cell * 0.9} ${py + cell * 0.9} Z" fill="${fill}" opacity="0.85"/>`);
      }
    }
  }
  if (style === 'waves') {
    for (let i = 0; i < 6; i++) {
      const y0 = (h / 7) * (i + 1);
      const amp = h * r(0.03, 0.08);
      const d = `M0 ${y0} C ${w * 0.25} ${y0 - amp}, ${w * 0.5} ${y0 + amp}, ${w * 0.75} ${y0 - amp / 2} S ${w} ${y0 + amp}, ${w} ${y0} L${w} ${h} L0 ${h} Z`;
      parts.push(`<path d="${d}" fill="${p.accents[i % 3]}" opacity="${(0.18 + i * 0.08).toFixed(2)}"/>`);
    }
  }

  if (style === 'cover') {
    // A book jacket: a frame, the title in a serif, and the author underneath.
    const pad = w * 0.08;
    parts.push(`<rect x="${pad / 2}" y="${pad / 2}" width="${w - pad}" height="${h - pad}" fill="none" stroke="${p.ink}" stroke-opacity="0.55" stroke-width="${w / 160}"/>`);
    const lines = wrap(spec.title ?? '', 14);
    const size = Math.round(w / (lines.some((l) => l.length > 11) ? 9.5 : 8));
    const top = h * 0.2;
    lines.forEach((line, i) => {
      parts.push(
        `<text x="${w / 2}" y="${top + i * size * 1.15}" text-anchor="middle" font-family="DejaVu Serif, serif" font-weight="bold" font-size="${size}" fill="${p.ink}">${esc(line)}</text>`,
      );
    });
    parts.push(`<rect x="${w * 0.4}" y="${top + lines.length * size * 1.15}" width="${w * 0.2}" height="${w / 120}" fill="${a1}"/>`);
    if (spec.subtitle) {
      parts.push(
        `<text x="${w / 2}" y="${h * 0.88}" text-anchor="middle" font-family="Inter, DejaVu Sans, sans-serif" font-size="${Math.round(w / 22)}" letter-spacing="${w / 200}" fill="${p.ink}" opacity="0.9">${esc(spec.subtitle.toUpperCase())}</text>`,
      );
    }
  }
  if (style === 'avatar' && spec.title) {
    parts.push(
      `<text x="${w / 2}" y="${h / 2 + w * 0.13}" text-anchor="middle" font-family="Inter, DejaVu Sans, sans-serif" font-weight="bold" font-size="${Math.round(w * 0.38)}" fill="${p.ink}">${esc(spec.title)}</text>`,
    );
  }

  return `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}"><defs>${defs}</defs>${parts.join('')}</svg>`;
}

export async function renderImage(spec: ImageSpec, format: 'jpeg' | 'webp' | 'png' = 'jpeg'): Promise<Buffer> {
  const img = sharp(Buffer.from(svgFor(spec)));
  if (format === 'webp') return img.webp({ quality: 82 }).toBuffer();
  if (format === 'png') return img.png().toBuffer();
  return img.jpeg({ quality: 84, mozjpeg: true }).toBuffer();
}
