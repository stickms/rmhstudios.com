#!/usr/bin/env node
/**
 * The art for the names of 2026-12-22: RMH Box, RMH Code, RMH Tube, RMH Calculator, RMH Dungeons & Finders, and RMH TF2
 * Hub's three titles (TF2 HUD Editor, TF2 Loadout Previewer, Team Fortress 2).
 *
 * Two kinds of output:
 *   - Relettered: the shipped card with its old title taken out and the new one set in the same face, size and colour.
 *     Only lettering changes; every picture on those cards is the pixel it was. The originals are read from git at
 *     BASE, so a second run starts from them and not from its own output.
 *   - Drawn: the wordmark logos, all of RMH Dungeons & Finders, and the loadout and Team Fortress 2 art. Original
 *     vector work in the TF2 card's red and blue poster style, with no Valve art, logo or screenshot.
 *
 * Third-party input is OFL fonts only: Unbounded and Holtwood One SC (scripts/game-art/fonts/), and Titan One,
 * Limelight, Cinzel, Teko and IBM Plex Mono (components/shared/game-fonts/). See docs/game-art-credits.md.
 *
 *   node scripts/game-art/renames-2026-12.mjs                  # everything, into public/images/games
 *   node scripts/game-art/renames-2026-12.mjs --only logos/    # the outputs whose path contains this
 *
 * Then regenerate the image variants: `pnpm images:variants`.
 */
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { chromium } from 'playwright';
import sharp from 'sharp';

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(HERE, '..', '..');
const OUT = join(ROOT, 'public', 'images', 'games');
/** The last commit whose cards carry the old names. */
const BASE = '545bc2a6e0c82773d0ba206700b5d15dca494e0b';
const only = process.argv.includes('--only') ? process.argv[process.argv.indexOf('--only') + 1] : '';

const shared = (...p) => pathToFileURL(join(ROOT, 'components', 'shared', 'game-fonts', ...p)).href;
const vendored = (...p) => pathToFileURL(join(HERE, 'fonts', ...p)).href;
const face = (name, url, weight = '400') =>
  `@font-face{font-family:'${name}';src:url('${url}') format('woff2');font-weight:${weight}}`;
const FONTS = [
  face('Unbounded', vendored('Unbounded', 'unbounded-latin-800-normal.woff2'), '800'),
  face('Holtwood', vendored('HoltwoodOneSC', 'holtwood-one-sc-latin-400-normal.woff2')),
  face('Titan', shared('TitanOne', 'TitanOne-Regular.woff2')),
  face('Limelight', shared('Limelight', 'Limelight-Regular.woff2')),
  face('Cinzel', shared('Cinzel', 'Cinzel-Variable.woff2'), '400 900'),
  face('Teko', shared('Teko', 'Teko-Variable.woff2'), '300 700'),
  face('Plex', shared('IBMPlexMono', 'IBMPlexMono-Medium.woff2')),
].join('\n');

const original = (path) =>
  execFileSync('git', ['show', `${BASE}:public/images/games/${path}`], { cwd: ROOT, maxBuffer: 64 * 1024 * 1024 });

/* ─── Taking the old lettering out ────────────────────────────────────────────────────────────────────────────── */

/**
 * Fill the lettering inside each box from what surrounds it. `is(r, g, b)` names a letter's pixels; they are grown by
 * `grow` and solved as a smooth surface from the pixels around them (Laplace), then given back the picture's own grain
 * from `grain` pixels to the side. The new title covers nearly all of it.
 */
