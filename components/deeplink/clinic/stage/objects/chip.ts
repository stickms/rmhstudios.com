/**
 * Research wing: the Co-scientist, as a product. A neural coprocessor on a chip, shown the way a museum shows a part: enlarged,
 * upright and a little above the cyberdeck dock it slots into. The card is a machined titanium frame with a chamfered key corner,
 * a sapphire window over a dark ceramic die (gold routing, a tiled silicon die, a teal status bar), laser-etched marks, and a
 * ceramic tongue with a row of gold edge contacts at the insertion end. Below it the dock: a graphite body, an open slot with
 * guide posts and a teal strip. The card rises and falls slowly and the whole piece swings a little either way.
 */
import { BoxGeometry, ExtrudeGeometry, Group, Path, PlaneGeometry, Shape, Vector3 } from 'three';
import { mesh, rbox, scatter, screws, type Built, type Mats } from '../kit';

const SCALE = 1.62;
/** Card width, frame thickness, frame spans y from -0.27 to 0.34 about the card's own origin; the tongue runs below it. */
const W = 0.4;
const T = 0.032;
const TOP = 0.34;
const BOT = -0.27;
const WIN = 0.32;
const WIN_Y = 0.09;
const DOCK_TOP = 0.1;
const HOVER = 0.1;
const Z = new Vector3(0, 0, 1);

function frameGeometry() {
  const x = W / 2;
  const r = 0.022;
  const key = 0.07;
  const s = new Shape();
  s.moveTo(-x + r, BOT);
  s.lineTo(x - r, BOT);
  s.quadraticCurveTo(x, BOT, x, BOT + r);
  s.lineTo(x, TOP - r);
  s.quadraticCurveTo(x, TOP, x - r, TOP);
  s.lineTo(-x + key, TOP);
  s.lineTo(-x, TOP - key);
  s.lineTo(-x, BOT + r);
  s.quadraticCurveTo(-x, BOT, -x + r, BOT);
  const h = new Path();
  const wx = WIN / 2;
  const y0 = WIN_Y - WIN / 2;
  const y1 = WIN_Y + WIN / 2;
  const hr = 0.01;
  h.moveTo(-wx + hr, y0);
  h.lineTo(wx - hr, y0);
  h.quadraticCurveTo(wx, y0, wx, y0 + hr);
  h.lineTo(wx, y1 - hr);
  h.quadraticCurveTo(wx, y1, wx - hr, y1);
  h.lineTo(-wx + hr, y1);
  h.quadraticCurveTo(-wx, y1, -wx, y1 - hr);
  h.lineTo(-wx, y0 + hr);
  h.quadraticCurveTo(-wx, y0, -wx + hr, y0);
  s.holes.push(h);
  const bevel = 0.004;
  const g = new ExtrudeGeometry(s, { depth: T - bevel * 2, bevelEnabled: true, bevelThickness: bevel, bevelSize: 0.003, bevelSegments: 2, curveSegments: 6 });
  g.translate(0, 0, -(T - bevel * 2) / 2);
  return g;
}

