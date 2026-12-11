/**
 * Theatre: a surgical light head on a short articulated arm. A round head of 61 LEDs on a graphite plate behind a
 * titanium trim ring, a polymer shell with vent slots, a sterilisable centre handle, held in a U yoke on two pivot
 * knobs; shoulder and elbow joints in aluminium with teal rings; a lead running down the column to a weighted base.
 */
import { CatmullRomCurve3, CylinderGeometry, Group, Mesh, TorusGeometry, TubeGeometry, Vector3, BoxGeometry } from 'three';
import { capsule, cyl, lathe, lift, ringProfile, scatter, solid, torus, type Built, type Mats } from '../kit';

const SCALE = 1.35;
const COLX = -0.2;

export function buildLamp(m: Mats): Built {
  const group = new Group();
  const root = new Group();
  root.scale.setScalar(SCALE);
  group.add(root);

  // Base and column.
  const base = new Group();
  base.position.x = COLX;
  root.add(base);
  base.add(
    lathe(
      [
        [0, 0],
        [0.14, 0],
        [0.14, 0.012],
        [0.128, 0.026],
        [0.05, 0.034],
        [0.03, 0.045],
        [0, 0.045],
      ],
      m.graphite,
      56,
    ),
  );
  const seam = torus(0.134, 0.0022, m.teal, 72, 8);
  seam.rotation.x = Math.PI / 2;
  seam.position.y = 0.014;
  base.add(seam);
  base.add(cyl(0.02, 0.022, 0.64, m.titaniumBare, 0, 0.36, 0, 28));
  base.add(lift(lathe(ringProfile(0, 0.03, 0.02), m.aluminium, 28), 0.06));
  base.add(lift(lathe(ringProfile(0, 0.036, 0.075), m.aluminium, 40), 0.73));
  const shoulderRing = torus(0.0365, 0.0016, m.teal, 48, 6);
  shoulderRing.rotation.x = Math.PI / 2;
  shoulderRing.position.y = 0.77;
  base.add(shoulderRing);

  // Arms and joints.
  const arm1 = cyl(0.015, 0.015, 0.18, m.titanium, COLX + 0.09, 0.765, 0, 24);
  arm1.rotation.z = Math.PI / 2;
  root.add(arm1);
  const sleeve = cyl(0.02, 0.02, 0.05, m.aluminium, COLX + 0.04, 0.765, 0, 24);
  sleeve.rotation.z = Math.PI / 2;
  root.add(sleeve);
  root.add(lift(lathe(ringProfile(0, 0.03, 0.07), m.aluminium, 40), 0.765).translateX(-0.02));
  const elbowRing = torus(0.0305, 0.0016, m.teal, 48, 6);
  elbowRing.rotation.x = Math.PI / 2;
  elbowRing.position.set(-0.02, 0.8, 0);
  root.add(elbowRing);
  const arm2 = cyl(0.014, 0.014, 0.13, m.titanium, 0.04, 0.765, 0.02, 24);
  arm2.rotation.z = Math.PI / 2;
  arm2.rotation.y = -0.2;
  root.add(arm2);

  // Head and yoke, centred under the arm and turned to face the room.
  const HC = new Vector3(0.1, 0.5, 0.05);
  const yoke = new Mesh(new TorusGeometry(0.235, 0.011, 12, 56, Math.PI), m.titanium);
  yoke.position.copy(HC);
  root.add(yoke);
  root.add(lift(cyl(0.02, 0.02, 0.04, m.aluminium, HC.x, 0, HC.z, 24), HC.y + 0.236));
  const connector = cyl(0.014, 0.014, 0.05, m.titanium, 0.06, 0.765, 0.04, 20);
  connector.rotation.z = Math.PI / 2;
  root.add(connector);
  const post = cyl(0.012, 0.012, 0.03, m.titanium, HC.x, HC.y + 0.25, HC.z, 20);
  root.add(post);
  for (const sx of [-1, 1]) {
    const knob = cyl(0.028, 0.028, 0.022, m.aluminium, HC.x + sx * 0.235, HC.y, HC.z, 28);
    knob.rotation.z = Math.PI / 2;
    root.add(knob);
    const cap = cyl(0.018, 0.018, 0.006, m.titanium, HC.x + sx * 0.249, HC.y, HC.z, 28);
    cap.rotation.z = Math.PI / 2;
    root.add(cap);
  }

  const head = new Group();
  head.position.copy(HC);
  head.rotation.x = -0.98;
  root.add(head);
  head.add(
    solid(
      [
        [0.2, -0.035],
        [0.21, -0.027],
        [0.21, 0.018],
        [0.192, 0.04],
        [0.12, 0.052],
        [0.04, 0.058],
      ],
      m.polymer,
      72,
    ),
  );
  head.add(lift(lathe(ringProfile(0.165, 0.206, 0.007), m.titanium, 72), -0.0365));
  head.add(lift(cyl(0.168, 0.168, 0.004, m.graphite, 0, 0, 0, 64), -0.034));
  // LEDs: 61 in five rings, each a white emitter in a titanium bezel.
  const emit = new CylinderGeometry(0.0098, 0.0098, 0.004, 10);
  const bezel = new CylinderGeometry(0.0125, 0.0125, 0.0034, 10);
  const spots: { p: Vector3; n: Vector3 }[] = [{ p: new Vector3(0, -0.037, 0), n: new Vector3(0, -1, 0) }];
  for (let k = 1; k <= 4; k++) {
    for (let i = 0; i < 6 * k; i++) {
      const a = (i / (6 * k)) * Math.PI * 2 + k * 0.2;
      spots.push({ p: new Vector3(Math.cos(a) * 0.033 * k, -0.037, Math.sin(a) * 0.033 * k), n: new Vector3(0, -1, 0) });
    }
  }
  head.add(scatter(emit, m.white, spots.map((s) => ({ ...s, p: s.p.clone().setY(-0.0385) }))));
  head.add(scatter(bezel, m.titaniumBare, spots));
  // The sterilisable handle.
  head.add(lift(cyl(0.03, 0.026, 0.07, m.polymer, 0, 0, 0, 36), -0.07));
  head.add(lift(lathe(ringProfile(0.0, 0.0305, 0.006), m.titanium, 36), -0.045));
  head.add(lift(cyl(0.0265, 0.0265, 0.004, m.dark, 0, 0, 0, 36), -0.098));
  for (let i = 0; i < 3; i++) head.add(lift(lathe(ringProfile(0.0268, 0.0292, 0.0024), m.graphite, 36), -0.058 - i * 0.012));
  // Vent slots round the back, three teal status lamps on the rim.
  head.add(
    scatter(
      new BoxGeometry(0.004, 0.003, 0.034),
      m.dark,
      Array.from({ length: 28 }, (_, i) => {
        const a = (i / 28) * Math.PI * 2;
        return { p: new Vector3(Math.cos(a) * 0.125, 0.0495, Math.sin(a) * 0.125), n: new Vector3(Math.cos(a) * 0.35, 1, Math.sin(a) * 0.35), spin: -a + Math.PI / 2 };
      }),
    ),
  );
  for (const a of [-0.2, 0, 0.2]) {
    const lamp = capsule(0.0042, 0.012, m.teal, Math.sin(a) * 0.19, -0.038, -Math.cos(a) * 0.19, 8);
    lamp.rotation.z = Math.PI / 2;
    lamp.rotation.y = a;
    head.add(lamp);
  }

  // The lead: from the yoke over the arm and down the column to the base.
  const cable = new Mesh(
    new TubeGeometry(
      new CatmullRomCurve3([
        new Vector3(0.1, 0.78, 0.05),
        new Vector3(0.0, 0.84, 0.03),
        new Vector3(COLX + 0.02, 0.84, 0.03),
        new Vector3(COLX + 0.03, 0.78, 0.03),
        new Vector3(COLX + 0.032, 0.5, 0.03),
        new Vector3(COLX + 0.03, 0.12, 0.025),
        new Vector3(COLX + 0.05, 0.045, 0.06),
      ]),
      60,
      0.0048,
      8,
    ),
    m.rubber,
  );
  root.add(cable);

  return { group };
}