async function withoutText(path, boxes) {
  const { data, info } = await sharp(original(path)).removeAlpha().raw().toBuffer({ resolveWithObject: true });
  const { width: W } = info;
  for (const { x, y, w, h, is, grow = 8 } of boxes) {
    const hit = new Uint8Array(w * h);
    for (let j = 0; j < h; j++) {
      for (let i = 0; i < w; i++) {
        const o = ((y + j) * W + x + i) * 3;
        if (is(data[o], data[o + 1], data[o + 2])) hit[j * w + i] = 1;
      }
    }
    const mask = new Uint8Array(w * h);
    for (let j = 0; j < h; j++) {
      for (let i = 0; i < w; i++) {
        if (!hit[j * w + i]) continue;
        for (let b = Math.max(1, j - grow); b <= Math.min(h - 2, j + grow); b++)
          mask.fill(1, b * w + Math.max(1, i - grow), b * w + Math.min(w - 2, i + grow) + 1);
      }
    }
    for (let c = 0; c < 3; c++) {
      const v = new Float32Array(w * h);
      for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) v[j * w + i] = data[((y + j) * W + x + i) * 3 + c];
      // Start each run from the straight line between its two ends, so the solve only has to smooth it.
      for (let j = 0; j < h; j++) {
        for (let i = 0; i < w; i++) {
          if (!mask[j * w + i]) continue;
          let e = i;
          while (mask[j * w + e]) e++;
          const a = v[j * w + i - 1];
          const b = v[j * w + e];
          for (let k = i; k < e; k++) v[j * w + k] = a + ((b - a) * (k - i + 1)) / (e - i + 1);
          i = e;
        }
      }
      for (let n = 0; n < 600; n++) {
        for (let j = 1; j < h - 1; j++) {
          for (let i = 1; i < w - 1; i++) {
            const o = j * w + i;
            if (mask[o]) v[o] += 1.7 * ((v[o - 1] + v[o + 1] + v[o - w] + v[o + w]) / 4 - v[o]);
          }
        }
      }
      let seed = 7;
      for (let j = 0; j < h; j++) {
        for (let i = 0; i < w; i++) {
          if (!mask[j * w + i]) continue;
          seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff;
          const grain = ((seed >> 16) % 9) - 4;
          data[((y + j) * W + x + i) * 3 + c] = Math.max(0, Math.min(255, Math.round(v[j * w + i] + grain)));
        }
      }
    }
  }
  return sharp(data, { raw: info }).png().toBuffer();
}

/* ─── Drawing ─────────────────────────────────────────────────────────────────────────────────────────────────── */

const at = (x, y, style, text) => `<div style="position:absolute;left:${x}px;top:${y}px;white-space:nowrap;${style}">${text}</div>`;
const mid = (y, style, text) => `<div style="position:absolute;left:0;right:0;top:${y}px;text-align:center;white-space:nowrap;${style}">${text}</div>`;
/** A letter with an outline drawn outside it. */
const outlined = (px, colour) => `-webkit-text-stroke:${px * 2}px ${colour};paint-order:stroke fill;`;
/** A solid extrusion: one hard shadow per step. */
const extrude = (n, dx, dy, colour) =>
  Array.from({ length: n }, (_, i) => `${dx * (i + 1)}px ${dy * (i + 1)}px 0 ${colour}`).join(',');

const T = { cream: '#f0e4c0', dark: '#1d1512', red: '#b8383b', redDeep: '#7c1f24', blue: '#5885a2', blueDeep: '#26475f', gold: '#e6b34a' };

const GRAIN = `<svg width="100%" height="100%" style="position:absolute;inset:0;mix-blend-mode:overlay;opacity:.34"><filter id="g"><feTurbulence type="fractalNoise" baseFrequency=".8" numOctaves="3" seed="4"/><feColorMatrix type="saturate" values="0"/></filter><rect width="100%" height="100%" filter="url(#g)"/></svg>`;

/** The red and blue sunburst both TF2 posters stand on. `cx`,`cy` is where the rays meet; `split` is the seam's lean. */
function sunburst(W, H, cx, cy, { left = [T.red, T.redDeep], right = [T.blue, T.blueDeep] } = {}) {
  const R = Math.hypot(W, H);
  const rays = [];
  const N = 44;
  for (let i = 0; i < N; i += 2) {
    const a = (i / N) * Math.PI * 2 - Math.PI / 2;
    const b = ((i + 1) / N) * Math.PI * 2 - Math.PI / 2;
    rays.push(`M${cx},${cy}L${cx + Math.cos(a) * R},${cy + Math.sin(a) * R}L${cx + Math.cos(b) * R},${cy + Math.sin(b) * R}Z`);
  }
  const lean = H * 0.12;
  return `<svg width="${W}" height="${H}" style="position:absolute;inset:0">
  <defs>
    <radialGradient id="l" gradientUnits="userSpaceOnUse" cx="${cx}" cy="${cy}" r="${R * 0.75}"><stop offset="0" stop-color="${left[0]}"/><stop offset="1" stop-color="${left[1]}"/></radialGradient>
    <radialGradient id="r" gradientUnits="userSpaceOnUse" cx="${cx}" cy="${cy}" r="${R * 0.75}"><stop offset="0" stop-color="${right[0]}"/><stop offset="1" stop-color="${right[1]}"/></radialGradient>
    <radialGradient id="v" gradientUnits="userSpaceOnUse" cx="${cx}" cy="${cy}" r="${R * 0.72}"><stop offset=".45" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#0c0706" stop-opacity=".78"/></radialGradient>
    <pattern id="dots" width="14" height="14" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><circle cx="7" cy="7" r="2.6" fill="#120b0a" opacity=".3"/></pattern>
  </defs>
  <rect width="${W}" height="${H}" fill="url(#r)"/>
  <path d="M0,0H${cx - lean}L${cx + lean},${H}H0Z" fill="url(#l)"/>
  <path d="${rays.join('')}" fill="#fff3d6" opacity=".1"/>
  <rect width="${W}" height="${H}" fill="url(#dots)"/>
  <rect width="${W}" height="${H}" fill="url(#v)"/>
</svg>`;
}

