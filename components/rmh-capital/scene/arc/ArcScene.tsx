/**
 * The company arc as a strip of bond paper rising through the six businesses (in `BUSINESS_IDS` order). A thin
 * emerald-to-cobalt ink line is printed along it, each business is a paper token standing on it, and the current
 * one rises on a hairline and takes the ink's colour. The camera rides the ribbon:
 *
 * - `p` (0 to 1) when given;
 * - else the stack's progress `tape.stacks[stackId].p` when `stackId` is given and the stack exists;
 * - else the station `current` when given;
 * - else the tape's overall progress.
 *
 * `span` frames the same few stations whatever the host's shape (a pinned aside); `distance` is the older control
 * (close ride to overview).
 *
 * One key light and a soft contact shadow; no text in WebGL (the names are the page's own DOM).
 */
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useFrame, useThree } from '@react-three/fiber';
import { ContactShadows } from '@react-three/drei';
import {
  BufferGeometry,
  CatmullRomCurve3,
  Color,
  CylinderGeometry,
  DoubleSide,
  Float32BufferAttribute,
  MeshBasicMaterial,
  MeshStandardMaterial,
  Quaternion,
  TubeGeometry,
  Vector3,
} from 'three';
import type { Group, Mesh, PerspectiveCamera } from 'three';
import { BUSINESS_IDS } from '../../content/businesses';
import { arcColor } from '../../ui/arc-math';
import { useScene } from '../context';
import type { SceneProps } from '../context';
import { damp } from '../pointer';
import { cameraOnRibbon, fitDistance, inkLine, ribbonFrame, ribbonMesh, spanDistance } from './ribbon-math';

export interface ArcSceneProps extends SceneProps {
  /** The stack whose progress the camera rides. */
  stackId?: string;
  /** The station (0 to 5) that rises and takes the ink. */
  current?: number;
  /** An explicit camera position along the ribbon, 0 to 1 (overrides the stack and `current`). */
  p?: number;
  /** Camera distance: 1 rides close, about 2.4 shows the whole ribbon in a wide strip. Default 1. */
  distance?: number;
  /**
   * Ride at the distance that shows about this many stations across the host, whatever its shape (overrides
   * `distance`): the same framing in a tall aside and a wide strip. About 3 keeps the neighbours in view.
   */
  span?: number;
}

const COUNT = BUSINESS_IDS.length;
const PAPER = '#f6f7f3';
const BOTTLE = '#0f3b2e';
const TOKEN_EDGE = '#1d4a3c';
const TOKEN_TOP = '#dde7e0';
const LIFT = 0.42;
/** The current token grows by this much as it rises, so it reads at a glance among the five at rest. */
const GROW = 0.35;
const SHADOW_SCALE: [number, number] = [14, 6];

function useRibbonGeometry() {
  return useMemo(() => {
    const mesh = ribbonMesh(COUNT);
    const g = new BufferGeometry();
    g.setAttribute('position', new Float32BufferAttribute(mesh.positions, 3));
    g.setIndex(mesh.indices);
    for (const group of mesh.groups) g.addGroup(group.start, group.count, group.materialIndex);
    g.computeVertexNormals();
    return g;
  }, []);
}

function useInkGeometry() {
  return useMemo(() => {
    const pts = inkLine(COUNT).map((p) => new Vector3(...p));
    const tube = new TubeGeometry(new CatmullRomCurve3(pts), 220, 0.011, 6, false);
    // Emerald to cobalt along x, as the 2D arc.
    const pos = tube.getAttribute('position');
    const xs = pts.map((p) => p.x);
    const min = Math.min(...xs);
    const max = Math.max(...xs);
    const colors: number[] = [];
    const c = new Color();
    for (let i = 0; i < pos.count; i++) {
      const f = (pos.getX(i) - min) / (max - min || 1);
      c.set(arcColor(f * (COUNT - 1), COUNT - 1));
      colors.push(c.r, c.g, c.b);
    }
    tube.setAttribute('color', new Float32BufferAttribute(colors, 3));
    return tube;
  }, []);
}

