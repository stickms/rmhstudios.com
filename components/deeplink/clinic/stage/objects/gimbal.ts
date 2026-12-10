/**
 * Research wing: a bench test rig. Three titanium rings nested in a fork on a weighted base, each pivoting on machined
 * pins at right angles to the one outside it, and at the centre a small cortical electrode array: a polymer pad with a
 * four by four grid of contacts in a graphite cradle, its ribbon running to the inner ring. The rings tilt slowly.
 */
import { BoxGeometry, CylinderGeometry, ExtrudeGeometry, Group, Mesh, Shape, Vector3, type BufferGeometry, type Material } from 'three';
import { cyl, lathe, lift, rbox, ringProfile, scatter, screws, torus, type Built, type Mats } from '../kit';

const SCALE = 1.55;
const CY = 0.46;

function upright(): BufferGeometry {
  const s = new Shape();
  s.moveTo(-0.045, 0);
  s.lineTo(0.045, 0);
  s.lineTo(0.034, 0.18);
  s.lineTo(0.03, CY);
  s.absarc(0, CY, 0.03, 0, Math.PI, false);
  s.lineTo(-0.034, 0.18);
  s.lineTo(-0.045, 0);
  const g = new ExtrudeGeometry(s, { depth: 0.032, bevelEnabled: true, bevelThickness: 0.003, bevelSize: 0.003, bevelSegments: 2, curveSegments: 14 });
  g.translate(0, 0, -0.016);
  g.rotateY(Math.PI / 2);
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
        [0.276, 0],
        [0.29, 0.008],
        [0.29, 0.022],
        [0.28, 0.034],
        [0.0, 0.034],
      ],
      m.graphite,
      64,
    ),
  );
  root.add(lift(lathe(ringProfile(0.0, 0.252, 0.006), m.satin, 64), 0.036));
  const light = torus(0.268, 0.0022, m.teal, 96, 8);
  light.rotation.x = Math.PI / 2;
  light.position.y = 0.0345;
  root.add(light);
  root.add(
    screws(
      m,
      0.005,
      Array.from({ length: 12 }, (_, i) => {
        const a = (i / 12) * Math.PI * 2 + 0.13;
        return { p: new Vector3(Math.cos(a) * 0.228, 0.039, Math.sin(a) * 0.228) };
      }),
    ),
  );

  // The fork: two uprights with a bearing boss each.
  for (const sx of [-1, 1]) {
    const post = new Mesh(upright(), m.aluminium);
    post.position.set(sx * 0.272, 0.034, 0);
    root.add(post);
    // The arch is centred at CY above the post's own base, so the boss goes there.
    const boss = cyl(0.026, 0.026, 0.014, m.titanium, sx * 0.2535, 0.034 + CY, 0, 40);
    boss.rotation.z = Math.PI / 2;
    root.add(boss);
    root.add(
      screws(
        m,
        0.0036,
        Array.from({ length: 4 }, (_, i) => {
          const a = (i / 4) * Math.PI * 2 + Math.PI / 4;
          return { p: new Vector3(sx * 0.2815, 0.034 + CY + Math.cos(a) * 0.019, Math.sin(a) * 0.019), n: new Vector3(sx, 0, 0) };
        }),
      ),
    );
    const led = rbox(0.003, 0.05, 0.004, 0.0012, m.teal, sx * 0.2915, 0.034 + 0.16, 0);
    root.add(led);
  }

  // The rings. Each is built in the plane its axis is perpendicular to, then nested.
  const base = new Group();
  base.position.y = 0.034 + CY;
  root.add(base);
  const outer = new Group();
  base.add(outer);
  const ringMesh = (rOut: number, w: number, h: number, axis: 'x' | 'y' | 'z', mat: Material = m.titanium) => {
    const r = lathe(ringProfile(rOut - w, rOut, h, 0.002), mat, 96);
    if (axis === 'z') r.rotation.x = Math.PI / 2;
    if (axis === 'x') r.rotation.z = Math.PI / 2;
    return r;
  };
  outer.add(ringMesh(0.22, 0.02, 0.022, 'z'));
  outer.add(ringMesh(0.2, 0.005, 0.014, 'z', m.graphite));
  // Pins out to the bearing bosses.
  for (const sx of [-1, 1]) {
    const pin = cyl(0.011, 0.011, 0.05, m.titaniumBare, sx * 0.235, 0, 0, 20);
    pin.rotation.z = Math.PI / 2;
    outer.add(pin);
    const cap = cyl(0.016, 0.016, 0.004, m.aluminium, sx * 0.222, 0, 0, 20);
    cap.rotation.z = Math.PI / 2;
    outer.add(cap);
  }
  // Degree ticks on the face: 72, every fifth longer.
  const tick = new BoxGeometry(0.0012, 0.0075, 0.0006);
  outer.add(
    scatter(
      tick,
      m.dark,
      Array.from({ length: 72 }, (_, i) => {
        const a = (i / 72) * Math.PI * 2;
        return { p: new Vector3(Math.cos(a) * 0.2115, Math.sin(a) * 0.2115, 0.0113), n: new Vector3(Math.cos(a), Math.sin(a), 0), s: i % 5 === 0 ? 1.7 : 1 };
      }),
    ),
  );
  // Pins down to the middle ring along Y.
  for (const sy of [-1, 1]) {
    const pin = cyl(0.009, 0.009, 0.04, m.titaniumBare, 0, sy * 0.188, 0, 20);
    outer.add(pin);
    outer.add(cyl(0.0125, 0.0125, 0.005, m.aluminium, 0, sy * 0.2, 0, 20));
  }

  const mid = new Group();
  outer.add(mid);
  mid.add(ringMesh(0.172, 0.017, 0.02, 'x'));
  mid.add(ringMesh(0.155, 0.004, 0.012, 'x', m.teal));
  for (const sz of [-1, 1]) {
    const p = cyl(0.008, 0.008, 0.032, m.titaniumBare, 0, 0, sz * 0.152, 20);
    p.rotation.x = Math.PI / 2;
    mid.add(p);
  }

  const inner = new Group();
  mid.add(inner);
  inner.add(ringMesh(0.128, 0.015, 0.018, 'y'));
  // Two posts to the electrode cradle, and its connector block with a cable gland.
  for (const sx of [-1, 1]) {
    const post = cyl(0.005, 0.005, 0.07, m.titaniumBare, sx * 0.08, 0, 0, 14);
    post.rotation.z = Math.PI / 2;
    inner.add(post);
  }
  inner.add(rbox(0.05, 0.02, 0.026, 0.004, m.aluminium, 0.138, 0, 0));
  // Cradle and array: graphite frame, polymer pad, sixteen contacts, and a ribbon.
  const cradle = new Group();
  inner.add(cradle);
  cradle.add(rbox(0.082, 0.082, 0.012, 0.004, m.graphite, 0, 0, 0, 3));
  cradle.add(rbox(0.062, 0.062, 0.0136, 0.002, m.polymer, 0, 0, 0.0004, 3));
  const dot = new CylinderGeometry(0.0034, 0.0034, 0.0018, 14);
  cradle.add(
    scatter(
      dot,
      m.titanium,
      Array.from({ length: 16 }, (_, i) => ({
        p: new Vector3(((i % 4) - 1.5) * 0.0135, (Math.floor(i / 4) - 1.5) * 0.0135, 0.0075),
        n: new Vector3(0, 0, 1),
      })),
    ),
  );
  cradle.add(rbox(0.012, 0.0022, 0.0006, 0.0005, m.teal, 0.0, 0.0345, 0.0072));
  cradle.add(screws(m, 0.0024, [
    { p: new Vector3(-0.036, 0.036, 0.006), n: new Vector3(0, 0, 1) },
    { p: new Vector3(0.036, 0.036, 0.006), n: new Vector3(0, 0, 1) },
    { p: new Vector3(-0.036, -0.036, 0.006), n: new Vector3(0, 0, 1) },
    { p: new Vector3(0.036, -0.036, 0.006), n: new Vector3(0, 0, 1) },
  ]));
  inner.add(rbox(0.07, 0.0016, 0.012, 0.0006, m.aluminium, 0.076, 0, 0, 2));

  const update = (t: number) => {
    outer.rotation.x = 0.55 * Math.sin(t * 0.42);
    mid.rotation.y = 0.7 * Math.sin(t * 0.31 + 1);
    inner.rotation.z = 0.6 * Math.sin(t * 0.5 + 2);
  };
  update(0);
  return { group, update };
}