/** The HUD plate the TF2 card is built from: a dark box with a cream line. */
const plate = (x, y, w, h, inner, r = 30) =>
  `<div style="position:absolute;left:${x}px;top:${y}px;width:${w}px;height:${h}px;box-sizing:border-box;border:6px solid ${T.cream};border-radius:${r}px;background:#241a16;box-shadow:0 10px 24px rgba(0,0,0,.45);display:flex;flex-direction:column;align-items:center;justify-content:center;color:${T.cream};font-family:Teko;line-height:1">${inner}</div>`;
const icon = (d, s = 84) =>
  `<svg width="${s}" height="${s}" viewBox="0 0 48 48" fill="none" stroke="${T.cream}" stroke-width="3" stroke-linecap="round" stroke-linejoin="round">${d}</svg>`;
const tiles = (y, list) =>
  list
    .map(([label, d], i) =>
      plate(80 + i * 292, y, 268, 222, `${icon(d)}<div style="font-size:50px;font-weight:600;letter-spacing:.08em;margin-top:12px">${label}</div>`),
    )
    .join('');

/** The sight that frames each poster's subject, centred on (x, y). */
function ring(x, y, r, inner) {
  const ticks = [0, 90, 180, 270]
    .map((a) => `<g transform="rotate(${a} ${x} ${y})"><rect x="${x - 11}" y="${y - r - 74}" width="22" height="96" rx="8" fill="${T.dark}"/><rect x="${x - 5}" y="${y - r - 68}" width="10" height="84" rx="4" fill="${T.cream}"/></g>`)
    .join('');
  return `<clipPath id="ring"><circle cx="${x}" cy="${y}" r="${r}"/></clipPath>
  <g clip-path="url(#ring)"><rect x="${x - r}" y="${y - r}" width="${r}" height="${r * 2}" fill="#eaa792"/><rect x="${x}" y="${y - r}" width="${r}" height="${r * 2}" fill="#b9d3e6"/>${inner}</g>
  <circle cx="${x}" cy="${y}" r="${r}" fill="none" stroke="${T.dark}" stroke-width="44"/><circle cx="${x}" cy="${y}" r="${r}" fill="none" stroke="${T.cream}" stroke-width="16"/>${ticks}`;
}

/** Team Fortress 2: a rocket on its way up and to the right, on its own trail. Drawn around (0, 0), about 900 across. */
const ROCKET = `
  <g fill="${T.cream}" stroke="${T.dark}" stroke-width="18">
    <circle cx="-330" cy="250" r="150"/><circle cx="-210" cy="330" r="120"/><circle cx="-400" cy="110" r="110"/><circle cx="-220" cy="170" r="110"/>
  </g>
  <g fill="${T.cream}"><circle cx="-330" cy="250" r="140"/><circle cx="-210" cy="320" r="106"/><circle cx="-390" cy="120" r="96"/><circle cx="-220" cy="180" r="106"/></g>
  <g transform="rotate(45)" stroke="${T.dark}" stroke-width="18" stroke-linejoin="round">
    <path d="M-70,190L0,360L70,190Z" fill="${T.gold}"/><path d="M-32,190L0,290L32,190Z" fill="#fff3d6" stroke="none"/>
    <path d="M-96,70L-190,220L-84,186Z" fill="${T.redDeep}"/><path d="M96,70L190,220L84,186Z" fill="${T.redDeep}"/>
    <path d="M-100,196V-150Q-92,-300 0,-400Q92,-300 100,-150V196Z" fill="${T.red}"/>
    <path d="M10,190V-370Q80,-285 91,-150V190Z" fill="#000" opacity=".2" stroke="none"/>
    <path d="M-100,-120H100V-60H-100Z" fill="${T.cream}"/><path d="M-100,110H100V160H-100Z" fill="${T.cream}"/>
  </g>`;

