/**
 * Recovery: a handheld calibration injector standing upright in its charging dock. A white polymer body with a knurled dial
 * cap, grip rings, a small teal screen and button, a graduated glass window over the cartridge, a titanium nose and a steel
 * needle shroud and tip. The dock is a weighted foot, a charging cup with contact pins and a light ring, a rear spine and two
 * open clamp rings that hold the body, with a lead running off to a gland.
 */
import { BoxGeometry, CatmullRomCurve3, CylinderGeometry, Group, Mesh, TubeGeometry, Vector3 } from 'three';
import { capsule, cyl, gland, lathe, lift, rbox, ringProfile, scatter, solid, torus, type Built, type Mats } from '../kit';

const SCALE = 4.0;
/** Height of the device's origin above the foot: its dial cap (at -0.15) sits in the charging cup. */
const DEV_Y = 0.205;

export function buildInjector(m: Mats): Built {
  const group = new Group();
  const root = new Group();
  root.scale.setScalar(SCALE);
  group.add(root);

  // Foot: a weighted disc, a step, and the charging cup with its light ring and contact pins.
  root.add(
    lathe(
      [
        [0, 0],
        [0.108, 0],
        [0.108, 0.008],
        [0.1, 0.018],
        [0.07, 0.024],
        [0.052, 0.034],
        [0.0, 0.034],
      ],
      m.graphite,
      64,
    ),
  );
  root.add(lift(lathe(ringProfile(0.0, 0.056, 0.02, 0.003), m.aluminium, 48), 0.044));
  root.add(
    lathe(
      [
        [0.0285, 0.054],
        [0.0285, 0.066],
        [0.0305, 0.072],
        [0.0455, 0.072],
        [0.0455, 0.054],
      ],
      m.titanium,
      48,
    ),
  );
  const podiumLight = torus(0.0975, 0.0022, m.teal, 72, 6);
  podiumLight.rotation.x = Math.PI / 2;
  podiumLight.position.y = 0.0245;
  root.add(podiumLight);
  root.add(
    scatter(
      new CylinderGeometry(0.0016, 0.0016, 0.008, 8),
      m.titaniumBare,
      Array.from({ length: 8 }, (_, i) => {
        const a = (i / 8) * Math.PI * 2;
        return { p: new Vector3(Math.cos(a) * 0.022, 0.074, Math.sin(a) * 0.022) };
      }),
    ),
  );
  // Rear spine, with a charge-level bar (five cells), and two open clamp rings that take the body.
  root.add(rbox(0.026, 0.3, 0.03, 0.008, m.titanium, 0, 0.18, -0.05, 3));
  for (let i = 0; i < 5; i++) root.add(rbox(0.0024, 0.012, 0.003, 0.001, i < 4 ? m.teal : m.tealDim, 0, 0.255 + i * 0.017, -0.0315 + 0.0006, 1));
  for (const y of [0.135, 0.225]) {
    root.add(rbox(0.032, 0.026, 0.03, 0.007, m.graphite, 0, y, -0.0375, 2));
    root.add(lift(lathe(ringProfile(0.0258, 0.0335, 0.018, 0.003), m.titanium, 40, 0.65, Math.PI * 2 - 1.3), y));
    root.add(lift(lathe(ringProfile(0.0252, 0.0262, 0.014, 0.0005), m.rubber, 40, 0.65, Math.PI * 2 - 1.3), y));
  }
  const g = gland(m, 0.011, 0.028);
  g.position.set(0.026, 0.07, -0.05);
  g.rotation.z = -Math.PI / 2;
  root.add(g);
  root.add(
    new Mesh(
      new TubeGeometry(
        new CatmullRomCurve3([new Vector3(0.056, 0.07, -0.05), new Vector3(0.082, 0.062, -0.06), new Vector3(0.1, 0.03, -0.07), new Vector3(0.09, 0.0, -0.1)]),
        28,
        0.0055,
        8,
      ),
      m.rubber,
    ),
  );

  // The device: built about Y with the tip at +Y, then laid down along the dock.
  const dev = new Group();
  dev.position.set(0, DEV_Y, 0);
  root.add(dev);
  // dial cap with a knurled rim
  dev.add(solid([[0.0205, -0.15], [0.0215, -0.147], [0.0215, -0.12], [0.0205, -0.117]], m.aluminium, 48));
  dev.add(
    scatter(
      new BoxGeometry(0.0018, 0.03, 0.0016),
      m.dark,
      Array.from({ length: 36 }, (_, i) => {
        const a = (i / 36) * Math.PI * 2;
        return { p: new Vector3(Math.cos(a) * 0.0216, -0.1335, Math.sin(a) * 0.0216), spin: -a };
      }),
    ),
  );
  const dialLight = torus(0.0245, 0.0007, m.teal, 48, 6);
  dialLight.rotation.x = Math.PI / 2;
  dialLight.position.y = -0.116;
  dev.add(dialLight);
  // main body
  dev.add(
    solid(
      [
        [0.0225, -0.116],
        [0.0242, -0.108],
        [0.0248, -0.07],
        [0.0248, -0.02],
        [0.0242, -0.017],
      ],
      m.polymer,
      56,
    ),
  );
  for (let i = 0; i < 5; i++) dev.add(lathe(ringProfile(0.0244, 0.0255, 0.0032, 0.0008), m.graphite, 40).translateY(-0.106 + i * 0.0065));
  // window section: graphite sleeve, a glass slot and the cartridge behind it
  dev.add(solid([[0.0242, -0.017], [0.0248, -0.012], [0.0248, 0.046], [0.0242, 0.05]], m.graphite, 56));
  dev.add(cyl(0.0108, 0.0108, 0.052, m.tealDim, 0, 0.016, 0.0, 24));
  dev.add(rbox(0.017, 0.062, 0.0044, 0.0018, m.glassWindow, 0, 0.016, 0.0243, 3));
  dev.add(
    scatter(
      new BoxGeometry(0.006, 0.0012, 0.0012),
      m.dark,
      Array.from({ length: 7 }, (_, i) => ({ p: new Vector3(-0.0135, -0.006 + i * 0.0085, 0.0248) })),
    ),
  );
  // graduations beside the window, a dose counter strip and a safety collar
  dev.add(
    scatter(
      new BoxGeometry(0.0055, 0.0007, 0.0012),
      m.dark,
      Array.from({ length: 11 }, (_, i) => ({ p: new Vector3(0.0105, -0.0135 + i * 0.0058, 0.0249), s: i % 5 === 0 ? 1.8 : 1 })),
    ),
  );
  dev.add(lift(lathe(ringProfile(0.0247, 0.0262, 0.006, 0.0012), m.aluminium, 48), 0.056));
  dev.add(lift(lathe(ringProfile(0.0262, 0.0264, 0.0012, 0.0003), m.teal, 48), 0.0495));
  // screen, button and a serial strip on the body
  dev.add(rbox(0.019, 0.034, 0.0022, 0.0012, m.screen, 0, -0.075, 0.0251));
  for (let i = 0; i < 3; i++) dev.add(rbox(0.011 - i * 0.002, 0.0016, 0.0008, 0.0004, m.teal, -0.0015 - i * 0.001, -0.066 - i * 0.0075, 0.0265));
  dev.add(capsule(0.0042, 0.006, m.graphite, 0, -0.04, 0.0252, 10).rotateZ(Math.PI / 2));
  dev.add(rbox(0.0042, 0.0042, 0.0012, 0.0006, m.teal, 0, -0.04, 0.0262));
  dev.add(rbox(0.008, 0.026, 0.0008, 0.0003, m.graphite, 0.0, -0.036, -0.0249));
  // nose, shroud, needle
  dev.add(solid([[0.0242, 0.05], [0.0236, 0.054], [0.0215, 0.064], [0.0125, 0.094], [0.0105, 0.1]], m.steel, 56));
  dev.add(lathe(ringProfile(0.0236, 0.0255, 0.0026, 0.0007), m.aluminium, 56).translateY(0.0545));
  dev.add(solid([[0.0082, 0.1], [0.0082, 0.119], [0.0072, 0.121]], m.aluminium, 28));
  dev.add(cyl(0.00115, 0.00115, 0.04, m.steel, 0, 0.14, 0, 12));
  dev.add(cyl(0.0001, 0.00115, 0.004, m.steel, 0, 0.162, 0, 12));

  return { group };
}
