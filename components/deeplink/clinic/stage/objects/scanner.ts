/**
 * Scan room: a compact scanner head, a small CT ring. Two polymer shell halves with a dark seam between them, a
 * titanium bezel round the bore, a graphite bore liner and, turning slowly inside it, a rotor with an arc of detector
 * cells. The ring hangs in two aluminium yokes on trunnion caps; a short bed runs through the bore. Three teal lights
 * and a status ring sit on the face.
 */
import { BoxGeometry, Group, TorusGeometry, Vector3, Mesh } from 'three';
import { cyl, lathe, mesh, put, rbox, ringProfile, scatter, screws, torus, type Built, type Mats } from '../kit';

const SCALE = 1.5;
const CY = 0.37;

type P = [number, number][];
const shellFront: P = [
  [0.17, 0.004],
  [0.248, 0.004],
  [0.262, 0.016],
  [0.265, 0.055],
  [0.256, 0.078],
  [0.236, 0.086],
  [0.19, 0.086],
  [0.17, 0.05],
  [0.17, 0.004],
];
const shellBack: P = shellFront.map(([r, y]) => [r, -y] as [number, number]).reverse();

export function buildScanner(m: Mats): Built {
  const group = new Group();
  const root = new Group();
  root.scale.setScalar(SCALE);
  group.add(root);

  // Base slab with a dark plinth skirt.
  root.add(rbox(0.62, 0.012, 0.4, 0.004, m.graphite, 0, 0.006, 0));
  root.add(rbox(0.6, 0.032, 0.38, 0.012, m.aluminium, 0, 0.028, 0, 4));
  root.add(rbox(0.592, 0.003, 0.372, 0.001, m.teal, 0, 0.0125, 0));

  // The gantry ring, built about the Y axis and laid on its side so its axis points at the viewer.
  const ring = new Group();
  ring.position.y = CY;
  ring.rotation.x = Math.PI / 2;
  root.add(ring);
  ring.add(lathe(shellFront, m.polymer, 80));
  ring.add(lathe(shellBack, m.polymer, 80));
  ring.add(lathe(ringProfile(0.15, 0.25, 0.007), m.aluminium, 80));
  ring.add(put(lathe(ringProfile(0.148, 0.19, 0.01), m.titanium, 80), 0, 0.09, 0));
  ring.add(put(lathe(ringProfile(0.148, 0.19, 0.01), m.titanium, 80), 0, -0.09, 0));
  ring.add(lathe(ringProfile(0.139, 0.15, 0.176), m.graphite, 80));
  const status = torus(0.194, 0.0016, m.teal, 120, 6);
  status.position.y = 0.0865;
  status.rotation.x = Math.PI / 2;
  ring.add(status);

  // Screws round the front bezel and the shell split.
  const front: { p: Vector3; n: Vector3 }[] = [];
  const split: { p: Vector3; n: Vector3 }[] = [];
  for (let i = 0; i < 16; i++) {
    const a = (i / 16) * Math.PI * 2 + 0.1;
    front.push({ p: new Vector3(Math.cos(a) * 0.212, 0.0865, Math.sin(a) * 0.212), n: new Vector3(0, 1, 0) });
    split.push({ p: new Vector3(Math.cos(a) * 0.2645, 0.0, Math.sin(a) * 0.2645), n: new Vector3(Math.cos(a), 0, Math.sin(a)) });
  }
  ring.add(screws(m, 0.004, front));
  ring.add(screws(m, 0.0035, split.filter((_, i) => i % 2 === 0)));

  // The face: a graphite status plate at the top with three teal lights and a display slit.
  const face = new Group();
  face.position.set(0, CY, 0.0875);
  root.add(face);
  face.add(rbox(0.1, 0.026, 0.004, 0.003, m.graphite, 0, 0.212, 0));
  for (const x of [-0.03, -0.01, 0.01]) face.add(put(mesh(new BoxGeometry(0.014, 0.005, 0.0016), m.teal), x, 0.212, 0.0028));
  face.add(rbox(0.026, 0.008, 0.0014, 0.0007, m.screen, 0.032, 0.212, 0.0027));
  face.add(rbox(0.07, 0.012, 0.004, 0.003, m.titanium, 0, -0.212, 0));

  // The rotor: an arc of detector cells on two rails, turning slowly in the bore.
  const rotor = new Group();
  rotor.position.y = CY;
  root.add(rotor);
  for (const z of [-0.036, 0.036]) {
    const rail = new Mesh(new TorusGeometry(0.1395, 0.0045, 8, 40, (130 * Math.PI) / 180), m.titanium);
    rail.rotation.z = (115 * Math.PI) / 180;
    rail.position.z = z;
    rotor.add(rail);
  }
  const cell = new BoxGeometry(0.0085, 0.006, 0.066);
  const cells: { p: Vector3; n: Vector3 }[] = [];
  for (let i = 0; i < 46; i++) {
    const a = ((115 + (i / 45) * 130) * Math.PI) / 180;
    cells.push({ p: new Vector3(Math.cos(a) * 0.137, Math.sin(a) * 0.137, 0), n: new Vector3(Math.cos(a), Math.sin(a), 0).negate() });
  }
  rotor.add(scatter(cell, m.dark, cells));
  rotor.add(rbox(0.004, 0.004, 0.07, 0.0015, m.teal, -0.137, 0, 0));

  // Yokes: two aluminium cheeks and a trunnion cap each side.
  for (const sx of [-1, 1]) {
    root.add(rbox(0.034, 0.4, 0.12, 0.01, m.aluminium, sx * 0.305, 0.215, 0, 3));
    const cap = cyl(0.036, 0.036, 0.02, m.titanium, sx * 0.325, CY, 0, 40);
    cap.rotation.z = Math.PI / 2;
    root.add(cap);
    const pin = cyl(0.014, 0.014, 0.04, m.titaniumBare, sx * 0.288, CY, 0, 20);
    pin.rotation.z = Math.PI / 2;
    root.add(pin);
    root.add(
      screws(
        m,
        0.0035,
        Array.from({ length: 5 }, (_, i) => {
          const a = (i / 5) * Math.PI * 2;
          return { p: new Vector3(sx * 0.336, CY + Math.cos(a) * 0.024, Math.sin(a) * 0.024), n: new Vector3(sx, 0, 0) };
        }),
      ),
    );
    root.add(rbox(0.004, 0.09, 0.006, 0.002, m.teal, sx * 0.3225, 0.1, 0.045));
  }

  // The bed, through the bore on a pedestal behind it.
  root.add(rbox(0.16, 0.022, 0.62, 0.008, m.polymer, 0, 0.255, 0.02, 3));
  root.add(rbox(0.15, 0.008, 0.24, 0.004, m.titanium, 0, 0.2685, -0.1, 2));
  root.add(rbox(0.1, 0.012, 0.04, 0.005, m.rubber, 0, 0.27, -0.21, 2));
  root.add(rbox(0.2, 0.19, 0.14, 0.012, m.aluminium, 0, 0.14, -0.25, 3));
  root.add(rbox(0.14, 0.012, 0.004, 0.002, m.teal, 0, 0.19, -0.178));

  // Surface detail: a graphite split band round the shell, laser alignment ticks at the bore, a grille on the pedestal, a
  // serial plate and three status lamps on the base, foot pads and rails on the bed.
  ring.add(lathe(ringProfile(0.2615, 0.2665, 0.005, 0.001), m.graphite, 80));
  ring.add(lathe(ringProfile(0.2, 0.2035, 0.171, 0.0008), m.dark, 80));
  for (const a of [0, Math.PI / 2, Math.PI, -Math.PI / 2]) {
    root.add(put(rbox(0.0024, 0.02, 0.0016, 0.0008, m.teal, 0, 0, 0), Math.sin(a) * 0.155, CY + Math.cos(a) * 0.155, 0.0885));
  }
  root.add(
    scatter(
      new BoxGeometry(0.15, 0.006, 0.004),
      m.dark,
      Array.from({ length: 9 }, (_, i) => ({ p: new Vector3(0, 0.07 + i * 0.016, -0.1795) })),
    ),
  );
  root.add(rbox(0.1, 0.018, 0.002, 0.0008, m.titanium, 0.17, 0.03, 0.1905, 1));
  for (let i = 0; i < 3; i++) root.add(rbox(0.01, 0.006, 0.002, 0.001, i < 2 ? m.teal : m.tealDim, -0.2 + i * 0.022, 0.03, 0.1905, 1));
  for (const x of [-0.26, 0.26]) for (const z of [-0.15, 0.15]) root.add(put(cyl(0.022, 0.026, 0.01, m.rubber, 0, 0, 0, 20), x, 0.0, z));
  for (const x of [-0.07, 0.07]) root.add(rbox(0.006, 0.006, 0.44, 0.002, m.titaniumBare, x, 0.2705, 0.02, 1));

  const update = (t: number) => {
    rotor.rotation.z = t * 0.5;
  };
  update(0);
  return { group, update };
}