/** The loadout previewer: a hatter's block wearing a top hat, under an unusual effect. Drawn around (0, 0). */
const HAT = `
  <g fill="${T.gold}" stroke="${T.dark}" stroke-width="10" stroke-linejoin="round">
    ${[[-330, -150, 1], [320, -210, 1.25], [-250, -340, 0.8], [310, 90, 0.7], [-350, 60, 0.65], [120, -400, 0.6]]
      .map(([x, y, s]) => `<path transform="translate(${x} ${y}) scale(${s})" d="M0,-62L15,-16L62,0L15,16L0,62L-15,16L-62,0L-15,-16Z"/>`)
      .join('')}
  </g>
  <g stroke="${T.dark}" stroke-width="18" stroke-linejoin="round">
    <path d="M-52,300H52V470H-52Z" fill="#8a5a35"/><path d="M-190,440Q0,380 190,440V520H-190Z" fill="#6d4528"/>
    <path d="M-150,-20Q-168,150 -96,262Q0,348 96,262Q168,150 150,-20Z" fill="#d9a066"/>
    <path d="M14,-20V312Q60,300 90,262Q158,150 142,-20Z" fill="#000" opacity=".14" stroke="none"/>
    <path d="M-160,-40L-186,-330Q0,-392 186,-330L160,-40Z" fill="#2f2a33"/>
    <path d="M20,-40L30,-358Q110,-352 176,-324L152,-40Z" fill="#fff" opacity=".07" stroke="none"/>
    <path d="M-168,-128Q0,-84 168,-128L160,-40Q0,4 -160,-40Z" fill="${T.red}"/>
    <path d="M-300,-54Q0,56 300,-54Q306,-6 210,24Q0,84 -210,24Q-306,-6 -300,-54Z" fill="#2f2a33"/>
  </g>`;

/** The d20 of RMH Dungeons & Finders, `r` across the corner, centred on (0, 0). */
function d20(r, stroke = r * 0.045) {
  const p = (a, k = 1) => [Math.cos((a * Math.PI) / 180) * r * k, Math.sin((a * Math.PI) / 180) * r * k].map((n) => n.toFixed(1)).join(',');
  const o = [-90, -30, 30, 90, 150, 210].map((a) => p(a));
  const i = [-90, 30, 150].map((a) => p(a, 0.6));
  const f = (pts, c) => `<path d="M${pts.join('L')}Z" fill="${c}"/>`;
  return `<g stroke="#f3cfa3" stroke-width="${stroke}" stroke-linejoin="round">
    ${f([o[0], o[1], i[0]], '#a5301f')}${f([o[0], o[5], i[0]], '#8f281a')}${f([o[1], i[0], i[1]], '#8a2518')}${f([o[1], o[2], i[1]], '#72190f')}
    ${f([o[5], i[0], i[2]], '#9a2c1d')}${f([o[5], o[4], i[2]], '#7d2014')}${f([o[2], o[3], i[1]], '#5f140c')}${f([o[4], o[3], i[2]], '#6b180f')}${f([o[3], i[1], i[2]], '#7d2014')}
    ${f(i, '#c0412c')}</g>
    <text y="${r * 0.2}" text-anchor="middle" font-family="Cinzel" font-weight="800" font-size="${r * 0.42}" fill="#fff1dc">20</text>`;
}

/** The dungeon the d20 sits in: graph paper, torchlight from one side, and rooms drawn on the grid. */
function dungeon(W, H, cx, cy, cell) {
  const room = (x, y, w, h) => `<rect x="${x * cell}" y="${y * cell}" width="${w * cell}" height="${h * cell}"/>`;
  const cols = Math.ceil(W / cell);
  const rows = Math.ceil(H / cell);
  let s = 11;
  const rnd = (n) => ((s = (Math.imul(s, 1103515245) + 12345) & 0x7fffffff) >> 12) % n;
  const rooms = [];
  for (let y = 1; y < rows; y += 5) {
    for (let x = 1 + rnd(3); x < cols; x += 6 + rnd(3)) {
      const w = 3 + rnd(3);
      const h = 2 + rnd(3);
      rooms.push(room(x, y, w, h), room(x + w, y + 1, 3, 1), room(x + 1, y + h, 1, 5 - h));
    }
  }
  return `<svg width="${W}" height="${H}" style="position:absolute;inset:0">
  <defs>
    <pattern id="grid" width="${cell}" height="${cell}" patternUnits="userSpaceOnUse"><path d="M${cell},0H0V${cell}" fill="none" stroke="#e8c79a" stroke-opacity=".09" stroke-width="2"/></pattern>
    <radialGradient id="torch" gradientUnits="userSpaceOnUse" cx="${cx}" cy="${cy}" r="${Math.min(W, H) * 0.86}"><stop offset="0" stop-color="#c4541f" stop-opacity=".95"/><stop offset=".45" stop-color="#7a2413" stop-opacity=".7"/><stop offset="1" stop-color="#14100c" stop-opacity="0"/></radialGradient>
  </defs>
  <rect width="${W}" height="${H}" fill="#14100c"/>
  <rect width="${W}" height="${H}" fill="url(#torch)"/>
  <g fill="#000" fill-opacity=".2" stroke="#e8c79a" stroke-opacity=".26" stroke-width="5">${rooms.join('')}</g>
  <rect width="${W}" height="${H}" fill="url(#grid)"/>
  </svg>`;
}
const svg = (W, H, inner) => `<svg width="${W}" height="${H}" style="position:absolute;inset:0">${inner}</svg>`;

