/**
 * Research wing: a bench test rig. Three machined titanium rings (chamfered, with an engraved degree scale in a channel
 * on each face) nested in a tall fork on a weighted base, each pivoting in a bearing housing at right angles to the one outside it, and at the centre a small cortical electrode array: a polymer pad with a
 * four by four grid of contacts in a graphite cradle, its ribbon running to the inner ring. The rings tilt slowly.
 */
import { BoxGeometry, CylinderGeometry, ExtrudeGeometry, Group, Mesh, Shape, Vector3, type BufferGeometry } from 'three';
import { cyl, lathe, lift, rbox, ringProfile, scatter, screws, torus, type Built, type Mats } from '../kit';

const SCALE = 1.6;
const CY = 0.5;
const BASE = 0.265;
const POST_X = 0.24;

function upright(): BufferGeometry {
  const s = new Shape();
  s.moveTo(-0.042, 0);
  s.lineTo(0.042, 0);
  s.lineTo(0.034, 0.2);
  s.lineTo(0.03, CY);
  s.absarc(0, CY, 0.03, 0, Math.PI, false);
  s.lineTo(-0.034, 0.2);
  s.lineTo(-0.042, 0);
  const g = new ExtrudeGeometry(s, { depth: 0.04, bevelEnabled: true, bevelThickness: 0.004, bevelSize: 0.004, bevelSegments: 3, curveSegments: 14 });
  g.translate(0, 0, -0.02);
  g.rotateY(Math.PI / 2);
  return g;
}

/** A ring profile with a machined face: chamfered corners and a shallow channel in the top and bottom for the scale. */
function machined(rIn: number, rOut: number, h: number): [number, number][] {
  const y = h / 2;
  const c = Math.min(0.004, h * 0.18);
  const w = rOut - rIn;
  const a = rIn + w * 0.22;
  const b = rOut - w * 0.22;
  const d = 0.0012;
  return [
    [rIn + c, -y],
    [rOut - c, -y],
    [rOut, -y + c],
    [rOut, y - c],
    [rOut - c, y],
    [b, y],
    [b - d, y - d],
    [a + d, y - d],
    [a, y],
    [rIn + c, y],
    [rIn, y - c],
    [rIn, -y + c],
    [rIn + c, -y],
  ];
}

/** A bearing housing along +Y: a flanged cup with a chamfered rim, six cap screws round the flange and a dark seal ring. */
function housing(m: Mats, r: number, len: number): Group {
  const g = new Group();
  g.add(
    lathe(
      [
        [0, 0],
        [r * 1.3, 0],
        [r * 1.3, len * 0.18],
        [r * 1.2, len * 0.26],
        [r, len * 0.3],
        [r, len * 0.86],
        [r * 0.9, len],
        [0, len],
      ],
      m.titanium,
      40,
    ),
  );
  g.add(lift(lathe(ringProfile(r * 0.6, r * 0.82, 0.003, 0.0006), m.dark, 32), len * 0.98));
  g.add(
    screws(
      m,
      r * 0.12,
      Array.from({ length: 6 }, (_, i) => {
        const a = (i / 6) * Math.PI * 2;
        return { p: new Vector3(Math.cos(a) * r * 1.12, len * 0.18, Math.sin(a) * r * 1.12) };
      }),
    ),
  );
  return g;
}

