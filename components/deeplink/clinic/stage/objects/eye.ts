/**
 * Optics lab: an ocular implant unit on a cradle. A glass lens over an iris of nine aperture blades that open and close,
 * a second lens element and a teal-ringed sensor behind them, a titanium housing with a knurled bezel and a seam band, a
 * cable gland with its lead, and at the back an optic connector stub with a locking collar and a pin face.
 */
import {
  BoxGeometry,
  CatmullRomCurve3,
  CylinderGeometry,
  ExtrudeGeometry,
  Group,
  Mesh,
  Shape,
  SphereGeometry,
  TorusGeometry,
  TubeGeometry,
  Vector3,
} from 'three';
import { cyl, gland, lathe, lift, rbox, ringProfile, scatter, screws, torus, type Built, type Mats } from '../kit';

const SCALE = 3;
const CY = 0.4;
const BLADES = 9;
const PIVOT = 0.046;

/** One iris blade: a crescent that hugs the ring, thickest in the middle, pivoting at its root. */
function blade(): ExtrudeGeometry {
  const span = 0.95;
  const n = 16;
  const at = (r: number, t: number): [number, number] => [r * Math.cos(t) - PIVOT, -(r * Math.sin(t))];
  const s = new Shape();
  s.moveTo(...at(PIVOT, 0));
  for (let i = 1; i <= n; i++) s.lineTo(...at(PIVOT, (i / n) * span));
  for (let i = n; i >= 0; i--) {
    const k = i / n;
    const w = 0.0035 + 0.0165 * Math.pow(Math.sin(Math.PI * Math.min(1, k * 1.05)), 0.7);
    s.lineTo(...at(PIVOT - w, k * span));
  }
  s.closePath();
  const g = new ExtrudeGeometry(s, { depth: 0.0012, bevelEnabled: false, curveSegments: 6 });
  g.rotateX(-Math.PI / 2);
  return g;
}