const holt = (size, extra = '') => `font-family:Holtwood;font-size:${size}px;line-height:1;color:${T.cream};${extra}`;
const gradientText = (g) => `background:${g};-webkit-background-clip:text;background-clip:text;color:transparent;`;

/** A wordmark: the lettering alone on nothing, trimmed to its own edges and set 1024 wide. `mark` stands before it. */
const wordmark = (inner) => ({ w: 4000, h: 1000, trim: true, html: () => `<div style="position:absolute;left:120px;top:120px;white-space:nowrap;display:flex;align-items:center">${inner}</div>` });
/** Lettering with its fill over its outline: two copies, because a clipped gradient cannot also be stroked outside. */
const letters = (text, style, fill, back, coloured = text) =>
  `<span style="position:relative;display:inline-block;${style}"><span style="${back}">${text}</span><span style="position:absolute;left:0;top:0;${fill}">${coloured}</span></span>`;

const tf2Mark = (line1, line2, size1, size2) => {
  const back = `color:${T.dark};${outlined(20, T.dark)}text-shadow:-12px 12px 0 ${T.red},12px 14px 0 ${T.blue};`;
  const line = (t, s) => `<div>${letters(t, `font-family:Holtwood;font-size:${s}px;line-height:1.12`, `color:${T.cream}`, back)}</div>`;
  return wordmark(`<div style="text-align:center">${line(line1, size1)}${line(line2, size2)}</div>`);
};