function card(m: Mats): Group {
  const g = new Group();
  g.add(mesh(frameGeometry(), m.graphite));
  // The die window: the die plate sits deep, the sapphire just under the frame's face.
  const plate = mesh(new PlaneGeometry(WIN + 0.02, WIN + 0.02), m.chipDie, 0, WIN_Y, 0.002);
  g.add(plate);
  const back = mesh(new PlaneGeometry(WIN + 0.02, WIN + 0.02), m.dark, 0, WIN_Y, 0.0015);
  back.rotation.y = Math.PI;
  g.add(back);
  g.add(mesh(new BoxGeometry(WIN + 0.004, WIN + 0.004, 0.003), m.sapphire, 0, WIN_Y, T / 2 - 0.006));
  // Etched marks over the whole front face.
  const etch = mesh(new PlaneGeometry(W, TOP - BOT), m.chipEtch, 0, (TOP + BOT) / 2, T / 2 + 0.0007);
  etch.renderOrder = 3;
  g.add(etch);
  // Status line and pip in the top strip.
  g.add(rbox(0.126, 0.006, 0.002, 0.001, m.teal, 0.096, 0.293, T / 2 + 0.0003, 2));
  g.add(rbox(0.012, 0.012, 0.002, 0.003, m.teal, 0.17 - 0.012, 0.293, T / 2 + 0.0003, 2));
  g.add(
    screws(m, 0.0048, [
      { p: new Vector3(0.18, 0.3, T / 2), n: Z },
      { p: new Vector3(0.18, -0.236, T / 2), n: Z },
      { p: new Vector3(-0.18, -0.236, T / 2), n: Z },
    ]),
  );
  // The tongue: a ceramic blade below the frame, gold contacts on both faces.
  g.add(rbox(WIN + 0.04, 0.14, 0.012, 0.002, m.dark, 0, BOT - 0.06, 0, 2));
  const pad = new BoxGeometry(0.0165, 0.085, 0.0014);
  const spots = [];
  for (const sz of [1, -1])
    for (let i = 0; i < 14; i++) spots.push({ p: new Vector3((i - 6.5) * 0.0245, BOT - 0.075, sz * 0.0066), });
  g.add(scatter(pad, m.gold, spots));
  // A keyed notch on the tongue's edge reads as the polarity mark.
  g.add(rbox(0.012, 0.03, 0.014, 0.002, m.titaniumBare, -0.165, BOT - 0.02, 0, 2));
  return g;
}

function dock(m: Mats): Group {
  const g = new Group();
  g.add(rbox(0.54, 0.022, 0.3, 0.008, m.aluminium, 0, 0.011, 0, 3));
  g.add(rbox(0.5, 0.07, 0.26, 0.012, m.graphite, 0, 0.055, 0, 4));
  g.add(rbox(0.48, 0.012, 0.24, 0.004, m.satin, 0, DOCK_TOP - 0.006, 0, 2));
  // The slot: a dark opening with two raised lips, and a comb of contacts at the bottom of it.
  g.add(rbox(0.4, 0.004, 0.04, 0.001, m.dark, 0, DOCK_TOP + 0.0005, 0, 1));
  for (const sz of [-1, 1]) g.add(rbox(0.43, 0.012, 0.01, 0.003, m.titanium, 0, DOCK_TOP + 0.005, sz * 0.026, 2));
  const comb = [];
  for (let i = 0; i < 14; i++) comb.push({ p: new Vector3((i - 6.5) * 0.0245, DOCK_TOP + 0.003, 0), n: new Vector3(0, 1, 0) });
  g.add(scatter(new BoxGeometry(0.014, 0.0016, 0.03), m.gold, comb));
  // Guide posts either side of the slot, each with a small teal lamp.
  for (const sx of [-1, 1]) {
    g.add(rbox(0.032, 0.2, 0.06, 0.008, m.aluminium, sx * 0.23, DOCK_TOP + 0.1, 0, 3));
    g.add(rbox(0.006, 0.05, 0.01, 0.002, m.teal, sx * 0.23, DOCK_TOP + 0.13, 0.031, 2));
  }
  // A teal strip along the front of the dock.
  g.add(rbox(0.26, 0.006, 0.004, 0.001, m.teal, 0, 0.05, 0.131, 2));
  return g;
}

export function buildChip(m: Mats): Built {
  const group = new Group();
  const show = new Group();
  show.scale.setScalar(SCALE);
  group.add(show);
  show.add(dock(m));
  const c = card(m);
  c.rotation.x = -0.05;
  show.add(c);
  const base = DOCK_TOP + HOVER - (BOT - 0.13);
  const update = (t: number) => {
    group.rotation.y = 0.5 * Math.sin(t * 0.35);
    c.position.y = base + 0.014 * Math.sin(t * 1.1);
  };
  update(0);
  return { group, update, yaw: 0.3, spin: 0 };
}
