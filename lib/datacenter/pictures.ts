/**
 * The SVG pictures behind RMH Datacenter's WebGL effects (scripts/gen-datacenter-pictures.ts writes them to
 * public/rmh-datacenter/). Pure string building from the estate's data, so the build script and the staleness test
 * share one source. Node and build only: nothing in the client imports this module.
 */
import { CAMPUSES, PUE_TARGET, type Campus } from './campuses';
import { hallWireframe } from './hall-hull';
import { HALL_RACKS, HALL_ROWS, inletC, thermalBand, type ThermalBand } from './thermal';

const W = 1600;
const H = 900;

/** The site's palette, as literal hex: an SVG drawn as an image cannot read CSS custom properties. */
const INK = {
  nave: '#0c0a0f',
  vault: '#1a1424',
  gilt: '#d4af5a',
  giltHi: '#f3d98b',
  giltLo: '#7d6430',
  stone: '#3a3540',
  stoneHi: '#5b5462',
  stoneLo: '#262229',
  lead: '#0f0c12',
  sapphire: '#3f72d6',
  emerald: '#2fa07a',
  amber: '#e59a2f',
  ruby: '#c93a51',
  amethyst: '#8d5fcc',
} as const;

const BAND_INK: Record<ThermalBand, string> = {
  cool: INK.sapphire,
  warm: INK.emerald,
  hot: INK.amber,
  over: INK.ruby,
};

function glassFor(pue: number): string {
  if (pue <= 1.1) return INK.sapphire;
  if (pue <= PUE_TARGET) return INK.emerald;
  return INK.ruby;
}

/** A pointed (lancet) arch: base corners, springing at `spring`, apex at `top`. */
function lancet(x: number, y: number, w: number, h: number, spring = 0.42): string {
  const sy = y + h * spring;
  // Each side bows outward from the springing and leans in to meet the other at a point, not a dome.
  const rise = sy - y;
  const f = (n: number): string => n.toFixed(1);
  return [
    `M${x},${y + h}`,
    `L${x},${f(sy)}`,
    `C${x},${f(sy - rise * 0.6)} ${f(x + w * 0.3)},${f(y + rise * 0.14)} ${f(x + w / 2)},${y}`,
    `C${f(x + w * 0.7)},${f(y + rise * 0.14)} ${x + w},${f(sy - rise * 0.6)} ${x + w},${f(sy)}`,
    `L${x + w},${y + h}`,
    'Z',
  ].join(' ');
}

function frame(inner: string): string {
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}">` +
    `<defs><radialGradient id="nave" cx="50%" cy="38%" r="75%">` +
    `<stop offset="0" stop-color="${INK.vault}"/><stop offset="1" stop-color="${INK.nave}"/></radialGradient></defs>` +
    `<rect width="${W}" height="${H}" fill="url(#nave)"/>${inner}</svg>\n`
  );
}

/** One campus: its hall's wireframe in gilt, under a lancet window glazed by its PUE. */
export function hallPicture(c: Campus): string {
  const glass = glassFor(c.pue);
  const panes: string[] = [];
  // Twelve lights in the window, alternating the campus glass with amethyst, leaded.
  const wx = 300;
  const ww = 1000;
  for (let i = 0; i < 12; i++) {
    const x = wx + (ww / 12) * i;
    panes.push(
      `<rect x="${x.toFixed(1)}" y="40" width="${(ww / 12).toFixed(1)}" height="560" fill="${i % 3 === 1 ? INK.amethyst : glass}" opacity="${(0.34 + 0.1 * (i % 2)).toFixed(2)}"/>`,
    );
  }
  const wf = hallWireframe(c.hall, { width: 1000 });
  const wires = wf.wires
    .map(
      (w) =>
        `<polyline points="${w.points}" fill="none" stroke="${w.kind === 'major' ? INK.giltHi : INK.gilt}" stroke-width="${w.kind === 'major' ? 9 : 6}" stroke-linecap="round" stroke-linejoin="round" opacity="${(0.45 + 0.55 * w.depth).toFixed(2)}"/>`,
    )
    .join('');
  return frame(
    `<clipPath id="win"><path d="${lancet(wx, 40, ww, 560, 0.5)}"/></clipPath>` +
      `<g clip-path="url(#win)">${panes.join('')}</g>` +
      `<path d="${lancet(wx, 40, ww, 560, 0.5)}" fill="none" stroke="${INK.gilt}" stroke-width="10"/>` +
      `<path d="${lancet(wx + 24, 64, ww - 48, 536, 0.5)}" fill="none" stroke="${INK.giltLo}" stroke-width="4"/>` +
      `<svg x="200" y="300" width="1200" height="560" viewBox="${wf.viewBox}" preserveAspectRatio="xMidYMid meet">${wires}</svg>` +
      `<rect x="120" y="852" width="1360" height="10" fill="${INK.gilt}"/>`,
  );
}

/**
 * The cooling hall seen down the aisle: six rows of twelve racks as organ pipes under a vault. `glazed` colours each
 * pipe by its inlet temperature under open air (the case the page argues against); otherwise every pipe is stone.
 */
export function navePicture(glazed: boolean): string {
  const parts: string[] = [];
  const left = 140;
  const width = W - 280;
  const rowH = 104;
  const top = 236;
  for (let r = 0; r < HALL_ROWS; r++) {
    const y = top + r * rowH;
    const pipeW = width / HALL_RACKS;
    for (let c = 0; c < HALL_RACKS; c++) {
      const x = left + c * pipeW + 8;
      const w = pipeW - 16;
      const h = rowH - 18;
      const fill = glazed ? BAND_INK[thermalBand(inletC('open-air', r, c))] : r % 2 ? INK.stone : INK.stoneHi;
      parts.push(
        `<path d="${lancet(x, y, w, h, 0.3)}" fill="${fill}" stroke="${glazed ? INK.lead : INK.stoneLo}" stroke-width="6"/>`,
      );
      if (glazed) {
        parts.push(`<rect x="${(x + w * 0.2).toFixed(1)}" y="${y + h * 0.4}" width="${(w * 0.12).toFixed(1)}" height="${h * 0.5}" fill="#ffffff" opacity="0.22"/>`);
      }
    }
  }
  const vault = lancet(60, 30, W - 120, H - 60, 0.24);
  return frame(
    `<path d="${vault}" fill="${glazed ? INK.vault : INK.stoneLo}" stroke="${glazed ? INK.gilt : INK.stoneHi}" stroke-width="14"/>` +
      parts.join('') +
      `<rect x="60" y="${H - 44}" width="${W - 120}" height="14" fill="${glazed ? INK.gilt : INK.stoneHi}"/>`,
  );
}

/** Every picture, by file name under public/rmh-datacenter/. */
export function datacenterPictures(): Record<string, string> {
  const out: Record<string, string> = {};
  for (const c of CAMPUSES) out[`hall-${c.id}.svg`] = hallPicture(c);
  out['nave-stone.svg'] = navePicture(false);
  out['nave-glass.svg'] = navePicture(true);
  return out;
}

/** The served path of a campus's hall picture. */
export function hallPicturePath(id: string): string {
  return `/rmh-datacenter/hall-${id}.svg`;
}