export function buildGimbal(m: Mats): Built {
  const group = new Group();
  const root = new Group();
  root.scale.setScalar(SCALE);
  group.add(root);

  // Base: a weighted disc, a titanium top plate, a teal light ring and a row of screws.
  root.add(
    lathe(
      [
        [0, 0],
        [BASE - 0.014, 0],
        [BASE, 0.008],
        [BASE, 0.024],
        [BASE - 0.012, 0.038],
        [0.0, 0.038],
      ],
      m.graphite,
      64,
    ),
  );
  root.add(lift(lathe(ringProfile(0.0, BASE - 0.036, 0.006), m.satin, 64), 0.04));
  const light = torus(BASE - 0.02, 0.0024, m.teal, 96, 8);
  light.rotation.x = Math.PI / 2;
  light.position.y = 0.0385;
  root.add(light);
  root.add(
    screws(
      m,
      0.005,
      Array.from({ length: 12 }, (_, i) => {
        const a = (i / 12) * Math.PI * 2 + 0.13;
        return { p: new Vector3(Math.cos(a) * 0.17, 0.043, Math.sin(a) * 0.17) };
      }),
    ),
  );

  // The fork: two tall uprights, each with a bearing housing at the top.
  for (const sx of [-1, 1]) {
    const post = new Mesh(upright(), m.titaniumBare);
    post.position.set(sx * POST_X, 0.038, 0);
    root.add(post);
    const h = housing(m, 0.026, 0.026);
    h.rotation.z = (sx * Math.PI) / 2;
    h.position.set(sx * (POST_X - 0.026), 0.038 + CY, 0);
    root.add(h);
    root.add(rbox(0.003, 0.07, 0.004, 0.0012, m.teal, sx * (POST_X + 0.0245), 0.038 + 0.2, 0));
  }

  // A tie bar between the uprights, and a control box with status lamps on the front of the base.
  root.add(rbox(0.5, 0.034, 0.046, 0.008, m.satin, 0, 0.21, 0, 3));
  root.add(rbox(0.5, 0.004, 0.048, 0.001, m.teal, 0, 0.2285, 0, 1));
  root.add(rbox(0.2, 0.05, 0.1, 0.012, m.aluminium, 0, 0.065, 0.185, 3));
  for (let i = 0; i < 4; i++) root.add(rbox(0.014, 0.006, 0.003, 0.001, i < 3 ? m.teal : m.tealDim, -0.045 + i * 0.03, 0.075, 0.2355, 1));
  root.add(rbox(0.09, 0.012, 0.003, 0.001, m.titanium, 0, 0.05, 0.2355, 1));
  // The rings. Each is built in the plane its axis is perpendicular to, then nested.
  const base = new Group();
  base.position.y = 0.038 + CY;
  root.add(base);
  const outer = new Group();
  base.add(outer);
  // A ring about the Y axis, laid onto `axis`; its scale (degrees) is a row of instanced engravings in the channel.
  const tickG = new BoxGeometry(0.0075, 0.0005, 0.0011);
  const ringMesh = (rOut: number, w: number, h: number, axis: 'x' | 'y' | 'z', ticks: number) => {
    const ring = new Group();
    ring.add(lathe(machined(rOut - w, rOut, h), m.titanium, 96));
    const rc = rOut - w * 0.5;
    const y = h / 2 - 0.0012;
    for (const sy of [-1, 1]) {
      ring.add(
        scatter(
          tickG,
          m.dark,
          Array.from({ length: ticks }, (_, i) => {
            const a = (i / ticks) * Math.PI * 2;
            return { p: new Vector3(Math.cos(a) * rc, sy * y, Math.sin(a) * rc), n: new Vector3(0, sy, 0), spin: sy > 0 ? -a : a, s: i % 5 === 0 ? 1.6 : 1 };
          }),
        ),
      );
    }
    if (axis === 'z') ring.rotation.x = Math.PI / 2;
    if (axis === 'x') ring.rotation.z = Math.PI / 2;
    return ring;
  };
  outer.add(ringMesh(0.18, 0.036, 0.044, 'z', 90));
  // Bearings: the outer ring's trunnions run out to the fork's housings, and the middle ring hangs on a pair down its Y.
  for (const sx of [-1, 1]) {
    const pin = cyl(0.012, 0.012, 0.05, m.titaniumBare, sx * 0.2, 0, 0, 20);
    pin.rotation.z = Math.PI / 2;
    outer.add(pin);
  }
  for (const sy of [-1, 1]) {
    outer.add(cyl(0.01, 0.01, 0.05, m.titaniumBare, 0, sy * 0.16, 0, 20));
    const h = housing(m, 0.018, 0.02);
    h.rotation.x = sy > 0 ? 0 : Math.PI;
    h.position.set(0, sy * 0.18, 0);
    outer.add(h);
  }

  const mid = new Group();
  outer.add(mid);
  mid.add(ringMesh(0.14, 0.03, 0.036, 'x', 72));
  mid.add(lathe(ringProfile(0.112, 0.115, 0.014, 0.001), m.teal, 96).rotateZ(Math.PI / 2));
  for (const sz of [-1, 1]) {
    const p = cyl(0.009, 0.009, 0.036, m.titaniumBare, 0, 0, sz * 0.12, 20);
    p.rotation.x = Math.PI / 2;
    mid.add(p);
    const h = housing(m, 0.016, 0.018);
    h.rotation.x = sz * Math.PI / 2;
    h.position.set(0, 0, sz * 0.14);
    mid.add(h);
  }

  const inner = new Group();
  mid.add(inner);
  inner.add(ringMesh(0.104, 0.026, 0.032, 'y', 54));
  // Two posts to the electrode cradle, and its connector block with a cable gland.
  for (const sx of [-1, 1]) {
    const post = cyl(0.0055, 0.0055, 0.07, m.titaniumBare, sx * 0.09, 0, 0, 14);
    post.rotation.z = Math.PI / 2;
    inner.add(post);
  }
  inner.add(rbox(0.05, 0.022, 0.028, 0.004, m.aluminium, 0.13, 0, 0));
  inner.add(rbox(0.036, 0.003, 0.03, 0.001, m.teal, 0.13, 0.0118, 0));
  // Cradle and array: graphite frame, polymer pad, sixteen contacts, and a ribbon.
  const cradle = new Group();
  inner.add(cradle);
  cradle.add(rbox(0.092, 0.092, 0.014, 0.005, m.graphite, 0, 0, 0, 3));
  cradle.add(rbox(0.07, 0.07, 0.0156, 0.0025, m.polymer, 0, 0, 0.0004, 3));
  const dot = new CylinderGeometry(0.0038, 0.0038, 0.002, 14);
  cradle.add(
    scatter(
      dot,
      m.titanium,
      Array.from({ length: 16 }, (_, i) => ({
        p: new Vector3(((i % 4) - 1.5) * 0.0155, (Math.floor(i / 4) - 1.5) * 0.0155, 0.0085),
        n: new Vector3(0, 0, 1),
      })),
    ),
  );
  cradle.add(rbox(0.014, 0.0024, 0.0006, 0.0005, m.teal, 0.0, 0.0395, 0.0082));
  cradle.add(screws(m, 0.0026, [
    { p: new Vector3(-0.041, 0.041, 0.007), n: new Vector3(0, 0, 1) },
    { p: new Vector3(0.041, 0.041, 0.007), n: new Vector3(0, 0, 1) },
    { p: new Vector3(-0.041, -0.041, 0.007), n: new Vector3(0, 0, 1) },
    { p: new Vector3(0.041, -0.041, 0.007), n: new Vector3(0, 0, 1) },
  ]));
  inner.add(rbox(0.07, 0.0016, 0.012, 0.0006, m.aluminium, 0.092, 0, 0, 2));

  const update = (t: number) => {
    outer.rotation.x = 0.55 * Math.sin(t * 0.42);
    mid.rotation.y = 0.7 * Math.sin(t * 0.31 + 1);
    inner.rotation.z = 0.6 * Math.sin(t * 0.5 + 2);
  };
  update(0);
  return { group, update };
}