export function buildEye(m: Mats): Built {
  const group = new Group();
  const root = new Group();
  root.scale.setScalar(SCALE);
  group.add(root);

  // Stand: foot, column, and a block carrying two half-rings that cradle the barrel.
  root.add(
    lathe(
      [
        [0, 0],
        [0.13, 0],
        [0.13, 0.008],
        [0.12, 0.016],
        [0.05, 0.022],
        [0.028, 0.03],
        [0, 0.03],
      ],
      m.graphite,
      56,
    ),
  );
  root.add(cyl(0.016, 0.016, CY - 0.095 - 0.03 - 0.012, m.titaniumBare, 0, 0.03 + (CY - 0.095 - 0.03 - 0.012) / 2, 0, 24));
  root.add(rbox(0.07, 0.03, 0.15, 0.008, m.aluminium, 0, CY - 0.095, -0.005, 3));
  for (const z of [0.045, -0.055]) {
    const arc = new Mesh(new TorusGeometry(0.087, 0.0065, 10, 48, Math.PI), m.aluminium);
    arc.rotation.z = Math.PI;
    arc.position.set(0, CY, z);
    root.add(arc);
  }
  root.add(rbox(0.03, 0.003, 0.003, 0.0012, m.teal, 0, 0.0245, 0.118));

  // The unit: built about Y (the optical axis, front towards +Y), then laid so the front faces +Z.
  const unit = new Group();
  unit.position.y = CY;
  unit.rotation.x = Math.PI / 2;
  root.add(unit);

  unit.add(
    lathe(
      [
        [0, -0.085],
        [0.045, -0.085],
        [0.052, -0.075],
        [0.07, -0.05],
        [0.078, -0.01],
        [0.0785, 0.03],
        [0.074, 0.07],
        [0.072, 0.084],
        [0.05, 0.084],
        [0.05, 0.02],
        [0, 0.02],
      ],
      m.titanium,
      72,
    ),
  );
  unit.add(lift(lathe(ringProfile(0.0777, 0.0795, 0.005, 0.0008), m.aluminium, 72), 0.04));
  unit.add(lift(lathe(ringProfile(0.0775, 0.0792, 0.003, 0.0006), m.dark, 72), -0.02));
  // Bezel with a knurled rim, a teal ring and six screws.
  unit.add(lift(lathe(ringProfile(0.049, 0.075, 0.016), m.titanium, 72), 0.092));
  const knurl = new BoxGeometry(0.0016, 0.014, 0.0018);
  unit.add(
    scatter(
      knurl,
      m.aluminium,
      Array.from({ length: 64 }, (_, i) => {
        const a = (i / 64) * Math.PI * 2;
        return { p: new Vector3(Math.cos(a) * 0.075, 0.092, Math.sin(a) * 0.075), spin: -a };
      }),
    ),
  );
  const tealRing = torus(0.0545, 0.0013, m.teal, 96, 8);
  tealRing.rotation.x = Math.PI / 2;
  tealRing.position.y = 0.1005;
  unit.add(tealRing);
  unit.add(
    screws(
      m,
      0.0032,
      Array.from({ length: 6 }, (_, i) => {
        const a = (i / 6) * Math.PI * 2 + 0.26;
        return { p: new Vector3(Math.cos(a) * 0.064, 0.1, Math.sin(a) * 0.064) };
      }),
    ),
  );

  // Front lens: a glass cap that refracts the iris behind it.
  const R = 0.075;
  const lens = new Mesh(new SphereGeometry(R, 64, 24, 0, Math.PI * 2, 0, Math.asin(0.052 / R)), m.glass);
  lens.position.y = 0.119 - R;
  unit.add(lens);
  // Second element: a small tinted dome further in.
  const inner = new Mesh(new SphereGeometry(0.05, 40, 14, 0, Math.PI * 2, 0, 0.62), m.glassWindow);
  inner.position.y = 0.036 - 0.05 + 0.004;
  unit.add(inner);

  // Behind the iris: the sensor floor with a teal emitter ring and a lens-mount ring.
  unit.add(lift(torus(0.031, 0.0022, m.teal, 64, 8).rotateX(Math.PI / 2), 0.0225));
  unit.add(lift(lathe(ringProfile(0.012, 0.02, 0.004), m.titanium, 40), 0.0225));
  unit.add(lift(cyl(0.011, 0.011, 0.002, m.dark, 0, 0, 0, 24), 0.0235));

  // Depth behind the lens: three stepped baffle rings with a teal-lit lens coating between them, so the barrel reads as a tunnel.
  unit.add(lift(lathe(ringProfile(0.036, 0.052, 0.004, 0.0008), m.graphite, 56), 0.066));
  unit.add(lift(lathe(ringProfile(0.034, 0.04, 0.003, 0.0006), m.titanium, 56), 0.058));
  unit.add(lift(lathe(ringProfile(0.026, 0.034, 0.003, 0.0006), m.aluminium, 48), 0.047));
  unit.add(lift(torus(0.0385, 0.0011, m.tealDim, 64, 6).rotateX(Math.PI / 2), 0.0685));
  unit.add(lift(torus(0.03, 0.0009, m.teal, 64, 6).rotateX(Math.PI / 2), 0.0495));
  // The iris: a ring and nine blades, each pivoting on a pin.
  unit.add(lift(lathe(ringProfile(0.044, 0.0505, 0.005), m.aluminium, 56), 0.076));
  const bladeGeo = blade();
  const blades: Group[] = [];
  for (let k = 0; k < BLADES; k++) {
    const holder = new Group();
    const az = (k / BLADES) * Math.PI * 2;
    holder.position.set(Math.cos(az) * PIVOT, 0.0735 + k * 0.00062, Math.sin(az) * PIVOT);
    holder.rotation.y = -az;
    const hinge = new Group();
    holder.add(hinge);
    const b = new Mesh(bladeGeo, m.satin);
    hinge.add(b);
    const pin = cyl(0.0032, 0.0032, 0.0075 + k * 0.00062, m.titaniumBare, 0, 0.0025, 0, 10);
    hinge.add(pin);
    unit.add(holder);
    blades.push(hinge);
  }

  // Connector stub: neck, knurled locking collar, and a keyed pin face.
  unit.add(lift(cyl(0.03, 0.036, 0.045, m.titanium, 0, 0, 0, 40), -0.1075));
  unit.add(lift(lathe(ringProfile(0.0, 0.041, 0.024, 0.003), m.aluminium, 48), -0.14));
  unit.add(
    scatter(
      new BoxGeometry(0.0034, 0.022, 0.003),
      m.titanium,
      Array.from({ length: 28 }, (_, i) => {
        const a = (i / 28) * Math.PI * 2;
        return { p: new Vector3(Math.cos(a) * 0.0415, -0.14, Math.sin(a) * 0.0415), spin: -a };
      }),
    ),
  );
  unit.add(lift(cyl(0.024, 0.024, 0.026, m.titanium, 0, 0, 0, 32), -0.165));
  const pinFace = new Group();
  pinFace.position.y = -0.1785;
  unit.add(pinFace);
  pinFace.add(lift(cyl(0.02, 0.02, 0.001, m.graphite, 0, 0, 0, 32), 0));
  pinFace.add(
    scatter(
      new CylinderGeometry(0.0016, 0.0016, 0.006, 10),
      m.titaniumBare,
      [[0, 0], ...Array.from({ length: 8 }, (_, i) => [Math.cos((i / 8) * Math.PI * 2) * 0.012, Math.sin((i / 8) * Math.PI * 2) * 0.012])].map(
        ([x, z]) => ({ p: new Vector3(x, -0.002, z), n: new Vector3(0, -1, 0) }),
      ),
    ),
  );
  pinFace.add(rbox(0.004, 0.002, 0.004, 0.001, m.teal, 0.0, 0.0006, 0.0175));

  // Gland on the barrel and its lead, curving away behind and down.
  const gl = gland(m, 0.0085, 0.026);
  gl.position.set(0, 0.0, 0.0785);
  gl.rotation.set(Math.PI / 2, 0, 0);
  unit.add(gl);
  const lead = new Mesh(
    new TubeGeometry(
      new CatmullRomCurve3([new Vector3(0, -0.01, 0.123), new Vector3(0, -0.03, 0.15), new Vector3(0, -0.075, 0.158), new Vector3(0, -0.12, 0.135)]),
      32,
      0.0058,
      10,
    ),
    m.rubber,
  );
  unit.add(lead);

  const update = (t: number) => {
    const open = 0.5 + 0.5 * Math.sin(t * 0.7);
    for (const h of blades) h.rotation.y = -0.5 * (1 - open) + 0.12 * open;
  };
  update(0);
  return { group, update };
}