const OUTPUTS = {
  /* RMH Box */
  'rmhbox.webp': {
    w: 535, h: 803, dpr: 2, q: 90,
    bg: () => withoutText('rmhbox.webp', [{ x: 30, y: 540, w: 475, h: 125, is: (r, g, b) => b > 60, grow: 6 }]),
    html: () => mid(556, `font-family:Titan;font-size:98px;line-height:1;color:#1f7bf6;letter-spacing:-.01em`, 'RMH Box'),
  },
  'logos/rmhbox.webp': wordmark(
    letters(
      'RMH Box',
      'font-family:Titan;font-size:420px;line-height:1.1',
      'color:#fff',
      `color:#2b0f73;${outlined(34, '#2b0f73')}text-shadow:0 26px 0 #2b0f73;`,
      'RMH <span style="color:#ffd83a">Box</span>',
    ),
  ),

  /* RMH Code */
  'rmhcode.webp': {
    w: 800, h: 1200, dpr: 2, q: 90,
    bg: () => withoutText('rmhcode.webp', [{ x: 130, y: 44, w: 520, h: 110, is: (r, g, b) => r > 120 || g > 130, grow: 5 }]),
    html: () => mid(66, 'font-family:Unbounded;font-weight:800;font-size:62px;line-height:1;color:#fff;letter-spacing:-.03em;text-shadow:0 3px 14px rgba(0,8,30,.7)', `${playMark(54, '#7be8ff', '#1fa84e')}RMH Code`),
  },
  'logos/rmhcode.webp': wordmark(
    `${playMark(330, '#9ff0ff', '#1fa84e', '#04122e')}${letters('RMH Code', 'font-family:Unbounded;font-weight:800;font-size:300px;line-height:1.2;letter-spacing:-.04em;margin-left:30px', gradientText('linear-gradient(#f2fcff 15%,#6fc4ff 85%)'), `color:#04122e;${outlined(20, '#04122e')}text-shadow:10px 16px 0 #1d5fe0;`)}`,
  ),

  /* RMH Tube */
  'rmhtube.webp': {
    w: 1600, h: 2400, q: 88,
    bg: () => withoutText('rmhtube.webp', [{ x: 210, y: 140, w: 1170, h: 240, is: (r) => r > 70, grow: 12 }]),
    html: () => mid(158, `font-family:Limelight;font-size:206px;line-height:1;color:#fbeeda;text-shadow:${extrude(8, 3, 3, '#e0202b')},${extrude(12, 3.4, 3.4, '#8f0f18')}`, 'RMH Tube'),
  },
  'logos/rmhtube.webp': wordmark(
    `<span style="font-family:Limelight;font-size:420px;line-height:1.1;color:#fbeeda;text-shadow:${extrude(14, 3, 3, '#e0202b')},${extrude(22, 3, 3, '#7d0c14')}">RMH Tube</span>`,
  ),

  /* RMH Calculator */
  'rmhcalculator.webp': {
    w: 1600, h: 2400, q: 88,
    bg: () => withoutText('rmhcalculator.webp', [{ x: 100, y: 105, w: 1410, h: 145, is: (r, g, b) => r > 150 || (r < 62 && b < 150), grow: 9 }]),
    html: () => mid(121, 'font-family:Unbounded;font-weight:800;font-size:141px;line-height:1;letter-spacing:-.045em;color:#fff5e2;text-shadow:0 8px 0 #1b1a86', '<span style="color:#ff8a2b">RMH</span> Calculator'),
  },
  'logos/rmhcalculator.webp': wordmark(
    `<div>${letters('RMH Calculator', 'font-family:Unbounded;font-weight:800;font-size:270px;line-height:1.2;letter-spacing:-.045em', 'color:#fff5e2', `color:#0f1057;${outlined(22, '#0f1057')}text-shadow:0 16px 0 #0f1057;`, '<span style="color:#ff8a2b">RMH</span> Calculator')}<div style="height:26px;margin:44px 10px 0;border-radius:13px;background:repeating-linear-gradient(90deg,#b9d79a 0 26px,#0f1057 26px 56px);border:10px solid #0f1057"></div></div>`,
  ),

  /* RMH Dungeons & Finders */
  'rmhcharacters.webp': {
    w: 1600, h: 2400, q: 88,
    html: () => `${dungeon(1600, 2400, 800, 900, 80)}${svg(1600, 2400, `<ellipse cx="800" cy="1430" rx="420" ry="46" fill="#000" opacity=".45"/><g transform="translate(800 860)">${d20(520)}</g>`)}
      ${mid(1560, 'font-family:Cinzel;font-weight:800;font-size:96px;letter-spacing:.34em;text-indent:.34em;line-height:1;color:#f3cfa3', 'RMH')}
      ${mid(1690, 'font-family:Cinzel;font-weight:900;font-size:214px;line-height:1;color:#fff1dc;text-shadow:0 8px 0 #4d120a', 'Dungeons')}
      ${mid(1900, 'font-family:Cinzel;font-weight:900;font-size:214px;line-height:1;color:#ee8b6c;text-shadow:0 8px 0 #4d120a', '&amp; Finders')}
      ${mid(2196, 'font-family:Plex;font-size:46px;letter-spacing:.06em;line-height:1;color:#e8c79a', 'D&amp;D 5e · Pathfinder 2e')}${GRAIN}`,
  },
  'banners/rmhcharacters.webp': {
    w: 3840, h: 1280, q: 86,
    html: () => `${dungeon(3840, 1280, 2760, 600, 80)}${svg(3840, 1280, `<g transform="translate(2760 600) rotate(-8)">${d20(440)}</g>`)}${GRAIN}`,
  },
  'icons/rmhcharacters.webp': {
    w: 1024, h: 1024, q: 90,
    html: () => `${dungeon(1024, 1024, 512, 512, 64)}${svg(1024, 1024, `<g transform="translate(512 512)">${d20(400)}</g>`)}${GRAIN}`,
  },
  'logos/rmhcharacters.webp': wordmark(
    `<svg width="470" height="500" viewBox="-215 -230 430 460">${d20(205, 11)}</svg><div style="margin-left:50px;font-family:Cinzel;font-weight:900;line-height:1.05;filter:drop-shadow(0 8px 0 #3b0d07)"><div style="font-size:80px;letter-spacing:.32em;color:#f3cfa3">RMH</div><div style="font-size:190px;color:#fff1dc">Dungeons</div><div style="font-size:190px;color:#ee8b6c">&amp; Finders</div></div>`,
  ),

  /* TF2 HUD Editor */
  'rmh-tf2-hud.webp': {
    w: 1600, h: 2400, q: 88,
    bg: () =>
      withoutText('rmh-tf2-hud.webp', [
        { x: 660, y: 70, w: 290, h: 90, is: (r, g, b) => r > 190 && g > 180 && b > 120, grow: 9 },
        { x: 180, y: 2006, w: 1240, h: 66, is: (r, g, b) => (r > 180 && g > 165 && b > 110) || r + g + b < 130, grow: 5 },
      ]),
    html: () => `
      ${at(62, 338, `width:1500px;height:276px;border-radius:44px;background:${T.dark}`, '')}
      ${mid(323, holt(268, 'letter-spacing:-.005em'), 'TF2 HUD')}
      ${plate(884, 632, 616, 104, '<div style="font-size:86px;font-weight:700;letter-spacing:.2em;text-indent:.2em;padding-top:10px">EDITOR</div>', 22)}
      ${mid(2010, `font-family:Teko;font-weight:600;font-size:54px;line-height:1;letter-spacing:.13em;color:${T.cream};text-shadow:0 3px 0 ${T.dark}`, 'LIVE PREVIEW · EVERY .RES FILE · READY TO INSTALL')}
      ${tiles(2092, HUD_TILES)}`,
  },
  'banners/rmh-tf2-hud.webp': {
    w: 3840, h: 1280, q: 86,
    bg: () => sharp(original('banners/rmh-tf2-hud.webp')).png().toBuffer(),
    html: () => plate(3250, 206, 552, 90, `<div style="font-size:52px;font-weight:600;letter-spacing:.03em;padding-top:6px"><span style="color:#8ec3ee">Your HUD</span> <span style="opacity:.8">▸</span> <span style="color:#f08a80">Default HUD</span></div>`, 20),
  },
  'logos/rmh-tf2-hud.webp': tf2Mark('TF2 HUD', 'EDITOR', 330, 210),

  /* TF2 Loadout Previewer */
  'rmh-tf2-loadout.webp': {
    w: 1600, h: 2400, q: 88,
    html: () => `${sunburst(1600, 2400, 800, 1280, { left: ['#4f86a8', '#1d3a50'], right: ['#c9873c', '#6d3a18'] })}
      ${svg(1600, 2400, ring(800, 1280, 520, `<g transform="translate(800 1300) scale(1.02)">${HAT}</g>`))}
      ${title('TF2', 110, 250)}${title('LOADOUT', 350, 214)}
      ${plate(430, 590, 740, 108, '<div style="font-size:84px;font-weight:700;letter-spacing:.2em;text-indent:.2em;padding-top:10px">PREVIEWER</div>', 22)}
      ${mid(1946, `font-family:Teko;font-weight:700;font-size:112px;line-height:1;letter-spacing:.05em;color:${T.cream};${outlined(7, T.dark)}`, 'DRESS EVERY CLASS')}
      ${tiles(2096, LOADOUT_TILES)}${GRAIN}`,
  },
  'banners/rmh-tf2-loadout.webp': {
    w: 3840, h: 1280, q: 86,
    html: () => `${sunburst(3840, 1280, 2700, 620, { left: ['#4f86a8', '#1d3a50'], right: ['#c9873c', '#6d3a18'] })}
      ${svg(3840, 1280, ring(2700, 620, 440, `<g transform="translate(2700 630) scale(.86)">${HAT}</g>`))}${GRAIN}`,
  },
  'icons/rmh-tf2-loadout.webp': {
    w: 1024, h: 1024, q: 90,
    html: () => `${sunburst(1024, 1024, 512, 512, { left: ['#4f86a8', '#1d3a50'], right: ['#c9873c', '#6d3a18'] })}
      ${svg(1024, 1024, ring(512, 512, 410, `<g transform="translate(512 530) scale(.8)">${HAT}</g>`))}${GRAIN}`,
  },
  'logos/rmh-tf2-loadout.webp': tf2Mark('TF2 LOADOUT', 'PREVIEWER', 250, 200),

  /* Team Fortress 2 */
  'rmh-tf2.webp': {
    w: 1600, h: 2400, q: 88,
    html: () => `${sunburst(1600, 2400, 800, 1290)}
      ${svg(1600, 2400, ring(800, 1290, 520, `<g transform="translate(850 1250) scale(.98)">${ROCKET}</g>`))}
      ${title('TEAM', 90, 250)}${title('FORTRESS 2', 340, 168)}
      ${plate(80, 1846, 520, 208, '<div style="font-size:190px;font-weight:700;padding-top:22px"><span style="font-size:150px">+</span>200</div>')}
      ${plate(1000, 1846, 520, 208, '<div style="font-size:190px;font-weight:700;padding-top:22px">4<span style="font-size:110px;opacity:.7"> / 20</span></div>')}
      ${mid(2102, `font-family:Teko;font-weight:700;font-size:112px;line-height:1;letter-spacing:.05em;color:${T.cream};${outlined(7, T.dark)}`, 'IN YOUR BROWSER')}
      ${mid(2222, `font-family:Teko;font-weight:600;font-size:56px;line-height:1;letter-spacing:.13em;color:${T.cream};text-shadow:0 3px 0 ${T.dark}`, 'NINE CLASSES · ONLINE · OR AGAINST BOTS')}${GRAIN}`,
  },
  'banners/rmh-tf2.webp': {
    w: 3840, h: 1280, q: 86,
    html: () => `${sunburst(3840, 1280, 2700, 620)}
      ${svg(3840, 1280, ring(2700, 620, 440, `<g transform="translate(2740 590) scale(.84)">${ROCKET}</g>`))}${GRAIN}`,
  },
  'icons/rmh-tf2.webp': {
    w: 1024, h: 1024, q: 90,
    html: () => `${sunburst(1024, 1024, 512, 512)}
      ${svg(1024, 1024, ring(512, 512, 410, `<g transform="translate(548 480) scale(.78)">${ROCKET}</g>`))}${GRAIN}`,
  },
  'logos/rmh-tf2.webp': tf2Mark('TEAM', 'FORTRESS 2', 250, 250),
};

