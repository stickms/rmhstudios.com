/**
 * Foundry: a forearm blade. One long machined steel blade, flat-ground to the edge with a fuller down each face and a
 * clipped point, lofted from cross-sections rather than modelled as a plank. It sits in a folding hinge housing: two
 * aluminium cheek plates round a titanium hinge boss on six screws, a latch and a teal slit, on a post and a graphite foot.
 */
import { BufferAttribute, BufferGeometry, Group, Mesh, Vector3 } from 'three';
import { cyl, lathe, lift, rbox, ringProfile, screws, solid, type Built, type Mats } from '../kit';

const SCALE = 1.9;
const L = 0.56;
const HINGE_Y = 0.235;
const smooth = (x: number) => {
  const k = Math.min(1, Math.max(0, x));
  return k * k * (3 - 2 * k);
};

/** The blade's skin: a top strip, a bottom strip and a flat spine, 49 slices long, 25 samples across. */
function bladeGeometry(): BufferGeometry {
  const NY = 56;
  const NU = 26;
  const W = 0.04;
  const H = 0.0055;
  const positions: number[] = [];
  const uvs: number[] = [];
  const tints: number[] = [];
  const index: number[] = [];
  const slice = (y: number) => {
    const s = smooth((y - 0.72 * L) / (0.28 * L));
    const tipx = 0.007;
    const xe = -W + (tipx + W) * Math.pow(s, 1.5);
    const xs = W - (W - tipx) * smooth((y - 0.84 * L) / (0.16 * L));
    const tz = (1 - 0.5 * smooth((y - 0.86 * L) / (0.14 * L))) * (1 - smooth((y - 0.95 * L) / (0.05 * L)));
    return { xe, xs, tz };
  };
  const half = (u: number, y: number, tz: number) => {
    // flat grind: zero at the edge, full thickness by u = 0.7, spine eased down a touch
    let h = H * Math.min(1, Math.pow(u / 0.7, 0.92));
    h *= 1 - 0.18 * smooth((u - 0.9) / 0.1);
    // fuller: a shallow channel in the back of the grind, fading out at both ends
    const fy = smooth((y - 0.07 * L) / 0.06) * (1 - smooth((y - 0.74 * L) / 0.08));
    const fu = Math.exp(-Math.pow((u - 0.6) / 0.115, 2));
    h -= H * 0.6 * fy * fu;
    return Math.max(0, h) * tz;
  };
  const strip = (sign: 1 | -1) => {
    const base = positions.length / 3;
    for (let j = 0; j <= NY; j++) {
      const y = (j / NY) * L;
      const { xe, xs, tz } = slice(y);
      for (let i = 0; i <= NU; i++) {
        const u = i / NU;
        positions.push(xe + u * (xs - xe), y, sign * half(u, y, tz));
        uvs.push((y / L) * 3, u);
        // polished bevel at the edge, satin flats, a darker channel in the fuller
        const fy = smooth((y - 0.07 * L) / 0.06) * (1 - smooth((y - 0.74 * L) / 0.08));
        const fu = Math.exp(-Math.pow((u - 0.6) / 0.115, 2));
        const t = (u < 0.3 ? 1.0 : 0.7) - 0.45 * fy * fu;
        tints.push(t, t, t);
      }
    }
    for (let j = 0; j < NY; j++) {
      for (let i = 0; i < NU; i++) {
        const a = base + j * (NU + 1) + i;
        const b = a + 1;
        const c = a + (NU + 1);
        const d = c + 1;
        if (sign === 1) index.push(a, c, b, b, c, d);
        else index.push(a, b, c, b, d, c);
      }
    }
  };
  strip(1);
  strip(-1);
  // Spine: joins the last sample of each strip.
  const sb = positions.length / 3;
  for (let j = 0; j <= NY; j++) {
    const y = (j / NY) * L;
    const { xs, tz } = slice(y);
    const h = half(1, y, tz);
    positions.push(xs, y, h, xs, y, -h);
    uvs.push((y / L) * 3, 1, (y / L) * 3, 1);
    tints.push(1, 1, 1, 1, 1, 1);
  }
  for (let j = 0; j < NY; j++) {
    const a = sb + j * 2;
    index.push(a, a + 1, a + 2, a + 1, a + 3, a + 2);
  }
  const g = new BufferGeometry();
  g.setAttribute('position', new BufferAttribute(new Float32Array(positions), 3));
  g.setAttribute('uv', new BufferAttribute(new Float32Array(uvs), 2));
  g.setAttribute('color', new BufferAttribute(new Float32Array(tints), 3));
  g.setIndex(index);
  g.computeVertexNormals();
  return g;
}

