#!/usr/bin/env node
/**
 * Generates RMexcHange's library card and icon, in the look of its existing banner and logo
 * (public/images/games/banners/rmexchange.webp, public/images/games/logos/rmexchange.webp): a dark trading screen,
 * green and red candles, the two-candle mark.
 *
 *   public/images/games/rmexchange.webp        card  1600×2400 (2:3), opaque
 *   public/images/games/icons/rmexchange.webp  icon  1024×1024, opaque
 *
 * Everything is original vector artwork drawn here; the only third-party input is the OFL font Archivo from
 * components/shared/game-fonts/. See docs/game-art-credits.md.
 *
 * Pipeline: SVG → an HTML page in a temp dir (font via file:// URL) → headless Chromium (Playwright) at 2× →
 * sharp (Lanczos down to the exact size) → WebP. Deterministic: the price walk comes from a seeded PRNG.
 *
 *   node scripts/game-art/rmexchange.mjs                 # both, into public/
 *   node scripts/game-art/rmexchange.mjs --only icon     # a subset
 *   node scripts/game-art/rmexchange.mjs --preview <dir> # also write PNG previews there
 *
 * Then regenerate the image variants: `pnpm images:variants`.
 */
import { mkdirSync, mkdtempSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { chromium } from 'playwright';
import sharp from 'sharp';

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(HERE, '..', '..');
const GAME_FONTS = join(ROOT, 'components', 'shared', 'game-fonts');
const OUT = join(ROOT, 'public', 'images', 'games');

// Sampled from the shipped banner and logo.
const C = {
  bg: '#0b0d11',
  grid: '#181a1e',
  volume: '#23272d',
  up: '#3fb16b',
  down: '#f1565a',
  ink: '#eef2f5',
  muted: '#8a929c',
};

const FONT_CSS = `
@font-face{font-family:'Archivo';src:url('${pathToFileURL(join(GAME_FONTS, 'Archivo', 'Archivo-wdth-wght.woff2')).href}') format('woff2');font-weight:100 900;font-stretch:62% 125%}`;
const FONT_CHECKS = ["600 40px 'Archivo'"];

function prng(seed) {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** A seeded OHLC walk with an upward drift: `n` candles, prices in arbitrary units. */
function walk(n, seed, drift = 0.35) {
  const r = prng(seed);
  const out = [];
  let price = 100;
  for (let i = 0; i < n; i++) {
    const open = price;
    // A gentle wave on top of the drift so the trend breathes, as the banner's does.
    const close = open + drift + Math.sin(i / 7) * 0.9 + (r() - 0.5) * 3.2;
    const high = Math.max(open, close) + r() * 1.6;
    const low = Math.min(open, close) - r() * 1.6;
    out.push({ open, close, high, low, vol: 0.25 + r() * 0.75 });
    price = close;
  }
  return out;
}

/** Candles from `walk()` laid into the box (x, y, w, h). */
function candles(series, x, y, w, h, { body = 0.62, wick = 0.14, opacity = 1 } = {}) {
  const lo = Math.min(...series.map((c) => c.low));
  const hi = Math.max(...series.map((c) => c.high));
  const step = w / series.length;
  const py = (p) => y + h - ((p - lo) / (hi - lo)) * h;
  let out = `<g opacity="${opacity}">`;
  series.forEach((c, i) => {
    const cx = x + step * (i + 0.5);
    const fill = c.close >= c.open ? C.up : C.down;
    const top = py(Math.max(c.open, c.close));
    const bh = Math.max(step * 0.12, py(Math.min(c.open, c.close)) - top);
    out += `<rect x="${(cx - (step * wick) / 2).toFixed(1)}" y="${py(c.high).toFixed(1)}" width="${(step * wick).toFixed(1)}" height="${(py(c.low) - py(c.high)).toFixed(1)}" fill="${fill}"/>`;
    out += `<rect x="${(cx - (step * body) / 2).toFixed(1)}" y="${top.toFixed(1)}" width="${(step * body).toFixed(1)}" height="${bh.toFixed(1)}" fill="${fill}"/>`;
  });
  return { svg: `${out}</g>`, lastY: py(series[series.length - 1].close) };
}

function volumes(series, x, y, w, h) {
  const step = w / series.length;
  return series
    .map((c, i) => {
      const bh = c.vol * h;
      return `<rect x="${(x + step * (i + 0.19)).toFixed(1)}" y="${(y + h - bh).toFixed(1)}" width="${(step * 0.62).toFixed(1)}" height="${bh.toFixed(1)}" fill="${C.volume}"/>`;
    })
    .join('');
}

function gridLines(w, h, step) {
  let out = '';
  for (let y = step; y < h; y += step) out += `<rect x="0" y="${y}" width="${w}" height="2" fill="${C.grid}"/>`;
  return out;
}

/** The logo's two-candle mark: a green candle then a lower red one, `s` = body width (2.85s wide, 7.5s tall). */
function mark(x, y, s) {
  const wick = s * 0.22;
  const g = { x, top: y, bodyTop: y + s * 1.3, bodyH: s * 4.1, bottom: y + s * 6.7 };
  const r = { x: x + s * 1.85, top: y + s * 0.9, bodyTop: y + s * 2.1, bodyH: s * 4.1, bottom: y + s * 7.5 };
  const one = (c, fill) =>
    `<rect x="${c.x + (s - wick) / 2}" y="${c.top}" width="${wick}" height="${c.bottom - c.top}" rx="${wick / 2}" fill="${fill}"/>` +
    `<rect x="${c.x}" y="${c.bodyTop}" width="${s}" height="${c.bodyH}" rx="${s * 0.08}" fill="${fill}"/>`;
  return one(g, C.up) + one(r, C.down);
}

function cardSvg() {
  const W = 1600;
  const H = 2400;
  const series = walk(46, 20261204);
  const chart = candles(series, 90, 260, 1420, 1080);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}">
  <defs>
    <linearGradient id="fade" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="${C.bg}" stop-opacity="0"/><stop offset="1" stop-color="${C.bg}"/>
    </linearGradient>
    <radialGradient id="glow" cx="50%" cy="30%" r="60%">
      <stop offset="0" stop-color="${C.up}" stop-opacity="0.10"/><stop offset="1" stop-color="${C.up}" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <rect width="${W}" height="${H}" fill="${C.bg}"/>
  <rect width="${W}" height="${H}" fill="url(#glow)"/>
  ${gridLines(W, H, 160)}
  ${chart.svg}
  <rect x="0" y="${chart.lastY - 1}" width="${W}" height="2" fill="${C.up}" opacity="0.5" stroke-dasharray="8 8"/>
  ${volumes(series, 90, 1380, 1420, 220)}
  <rect x="0" y="1300" width="${W}" height="420" fill="url(#fade)"/>
  ${mark(W / 2 - (2.85 * 50) / 2, 1660, 50)}
  <text x="${W / 2}" y="2230" text-anchor="middle" font-family="Archivo" font-weight="600" font-size="250"
    letter-spacing="-6" fill="${C.ink}" textLength="1400" lengthAdjust="spacingAndGlyphs">RMexcHange</text>
</svg>`;
}

function iconSvg() {
  const S = 1024;
  const series = walk(22, 7, 0.6);
  const back = candles(series, 40, 120, 944, 520, { opacity: 0.22 });
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${S}" height="${S}" viewBox="0 0 ${S} ${S}">
  <defs><radialGradient id="glow" cx="50%" cy="50%" r="55%">
    <stop offset="0" stop-color="#1b2028"/><stop offset="1" stop-color="${C.bg}"/>
  </radialGradient></defs>
  <rect width="${S}" height="${S}" fill="url(#glow)"/>
  ${gridLines(S, S, 128)}
  ${back.svg}
  ${mark(S / 2 - (2.85 * 100) / 2, (S - 750) / 2, 100)}
</svg>`;
}

const PIECES = {
  card: { svg: cardSvg, w: 1600, h: 2400, out: 'rmexchange.webp', q: 84 },
  icon: { svg: iconSvg, w: 1024, h: 1024, out: 'icons/rmexchange.webp', q: 86 },
};

function arg(name) {
  const i = process.argv.indexOf(name);
  return i >= 0 ? process.argv[i + 1] : undefined;
}

async function main() {
  const only = arg('--only')?.split(',') ?? Object.keys(PIECES);
  const preview = arg('--preview');
  if (preview) mkdirSync(preview, { recursive: true });
  const tmp = mkdtempSync(join(tmpdir(), 'rmexchange-art-'));
  const executablePath = arg('--chromium') || process.env.PW_CHROMIUM || undefined;
  const browser = await chromium.launch(executablePath ? { executablePath } : {});
  try {
    for (const key of only) {
      const p = PIECES[key];
      if (!p) throw new Error(`unknown piece: ${key}`);
      const html = `<!doctype html><html><head><meta charset="utf-8"><style>${FONT_CSS}
        html,body{margin:0;padding:0;background:${C.bg}}svg{display:block}</style></head>
        <body>${p.svg()}</body></html>`;
      const file = join(tmp, `${key}.html`);
      writeFileSync(file, html);
      const page = await browser.newPage({ viewport: { width: p.w, height: p.h }, deviceScaleFactor: 2 });
      await page.goto(pathToFileURL(file).href);
      await page.evaluate((checks) => Promise.all(checks.map((c) => document.fonts.load(c))), FONT_CHECKS);
      await page.evaluate(() => document.fonts.ready);
      const missing = await page.evaluate((checks) => checks.filter((c) => !document.fonts.check(c)), FONT_CHECKS);
      if (missing.length) throw new Error(`fonts not loaded: ${missing.join(', ')}`);
      const png = await page.screenshot({ clip: { x: 0, y: 0, width: p.w, height: p.h } });
      await page.close();
      const img = sharp(png).resize(p.w, p.h, { kernel: 'lanczos3' }).flatten({ background: C.bg });
      if (preview) await img.clone().png().toFile(join(preview, `${key}.png`));
      const out = join(OUT, p.out);
      mkdirSync(dirname(out), { recursive: true });
      await img.webp({ quality: p.q }).toFile(out);
      console.log(`${p.out}  ${p.w}×${p.h}  ${(statSync(out).size / 1024).toFixed(0)} KB`);
    }
  } finally {
    await browser.close();
    rmSync(tmp, { recursive: true, force: true });
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
