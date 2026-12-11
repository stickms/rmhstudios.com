/**
 * Foundry: a forearm-mounted blade. A single-edged machined steel blade, asymmetric about its spine, with a ricasso, a
 * flat primary grind to a polished edge bevel, a fuller down each face and a clipped point, lofted from cross-sections. Its
 * finish is carried by a roughness map (polished bevel, satin flats, dull fuller). It folds out of a hinge housing (cheek
 * plates, a big hinge boss with a tick scale, a latch and a lock button) on a carbon vambrace of a forearm's size, standing
 * on a graphite foot.
 */
import { BoxGeometry, BufferAttribute, BufferGeometry, Group, Mesh, Vector3 } from 'three';
import { cyl, lathe, lift, rbox, ringProfile, scatter, screws, solid, type Built, type Mats } from '../kit';

const SCALE = 1.9;
const L = 0.5;
const HINGE_Y = 0.37;
const smooth = (x: number) => {
  const k = Math.min(1, Math.max(0, x));
  return k * k * (3 - 2 * k);
};

/** The blade's skin: a face on each side and a flat spine, lofted in slices. The spine runs straight at x = 0, the edge lies on -x. */
function bladeGeometry(): BufferGeometry {
  const NY = 72;
  const NU = 28;
  const W = 0.046;
  const H = 0.0042;
  const positions: number[] = [];
  const uvs: number[] = [];
  const tints: number[] = [];
  const index: number[] = [];
  const slice = (y: number) => {
    // the spine clips down in the last fifth; the edge sweeps up in a belly to meet it at the point
    const xs = -W * 0.3 * smooth((y - 0.8 * L) / (0.2 * L));
    const s = smooth((y - 0.66 * L) / (0.34 * L));
    const xe = -W + (xs + W) * Math.pow(s, 1.7);
    const tz = (1 - 0.45 * smooth((y - 0.86 * L) / (0.14 * L))) * (1 - smooth((y - 0.96 * L) / (0.04 * L)));
    return { xe, xs, tz };
  };
  const fullerAt = (u: number, y: number) =>
    smooth((y - 0.1 * L) / 0.05) * (1 - smooth((y - 0.78 * L) / 0.07)) * Math.exp(-Math.pow((u - 0.6) / 0.1, 2));
  const half = (u: number, y: number, tz: number) => {
    // a short steep edge bevel to u = 0.13, then a flat primary grind rising to full thickness at u = 0.62, then the flat
    let g: number;
    if (u < 0.13) g = (u / 0.13) * 0.16;
    else g = 0.16 + 0.84 * Math.min(1, (u - 0.13) / 0.49);
    // ricasso: the first stretch above the housing is left at full thickness
    const gr = smooth((y - 0.05 * L) / (0.09 * L));
    let h = H * (1 - gr * (1 - g));
    h *= 1 - 0.14 * smooth((u - 0.92) / 0.08);
    h -= H * 0.5 * fullerAt(u, y);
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
        const f = fullerAt(u, y);
        const t = (u < 0.15 ? 1.0 : 0.82) - 0.3 * f;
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
  // Spine: joins the last sample of each face.
  const sb = positions.length / 3;
  for (let j = 0; j <= NY; j++) {
    const y = (j / NY) * L;
    const { xs, tz } = slice(y);
    const h = half(1, y, tz);
    positions.push(xs, y, h, xs, y, -h);
    uvs.push((y / L) * 3, 1, (y / L) * 3, 1);
    tints.push(0.8, 0.8, 0.8, 0.8, 0.8, 0.8);
  }
  for (let j = 0; j < NY; j++) {
    const a = sb + j * 2;
    index.push(a, a + 1, a + 2, a + 1, a + 3, a + 2);
  }
  // Edge: the two faces meet at u = 0 with zero thickness, so nothing to close there.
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

  // Foot.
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
  // The vambrace: a tapering carbon forearm shell, elliptical in section, with titanium bands, a machined spine plate and
  // a teal status slot, about as long and as thick as the forearm on the lobby plinth.
  const cuff = new Group();
  cuff.scale.z = 0.8;
  root.add(cuff);
  const BR: [number, number][] = [[0.052, 0.03], [0.057, 0.06], [0.068, 0.18], [0.075, 0.3]];
  cuff.add(solid(BR, m.polymer, 56));
  // carbon panels front and back, and titanium bands
  for (const phi of [-0.75, Math.PI - 0.75]) cuff.add(lathe(BR.map(([r, y]) => [r + 0.0012, y] as [number, number]), m.carbon, 24, phi, 1.5));
  for (const [y, r] of [[0.07, 0.0585], [0.165, 0.0665], [0.285, 0.0765]] as const) cuff.add(lift(lathe(ringProfile(0.0, r, 0.009, 0.002), m.titanium, 56), y));
  root.add(rbox(0.014, 0.2, 0.006, 0.0025, m.titaniumBare, 0, 0.17, 0.0585, 2));
  root.add(rbox(0.005, 0.08, 0.003, 0.0012, m.teal, 0, 0.17, 0.0625, 1));
  root.add(
    screws(
      m,
      0.0026,
      [0.1, 0.14, 0.2, 0.24].flatMap((y) => [-1, 1].map((sx) => ({ p: new Vector3(sx * 0.0105, y, 0.0618), n: new Vector3(0, 0, 1) }))),
    ),
  );
  // Strap loops either side of the cuff.
  for (const y of [0.1, 0.22]) {
    for (const sx of [-1, 1]) root.add(rbox(0.01, 0.028, 0.036, 0.003, m.aluminium, sx * (0.0575 + (y - 0.06) * 0.1), y, 0, 2));
  }

  // The hinge housing: a collar on the vambrace, two cheek plates with a stepped boss, a tick scale, a latch and a lock button.
  const collar = lift(lathe(ringProfile(0.0, 0.076, 0.024, 0.004), m.titanium, 48), 0.29);
  collar.scale.z = 0.8;
  root.add(collar);
  root.add(rbox(0.116, 0.1, 0.052, 0.014, m.titanium, 0, HINGE_Y - 0.01, 0, 4));
  root.add(rbox(0.112, 0.004, 0.0525, 0.001, m.teal, 0, HINGE_Y - 0.051, 0, 1));
  const tick = new BoxGeometry(0.0012, 0.006, 0.0005);
  for (const sz of [-1, 1]) {
    root.add(rbox(0.1, 0.17, 0.011, 0.012, m.titanium, 0, HINGE_Y + 0.01, sz * 0.0215, 4));
    root.add(lift(cyl(0.034, 0.034, 0.006, m.titanium, 0, 0, sz * 0.0305, 48).rotateX(Math.PI / 2), HINGE_Y));
    root.add(lift(cyl(0.026, 0.026, 0.004, m.titaniumBare, 0, 0, sz * 0.0345, 40).rotateX(Math.PI / 2), HINGE_Y));
    root.add(lift(cyl(0.01, 0.01, 0.006, m.chrome, 0, 0, sz * 0.0385, 24).rotateX(Math.PI / 2), HINGE_Y));
    root.add(
      screws(
        m,
        0.0032,
        Array.from({ length: 8 }, (_, i) => {
          const a = (i / 8) * Math.PI * 2;
          return { p: new Vector3(Math.cos(a) * 0.0205, HINGE_Y + Math.sin(a) * 0.0205, sz * 0.0365), n: new Vector3(0, 0, sz) };
        }),
      ),
    );
    // Engraved scale on the boss, a 120 degree sweep.
    root.add(
      scatter(
        tick,
        m.dark,
        Array.from({ length: 25 }, (_, i) => {
          const a = ((-60 + i * 5) * Math.PI) / 180 + Math.PI / 2;
          return { p: new Vector3(Math.cos(a) * 0.0305, HINGE_Y + Math.sin(a) * 0.0305, sz * 0.0334), n: new Vector3(0, 0, sz), spin: -a + Math.PI / 2 };
        }),
      ),
    );
    // Latch spring and the teal slit on the cheek plate.
    root.add(rbox(0.012, 0.056, 0.006, 0.003, m.titanium, 0.04, HINGE_Y - 0.03, sz * 0.0275, 3));
    root.add(rbox(0.0035, 0.034, 0.0015, 0.001, m.teal, -0.036, HINGE_Y - 0.04, sz * 0.0275, 1));
    root.add(
      screws(m, 0.0026, [
        { p: new Vector3(-0.042, HINGE_Y + 0.082, sz * 0.0275), n: new Vector3(0, 0, sz) },
        { p: new Vector3(0.042, HINGE_Y + 0.082, sz * 0.0275), n: new Vector3(0, 0, sz) },
        { p: new Vector3(-0.042, HINGE_Y - 0.06, sz * 0.0275), n: new Vector3(0, 0, sz) },
        { p: new Vector3(0.042, HINGE_Y - 0.06, sz * 0.0275), n: new Vector3(0, 0, sz) },
      ]),
    );
  }
  // Hinge pin through the plates and the blade's tang, and a lock button on the housing's face.
  root.add(lift(cyl(0.011, 0.011, 0.07, m.titaniumBare, 0, 0, 0, 20).rotateX(Math.PI / 2), HINGE_Y));
  root.add(lift(cyl(0.007, 0.007, 0.006, m.teal, 0.044, 0, 0.0, 20).rotateZ(Math.PI / 2), HINGE_Y - 0.01));

  // The blade, standing out of the housing top. Its tang is inside the cheek plates, a steel root block shows between them.
  root.add(rbox(0.07, 0.07, 0.0085, 0.004, m.steel, -0.012, HINGE_Y + 0.024, 0, 3));
  const b = new Mesh(bladeGeometry(), m.blade);
  b.position.set(0.02, HINGE_Y + 0.062, 0);
  root.add(b);

  return { group, yaw: 0.7 };
}