export function buildBlade(m: Mats): Built {
  const group = new Group();
  const root = new Group();
  root.scale.setScalar(SCALE);
  group.add(root);

  // Foot, post and the housing's lower body.
  root.add(
    lathe(
      [
        [0, 0],
        [0.11, 0],
        [0.11, 0.008],
        [0.102, 0.016],
        [0.05, 0.022],
        [0.03, 0.03],
        [0, 0.03],
      ],
      m.graphite,
      56,
    ),
  );
  // A vambrace stub under the housing: the carbon cuff the blade mounts on, with two titanium bands.
  const cuff = new Group();
  cuff.scale.z = 0.8;
  root.add(cuff);
  cuff.add(solid([[0.034, 0.03], [0.036, 0.04], [0.046, 0.1], [0.049, 0.13]], m.carbon, 48));
  cuff.add(lift(lathe(ringProfile(0.0, 0.0385, 0.008), m.titanium, 48), 0.058));
  cuff.add(lift(lathe(ringProfile(0.0, 0.0475, 0.008), m.titanium, 48), 0.108));
  root.add(rbox(0.096, 0.06, 0.05, 0.012, m.aluminium, 0, 0.158, 0, 3));
  root.add(rbox(0.094, 0.004, 0.0505, 0.001, m.teal, 0, 0.129, 0));

  // Cheek plates, hinge boss, screws, latch.
  for (const sz of [-1, 1]) {
    root.add(rbox(0.088, 0.15, 0.011, 0.01, m.aluminium, 0, 0.215, sz * 0.0155, 4));
    root.add(lift(cyl(0.024, 0.024, 0.005, m.titanium, 0, 0, sz * 0.0235, 40).rotateX(Math.PI / 2), HINGE_Y));
    root.add(
      screws(
        m,
        0.0032,
        Array.from({ length: 6 }, (_, i) => {
          const a = (i / 6) * Math.PI * 2;
          return { p: new Vector3(Math.cos(a) * 0.0165, HINGE_Y + Math.sin(a) * 0.0165, sz * 0.0262), n: new Vector3(0, 0, sz) };
        }),
      ),
    );
    root.add(lift(cyl(0.007, 0.007, 0.006, m.chrome, 0, 0, sz * 0.0235, 20).rotateX(Math.PI / 2), HINGE_Y));
    // Latch spring and the teal slit on the front plate.
    root.add(rbox(0.012, 0.05, 0.006, 0.003, m.titanium, 0.032, 0.21, sz * 0.0235, 3));
    root.add(rbox(0.0035, 0.034, 0.0015, 0.001, m.teal, -0.032, 0.185, sz * 0.0212));
    root.add(
      screws(m, 0.0026, [
        { p: new Vector3(-0.036, 0.275, sz * 0.021), n: new Vector3(0, 0, sz) },
        { p: new Vector3(0.036, 0.275, sz * 0.021), n: new Vector3(0, 0, sz) },
        { p: new Vector3(-0.036, 0.16, sz * 0.021), n: new Vector3(0, 0, sz) },
        { p: new Vector3(0.036, 0.16, sz * 0.021), n: new Vector3(0, 0, sz) },
      ]),
    );
  }
  // Hinge pin through the plates and the blade's root.
  root.add(lift(cyl(0.0085, 0.0085, 0.052, m.titaniumBare, 0, 0, 0, 20).rotateX(Math.PI / 2), HINGE_Y));
  // Blade root block and the thumb studs.
  root.add(rbox(0.05, 0.05, 0.0095, 0.003, m.steel, 0, HINGE_Y + 0.012, 0, 3));
  for (const sz of [-1, 1]) root.add(lift(cyl(0.0065, 0.0065, 0.006, m.polymer, -0.012, 0, sz * 0.0105, 20).rotateX(Math.PI / 2), HINGE_Y + 0.052));

  // The blade, standing out of the housing top.
  const b = new Mesh(bladeGeometry(), m.blade);
  b.position.set(0, HINGE_Y + 0.03, 0);
  root.add(b);

  return { group, yaw: 0.7 };
}
