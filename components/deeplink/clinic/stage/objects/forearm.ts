/**
 * Lobby: a cybernetic forearm and hand on a display stand. A carbon shell in two halves with a titanium inlay and a
 * teal status slot, a titanium wrist coupling on eight screws, a palm of dark anodised aluminium and five fingers of
 * three segments each, every knuckle a machined titanium pin. The fingers breathe a little; the stand holds the arm
 * upright by a cup at its elbow end.
 */
import { Group, SplineCurve, Vector2, Vector3 } from 'three';
import { cyl, lathe, lift, capsule, rbox, ringProfile, screws, solid, type Built, type Mats } from '../kit';

const SCALE = 2.8;

/** Radius of the forearm shell at height y (metres), a smooth belly tapering to the wrist. */
const SHELL = new SplineCurve([
  new Vector2(0.033, 0.105),
  new Vector2(0.035, 0.15),
  new Vector2(0.0355, 0.2),
  new Vector2(0.0335, 0.255),
  new Vector2(0.0292, 0.3),
  new Vector2(0.0262, 0.328),
]);
const shellPoints = (y0: number, y1: number, grow = 0): [number, number][] =>
  SHELL.getPoints(120)
    .filter((p) => p.y >= y0 - 1e-4 && p.y <= y1 + 1e-4)
    .map((p) => [p.x + grow, p.y] as [number, number]);