function Station({ index, current, onSettle }: { index: number; current: number | undefined; onSettle: () => void }) {
  const ctx = useScene();
  const group = useRef<Group>(null);
  const stem = useRef<Mesh>(null);
  const lift = useRef(0);
  const frame = useMemo(() => ribbonFrame(index, COUNT), [index]);
  const [x, y, z] = frame.point;
  // The token lies on the paper: its axis along the paper's face normal, a hair above the face.
  const tilt = useMemo(
    () => new Quaternion().setFromUnitVectors(new Vector3(0, 1, 0), new Vector3(...frame.up)),
    [frame],
  );
  const rest = useMemo(() => new Vector3(...frame.up).multiplyScalar(0.04).add(new Vector3(x, y, z)), [frame, x, y, z]);
  const ink = useMemo(() => new Color(arcColor(index, COUNT - 1)), [index]);
  const paper = useMemo(() => new Color(TOKEN_TOP), []);
  const edge = useMemo(() => new Color(TOKEN_EDGE), []);
  const top = useMemo(() => new MeshStandardMaterial({ color: TOKEN_TOP, roughness: 0.7 }), []);
  const side = useMemo(() => new MeshStandardMaterial({ color: TOKEN_EDGE, roughness: 0.6 }), []);
  const stemMat = useMemo(() => new MeshBasicMaterial({ color: ink }), [ink]);
  const geo = useMemo(() => new CylinderGeometry(0.17, 0.17, 0.07, 48), []);
  useEffect(
    () => () => {
      top.dispose();
      side.dispose();
      stemMat.dispose();
      geo.dispose();
    },
    [top, side, stemMat, geo],
  );

  useFrame((_, dt) => {
    const to = current === index ? 1 : 0;
    const next = damp(lift.current, to, 5, dt);
    const was = lift.current;
    lift.current = Math.abs(next - to) < 1e-3 ? to : next;
    if (lift.current !== to) ctx.invalidate();
    else if (was !== to) onSettle();
    const k = lift.current;
    // It rises straight up (world y) on an ink hairline.
    if (group.current) {
      group.current.position.set(rest.x, rest.y + k * LIFT, rest.z);
      group.current.scale.setScalar(1 + k * GROW);
    }
    if (stem.current) {
      stem.current.scale.y = Math.max(1e-3, k * LIFT);
      stem.current.position.set(rest.x, rest.y + (k * LIFT) / 2, rest.z);
      stem.current.visible = k > 0.01;
    }
    top.color.copy(paper).lerp(ink, k);
    side.color.copy(edge).lerp(ink, k * 0.85);
  });

  return (
    <>
      <mesh ref={stem} position={rest} material={stemMat} visible={false}>
        <cylinderGeometry args={[0.006, 0.006, 1, 8]} />
      </mesh>
      <group ref={group} position={rest} quaternion={tilt}>
        <mesh geometry={geo} material={[side, top, top]} />
      </group>
    </>
  );
}

export default function ArcScene({ stackId, current, p, distance = 1, span }: ArcSceneProps) {
  const ctx = useScene();
  const camera = useThree((s) => s.camera) as PerspectiveCamera;
  const size = useThree((s) => s.size);
  const ribbon = useRibbonGeometry();
  const ink = useInkGeometry();
  const paper = useMemo(() => new MeshStandardMaterial({ color: PAPER, roughness: 0.88, side: DoubleSide }), []);
  const cut = useMemo(() => new MeshStandardMaterial({ color: BOTTLE, roughness: 0.7, side: DoubleSide }), []);
  const inkMat = useMemo(() => new MeshBasicMaterial({ vertexColors: true }), []);
  const ride = useRef<number | null>(null);
  // The contact shadow is drawn once per epoch (a remount), not on every frame: a station coming to rest is the only
  // thing that changes what it shows.
  const [epoch, setEpoch] = useState(0);
  const settle = useCallback(() => setEpoch((e) => e + 1), []);
  useEffect(() => {
    ctx.invalidate();
  }, [ctx, epoch]);
  const look = useRef(new Vector3());

  useEffect(
    () => () => {
      ribbon.dispose();
      ink.dispose();
      paper.dispose();
      cut.dispose();
      inkMat.dispose();
    },
    [ribbon, ink, paper, cut, inkMat],
  );

  const aspect = size.width / Math.max(1, size.height);
  const reach = span ? spanDistance(span, aspect) : fitDistance(distance, aspect, COUNT);

  useFrame((_, dt) => {
    const tape = ctx.tape();
    const stack = stackId ? tape.stacks[stackId] : undefined;
    const to = p ?? (stack ? stack.p : current !== undefined ? current / Math.max(1, COUNT - 1) : tape.progress);
    const from = ride.current ?? to;
    const next = damp(from, to, 4, dt);
    ride.current = Math.abs(next - to) < 1e-4 ? to : next;
    if (ride.current !== to) ctx.invalidate();
    const pose = cameraOnRibbon(ride.current, COUNT, reach, span ? 0 : undefined, span);
    // The pointer leans the view a little, never more than a third of a station.
    camera.position.set(
      pose.position[0] + ctx.pointer.x * 0.35,
      pose.position[1] + ctx.pointer.y * 0.2,
      pose.position[2],
    );
    look.current.set(...pose.target);
    camera.lookAt(look.current);
  });

  useEffect(() => {
    camera.fov = 30;
    camera.near = 0.1;
    camera.far = 60;
    camera.updateProjectionMatrix();
    ctx.invalidate();
  }, [camera, ctx]);

  return (
    <>
      <ambientLight intensity={1.35} color="#f1f4ee" />
      <directionalLight position={[-4, 7, 5]} intensity={2.1} color="#fffdf6" />
      <mesh geometry={ribbon} material={[paper, cut]} />
      <mesh geometry={ink} material={inkMat} />
      {BUSINESS_IDS.map((id, i) => (
        <Station key={id} index={i} current={current} onSettle={settle} />
      ))}
      <ContactShadows
        frames={1}
        position={[0, -0.02, 0]}
        scale={SHADOW_SCALE}
        resolution={512}
        blur={2.6}
        far={3.2}
        opacity={0.32}
        color="#0a1f1a"
      />
    </>
  );
}