function title(text, y, size) {
  return mid(y, holt(size, `${outlined(22, T.dark)}text-shadow:14px 18px 0 ${T.dark},8px 10px 0 ${T.dark};`), text);
}

/** RMH Code's play glyph: the triangle with the green hill in it. */
function playMark(s, sky, hill, edge = '') {
  const id = `pm${s}`;
  return `<svg width="${s}" height="${s}" viewBox="0 0 100 100" style="vertical-align:-.12em;margin-right:.18em;overflow:visible"><clipPath id="${id}"><path d="M12,8L92,50L12,92Z"/></clipPath>${edge ? `<path d="M12,8L92,50L12,92Z" fill="${edge}" stroke="${edge}" stroke-width="16" stroke-linejoin="round"/>` : ''}<g clip-path="url(#${id})"><rect width="100" height="100" fill="${sky}"/><path d="M0,100V74Q30,48 60,72T100,66V100Z" fill="${hill}"/></g></svg>`;
}

const HUD_TILES = [
  ['HEALTH', '<path d="M18,6h12v12h12v12H30v12H18V30H6V18h12z"/>'],
  ['AMMO', '<path d="M12,42V20q0-10 5-14q5,4 5,14v22zM27,42V20q0-10 5-14q5,4 5,14v22z"/>'],
  ['SCORE', '<path d="M6,40V24h10v16M19,40V10h10v30M32,40V18h10v22M4,42h40"/>'],
  ['CHAT', '<path d="M6,10h36v24H22l-10,8v-8H6z"/>'],
  ['MENUS', '<path d="M6,8h36v32H6zM6,17h36M12,25h14M12,32h20"/>'],
];
const LOADOUT_TILES = [
  ['PRIMARY', '<path d="M4,18h34v6h6v6H30l-3,8h-7l2-8H4z"/>'],
  ['MELEE', '<path d="M30,5q6-2 10,3q3,5-1,9L19,38l-9-9zM10,29l-5,9l5,5l9-5"/>'],
  ['HEAD', '<path d="M9,32q0-20 15-20t15,20M4,33h40v4H4z"/>'],
  ['PAINT', '<path d="M10,14h28v26H10zM10,14q0-6 14-6t14,6q0,5-14,5T10,14M24,27v3"/>'],
  ['UNUSUAL', '<path d="M24,5l5.5,12.5L43,19l-10,9l3,13.500l-12-7l-12,7l3-13.500L5,19l13.500-1.500z"/>'],
];