export function buildForearm(m: Mats): Built {
  const group = new Group();
  const root = new Group();
  root.scale.setScalar(SCALE);
  group.add(root);

  // Stand: a weighted foot, a post and a cup that takes the cut end of the forearm.
  root.add(
    lathe(
      [
        [0, 0],
        [0.1, 0],
        [0.1, 0.006],
        [0.094, 0.013],
        [0.05, 0.019],
        [0.022, 0.024],
        [0.018, 0.027],
        [0, 0.027],
      ],
      m.graphite,
      48,
    ),
  );
  root.add(cyl(0.0125, 0.0125, 0.058, m.titaniumBare, 0, 0.056, 0, 24));
  root.add(
    lathe(
      [
        [0.0, 0.082],
        [0.018, 0.082],
        [0.034, 0.088],
        [0.054, 0.098],
        [0.058, 0.1],
        [0.058, 0.108],
        [0.052, 0.108],
        [0.044, 0.1],
        [0.0, 0.1],
      ],
      m.aluminium,
      40,
    ),
  );
  root.add(screws(m, 0.0035, Array.from({ length: 6 }, (_, i) => {
    const a = (i / 6) * Math.PI * 2;
    return { p: new Vector3(Math.cos(a) * 0.058, 0.104, Math.sin(a) * 0.058), n: new Vector3(Math.cos(a), 0, Math.sin(a)) };
  })));

  // Forearm: two carbon halves with a transverse seam, a dark core, a titanium front inlay and its teal slot.
  const arm = new Group();
  arm.scale.z = 0.82;
  root.add(arm);
  arm.add(solid([[0.031, 0.105], ...shellPoints(0.105, 0.328, -0.0035)], m.aluminium, 36));
  const cut = 0.34;
  arm.add(lathe(shellPoints(0.108, 0.214), m.carbon, 56, cut, Math.PI * 2 - cut * 2));
  arm.add(lathe(shellPoints(0.222, 0.328), m.carbon, 56, cut, Math.PI * 2 - cut * 2));
  arm.add(lathe(shellPoints(0.108, 0.214, 0.0007), m.titanium, 20, -cut + 0.03, (cut - 0.03) * 2));
  arm.add(lathe(shellPoints(0.222, 0.328, 0.0007), m.titanium, 20, -cut + 0.03, (cut - 0.03) * 2));
  arm.add(lathe(shellPoints(0.214, 0.222, 0.0012), m.titaniumBare, 40));
  // Machined rim strips down both cut edges of each carbon half, and a raised rib line along the back of the shell.
  for (const [y0, y1] of [[0.108, 0.214], [0.222, 0.328]] as const) {
    for (const a of [cut - 0.03, Math.PI * 2 - cut - 0.012]) arm.add(lathe(shellPoints(y0, y1, 0.0009), m.titaniumBare, 3, a, 0.042));
    arm.add(lathe(shellPoints(y0 + 0.004, y1 - 0.004, 0.0013), m.titanium, 3, Math.PI - 0.025, 0.05));
  }
  // Teal slot in the inlay.
  const slot = rbox(0.0045, 0.045, 0.0035, 0.0015, m.teal, 0, 0.268, 0.0295);
  root.add(slot);
  // Elbow flange and its screws.
  root.add(lift(lathe(ringProfile(0.0, 0.0425, 0.008), m.titanium, 40), 0.108));
  root.add(screws(m, 0.0028, Array.from({ length: 8 }, (_, i) => {
    const a = (i / 8) * Math.PI * 2 + 0.2;
    return { p: new Vector3(Math.cos(a) * 0.0385, 0.112, Math.sin(a) * 0.0385 * 0.82), n: new Vector3(0, 1, 0) };
  })));

  // Wrist coupling: two titanium rings round a teal light gap, eight screws on the lower one.
  root.add(lift(lathe(ringProfile(0, 0.0305, 0.014), m.titanium, 40), 0.3365));
  root.add(cyl(0.0292, 0.0292, 0.0022, m.teal, 0, 0.3445, 0, 40));
  root.add(lift(lathe(ringProfile(0, 0.0285, 0.007), m.titaniumBare, 40), 0.3495));
  root.add(screws(m, 0.0024, Array.from({ length: 8 }, (_, i) => {
    const a = (i / 8) * Math.PI * 2;
    return { p: new Vector3(Math.cos(a) * 0.0305, 0.3365, Math.sin(a) * 0.0305), n: new Vector3(Math.cos(a), 0, Math.sin(a)) };
  })));

  // Palm.
  const palm = new Group();
  palm.position.y = 0.41;
  palm.scale.setScalar(1.25);
  root.add(palm);
  palm.add(rbox(0.076, 0.1, 0.03, 0.009, m.polymer, 0, 0, 0, 4));
  // Articulated palm plates, front and back: overlapping lamellae on hinge pins, each a bevelled titanium blade with a dark
  // gap beneath it, like the plates of a gauntlet.
  for (const face of [-1, 1] as const) {
    const n = face < 0 ? 5 : 4;
    const span = face < 0 ? 0.078 : 0.066;
    for (let i = 0; i < n; i++) {
      const y = span / 2 - ((i + 0.5) * span) / n + (face < 0 ? 0.002 : -0.006);
      const h = (span / n) * 1.12;
      const plate = rbox(0.056 - 0.002 * Math.abs(i - (n - 1) / 2), h, 0.0036, 0.0016, i % 2 ? m.titaniumBare : m.titanium, 0, y, face * 0.0158, 3);
      plate.rotation.x = face * -0.1;
      palm.add(plate);
      palm.add(rbox(0.058, h * 0.82, 0.0016, 0.0006, m.dark, 0, y - h * 0.08, face * 0.0146, 1));
    }
    const pin = cyl(0.0016, 0.0016, 0.064, m.titaniumBare, 0, face < 0 ? 0.04 : 0.028, face * 0.0178, 10);
    pin.rotation.z = Math.PI / 2;
    palm.add(pin);
    palm.add(rbox(0.004, 0.036, 0.0018, 0.0008, m.tealDim, 0, -0.034, face * 0.0188, 1));
  }
  palm.add(rbox(0.004, 0.02, 0.004, 0.0015, m.teal, 0.022, 0.034, -0.0178));
  palm.add(screws(m, 0.0022, [
    { p: new Vector3(-0.024, 0.032, -0.0175), n: new Vector3(0, 0, -1) },
    { p: new Vector3(0.0, 0.032, -0.0175), n: new Vector3(0, 0, -1) },
    { p: new Vector3(-0.024, -0.028, -0.0175), n: new Vector3(0, 0, -1) },
    { p: new Vector3(0.024, -0.028, -0.0175), n: new Vector3(0, 0, -1) },
  ]));

  // Fingers.
  type FingerSpec = { x: number; len: [number, number, number]; r: number; splay: number; curl: [number, number, number] };
  const specs: FingerSpec[] = [
    { x: 0.029, len: [0.039, 0.025, 0.02], r: 0.0082, splay: -0.07, curl: [0.2, 0.34, 0.26] },
    { x: 0.0095, len: [0.045, 0.029, 0.022], r: 0.0092, splay: -0.02, curl: [0.14, 0.3, 0.22] },
    { x: -0.0095, len: [0.042, 0.027, 0.021], r: 0.0092, splay: 0.03, curl: [0.18, 0.34, 0.24] },
    { x: -0.028, len: [0.033, 0.021, 0.0175], r: 0.0078, splay: 0.09, curl: [0.26, 0.4, 0.28] },
  ];
  const joints: Group[][] = [];
  const baseCurls: number[][] = [];
  const makeFinger = (parent: Group, len: [number, number, number], r: number, curl: [number, number, number]) => {
    const js: Group[] = [];
    let host = parent;
    len.forEach((l, i) => {
      const j = new Group();
      j.rotation.x = curl[i]!;
      host.add(j);
      js.push(j);
      const rr = r * (1 - i * 0.07);
      const pin = cyl(rr * 1.06, rr * 1.06, rr * 2.5, m.titanium, 0, 0, 0, 14);
      pin.rotation.z = Math.PI / 2;
      j.add(pin);
      j.add(capsule(rr, Math.max(0.001, l - rr * 2 - 0.004), m.polymer, 0, l / 2, 0, 10));
      j.add(rbox(rr * 1.25, l * 0.62, 0.0026, 0.001, m.titanium, 0, l * 0.5, -rr * 0.92));
      if (i === 2) {
        const pad = capsule(rr * 0.78, rr * 0.9, m.rubber, 0, l - rr * 0.9, rr * 0.45, 10);
        pad.scale.set(1, 1, 0.75);
        j.add(pad);
      }
      const next = new Group();
      next.position.y = l;
      j.add(next);
      host = next;
    });
    joints.push(js);
    baseCurls.push([...curl]);
  };
  for (const s of specs) {
    const f = new Group();
    f.position.set(s.x, 0.05, 0.001);
    f.rotation.z = s.splay;
    palm.add(f);
    makeFinger(f, s.len, s.r, s.curl);
  }
  // Thumb: a short metacarpal wedge and two phalanges, turned across the palm.
  const thumb = new Group();
  thumb.position.set(-0.04, -0.022, 0.006);
  thumb.rotation.set(0.15, -0.55, 0.78);
  palm.add(thumb);
  thumb.add(cyl(0.0115, 0.0135, 0.03, m.aluminium, 0, 0.012, 0, 16));
  const tj = new Group();
  tj.position.y = 0.028;
  thumb.add(tj);
  makeFinger(tj, [0.032, 0.026, 0.021], 0.0098, [0.12, 0.3, 0.3]);

  const update = (t: number) => {
    joints.forEach((js, fi) => {
      js.forEach((j, ji) => {
        j.rotation.x = baseCurls[fi]![ji]! + 0.07 * Math.sin(t * 0.7 + fi * 0.6) * (ji + 1) * 0.6;
      });
    });
  };
  update(0);
  return { group, update };
}
