/**
 * Recovery: a handheld calibration injector resting on its dock. A white polymer body with a knurled dial cap, grip rings,
 * a small teal screen and button, a glass window over the cartridge, a titanium nose and a steel needle shroud and tip.
 * The dock is a dark aluminium slab with two half-ring saddles, a rear charging block and a gland with its lead.
 */
import { BoxGeometry, CatmullRomCurve3, Group, Mesh, TorusGeometry, TubeGeometry, Vector3 } from 'three';
import { capsule, cyl, gland, lathe, rbox, ringProfile, scatter, solid, torus, type Built, type Mats } from '../kit';

const SCALE = 2.9;
const TILT = (20 * Math.PI) / 180;
const CY = 0.118;

export function buildInjector(m: Mats): Built {
  const group = new Group();
  const root = new Group();
  root.scale.setScalar(SCALE);
  group.add(root);

  // A short podium lifts the dock to where the eye is.
  root.add(
    solid(
      [
        [0.13, 0],
        [0.13, 0.008],
        [0.1, 0.03],
        [0.094, 0.1],
      ],
      m.satin,
      56,
    ),
  );
  const podiumLight = torus(0.1, 0.0022, m.teal, 72, 6);
  podiumLight.rotation.x = Math.PI / 2;
  podiumLight.position.y = 0.092;
  root.add(podiumLight);
  const lifted = new Group();
  lifted.position.y = 0.1;
  root.add(lifted);

  // The dock.
  lifted.add(rbox(0.31, 0.03, 0.19, 0.01, m.aluminium, 0, 0.015, 0, 4));
  lifted.add(rbox(0.302, 0.003, 0.182, 0.001, m.graphite, 0, 0.031, 0, 1));
  lifted.add(rbox(0.26, 0.0025, 0.004, 0.001, m.teal, 0, 0.0305, 0.087));
  lifted.add(rbox(0.06, 0.11, 0.05, 0.012, m.graphite, -0.135, 0.085, -0.02, 3));
  lifted.add(rbox(0.066, 0.004, 0.0012, 0.0005, m.teal, -0.135, 0.12, 0.0055));
  const g = gland(m, 0.011, 0.028);
  g.position.set(-0.168, 0.075, -0.02);
  g.rotation.z = Math.PI / 2;
  lifted.add(g);
  lifted.add(
    new Mesh(
      new TubeGeometry(
        new CatmullRomCurve3([new Vector3(-0.2, 0.075, -0.02), new Vector3(-0.232, 0.07, -0.03), new Vector3(-0.25, 0.04, -0.06), new Vector3(-0.2, 0.0345, -0.12)]),
        28,
        0.0055,
        8,
      ),
      m.rubber,
    ),
  );

  // Saddles: a post and a half-ring each, the ring's plane square to the body's axis.
  const d = new Vector3(Math.cos(TILT), Math.sin(TILT), 0);
  const at = (s: number) => new Vector3(0, CY, 0).addScaledVector(d, s);
  for (const s of [-0.075, 0.055]) {
    const p = at(s);
    const post = rbox(0.03, p.y - 0.035 - 0.03 + 0.004, 0.052, 0.006, m.graphite, p.x, (0.035 + p.y - 0.03) / 2, 0, 2);
    lifted.add(post);
    const ring = new Group();
    ring.position.copy(p);
    ring.rotation.z = TILT;
    const arc = new Mesh(new TorusGeometry(0.0305, 0.0062, 10, 28, Math.PI), m.titanium);
    arc.rotation.y = Math.PI / 2;
    ring.add(arc);
    lifted.add(ring);
    const lip = new Mesh(new TorusGeometry(0.0305, 0.0045, 8, 24, Math.PI), m.rubber);
    lip.rotation.y = Math.PI / 2;
    ring.add(lip);
  }

  // The device: built about Y with the tip at +Y, then laid down along the dock.
  const dev = new Group();
  dev.position.set(0, CY, 0);
  dev.rotation.z = -(Math.PI / 2 - TILT);
  lifted.add(dev);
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
  // screen, button and a serial strip on the body
  dev.add(rbox(0.019, 0.034, 0.0022, 0.0012, m.screen, 0, -0.075, 0.0251));
  for (let i = 0; i < 3; i++) dev.add(rbox(0.011 - i * 0.002, 0.0016, 0.0008, 0.0004, m.teal, -0.0015 - i * 0.001, -0.066 - i * 0.0075, 0.0265));
  dev.add(capsule(0.0042, 0.006, m.graphite, 0, -0.04, 0.0252, 10).rotateZ(Math.PI / 2));
  dev.add(rbox(0.0042, 0.0042, 0.0012, 0.0006, m.teal, 0, -0.04, 0.0262));
  dev.add(rbox(0.008, 0.026, 0.0008, 0.0003, m.graphite, 0.0, -0.036, -0.0249));
  // nose, shroud, needle
  dev.add(solid([[0.0242, 0.05], [0.0236, 0.054], [0.0215, 0.064], [0.0125, 0.094], [0.0105, 0.1]], m.titanium, 56));
  dev.add(lathe(ringProfile(0.0236, 0.0255, 0.0026, 0.0007), m.aluminium, 56).translateY(0.0545));
  dev.add(solid([[0.0082, 0.1], [0.0082, 0.119], [0.0072, 0.121]], m.aluminium, 28));
  dev.add(cyl(0.00115, 0.00115, 0.04, m.steel, 0, 0.14, 0, 12));
  dev.add(cyl(0.0001, 0.00115, 0.004, m.steel, 0, 0.162, 0, 12));

  return { group };
}