/* ─── Rendering ───────────────────────────────────────────────────────────────────────────────────────────────── */

const work = mkdtempSync(join(tmpdir(), 'game-art-'));
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH || undefined,
  args: ['--allow-file-access-from-files'],
});
try {
  const jobs = Object.entries(OUTPUTS).filter(([path]) => path.includes(only));
  for (const [path, spec] of jobs) {
    const scale = spec.dpr ?? 1;
    const page = await browser.newPage({ viewport: { width: spec.w, height: spec.h }, deviceScaleFactor: scale });
    const html = join(work, 'page.html');
    writeFileSync(
      html,
      `<!doctype html><meta charset="utf-8"><style>${FONTS}*{margin:0}body{width:${spec.w}px;height:${spec.h}px;overflow:hidden;position:relative}</style>${spec.html()}`,
    );
    await page.goto(pathToFileURL(html).href);
    await page.evaluate(async () => {
      await document.fonts.ready;
      const failed = [...document.fonts].filter((f) => f.status === 'error').map((f) => f.family);
      if (failed.length) throw new Error(`fonts failed to load: ${failed.join(', ')}`);
    });
    let image = sharp(await page.screenshot({ omitBackground: !!(spec.trim || spec.bg) }));
    image = spec.trim ? sharp(await image.trim().png().toBuffer()).resize({ width: 1024 }) : image.resize(spec.w, spec.h);
    // The new lettering goes over the original's own pixels, which are never drawn by the browser.
    if (spec.bg) image = sharp(await spec.bg()).composite([{ input: await image.png().toBuffer() }]);
    if (!spec.trim) image = image.removeAlpha();
    const file = join(OUT, path);
    mkdirSync(dirname(file), { recursive: true });
    const { size, width, height } = await image.webp({ quality: spec.q ?? 92, effort: 6 }).toFile(file);
    console.log(`${path}  ${width}x${height}  ${(size / 1024).toFixed(0)} KB`);
    await page.close();
  }
} finally {
  await browser.close();
  rmSync(work, { recursive: true, force: true });
}
