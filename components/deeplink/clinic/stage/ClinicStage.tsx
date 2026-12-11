/**
 * The clinic walk's three.js stage (react-three-fiber), lazy-loaded by `ClinicScene.tsx` so three never enters another route's
 * bundle. The page's own loop owns time and the walk; this draws what it is told (`frame`) and only when asked: the canvas
 * is `frameloop="demand"` and the page calls `invalidate` once per frame while it runs, or once per settled room under Still.
 *
 * Cost: a 90 m hall of a few dozen draw calls (the hall is boxes and instanced meshes, the fixtures merged per material, one cabinet or dispenser per room), 61 to 250 triangles per fixture and at most three objects (the current room
 * and its neighbours) of up to ten thousand triangles each; one transmission pass while a glass lens is in view; no shadow
 * maps. Pixel ratio is capped at 1.5 (1.25 on a narrow screen) and steps down when `AdaptiveQuality` sees slow frames.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import { Canvas, useFrame, useThree } from '@react-three/fiber';
import { ACESFilmicToneMapping, Color, FogExp2, type Group, PMREMGenerator, type PerspectiveCamera, SRGBColorSpace, Vector3 } from 'three';
import { RoomEnvironment } from 'three/examples/jsm/environments/RoomEnvironment.js';
import AdaptiveQuality from '@/components/render/AdaptiveQuality';
import { governedDpr } from '@/lib/render/useRenderQuality';
import { clamp, lerp } from '@/lib/core/math';
import { ROOM_SPACING } from '../rooms';
import { buildCorridor, PRODUCT_SCALE, plinthAt } from './corridor';
import { disposeGeometry, makeMats, type Built, type Mats } from './kit';
import { buildFor } from './objects';
import type { StageProps } from './frame';

const D = ROOM_SPACING;
/** The far end of the hall: fog and clear colour. A little cooler and darker than the lit walls, so distance reads as depth. */
const GROUND = '#d6dde2';
const smooth = (a: number, b: number, x: number) => {
  const k = clamp((x - a) / (b - a), 0, 1);
  return k * k * (3 - 2 * k);
};
/** How far before its plinth the camera rests, in metres: the hall's start is this far before the first room. */
const REST = 3.8;
const side = (i: number) => (i % 2 === 0 ? 1 : -1);

/** The image-based light: three's own room, made into a prefiltered map at start. Nothing is downloaded. */
function Environment() {
  const gl = useThree((s) => s.gl);
  const scene = useThree((s) => s.scene);
  useEffect(() => {
    const pmrem = new PMREMGenerator(gl);
    const room = new RoomEnvironment();
    const target = pmrem.fromScene(room, 0.03);
    scene.environment = target.texture;
    scene.environmentIntensity = 0.8;
    return () => {
      scene.environment = null;
      target.dispose();
      pmrem.dispose();
      room.dispose();
    };
  }, [gl, scene]);
  return null;
}

/** The walk's camera: the path, the pointer look and the sideways shift, from `frame`. */
function Rig({ frame }: { frame: StageProps['frame'] }) {
  const camera = useThree((s) => s.camera) as PerspectiveCamera;
  const size = useThree((s) => s.size);
  const fw = useMemo(() => new Vector3(), []);
  useFrame(() => {
    const f = frame.current;
    const walk = clamp(f.walk, 0, f.rooms - 1);
    const i = Math.min(Math.floor(walk), f.rooms - 1);
    const fr = walk - i;
    const j = Math.min(i + 1, f.rooms - 1);
    // Positions in the corridor's own frame (forward is +Z), mirrored into three's at the end (forward is -Z).
    const rx = lerp(-side(i), -side(j), smooth(0.12, 0.88, fr)) * 0.75;
    const ry = 0.22 + 0.025 * Math.sin(walk * D * 2.4);
    const rz = walk * D - REST;
    const k = smooth(0.18, 0.7, fr);
    const tx = lerp(side(i) * 1.25, side(j) * 1.25, k);
    const tz = lerp(i * D, j * D, k);
    let dx = tx - rx;
    let dz = tz - rz;
    // On a tall, narrow screen the product sits above the words card: look a little lower and a little closer.
    const tall = clamp((size.height / size.width - 1) / 0.6, 0, 1);
    const dy0 = 0.3 - 0.45 * tall - ry;
    const len = Math.hypot(dx, dy0, dz);
    dx /= len;
    dz /= len;
    const a = -f.lookX * 0.2;
    const c = Math.cos(a);
    const s = Math.sin(a);
    fw.set(dx * c - dz * s, dy0 / len + f.lookY * 0.09, dx * s + dz * c).normalize();
    camera.position.set(rx, ry, -rz);
    camera.lookAt(rx + fw.x, ry + fw.y, -(rz + fw.z));
    const w = size.width;
    const h = size.height;
    const m = Math.min(w, h);
    camera.aspect = w / h;
    camera.fov = (2 * Math.atan(((0.5 * Math.max(1, h / w)) / 1.45) * (1 - 0.15 * tall)) * 180) / Math.PI;
    camera.setViewOffset(w, h, -f.shift * m, f.up * m, w, h);
    camera.near = 0.1;
    camera.far = 95;
    camera.updateProjectionMatrix();
  }, -1);
  return null;
}

/** One room's object, on its plinth, turning slowly. Mounted only while its room is near. */
function Fixture({ k, mats, frame }: { k: number; mats: Mats; frame: StageProps['frame'] }) {
  const built = useMemo<Built>(() => buildFor(k, mats), [k, mats]);
  const at = useMemo(() => plinthAt(k), [k]);
  const turn = useRef<Group>(null);
  useEffect(() => () => disposeGeometry(built.group), [built]);
  useFrame(() => {
    const t = frame.current.seconds;
    if (turn.current) turn.current.rotation.y = (built.yaw ?? 0) + t * (built.spin ?? 0.3);
    built.update?.(t);
  });
  return (
    <group position={at} scale={PRODUCT_SCALE}>
      <group ref={turn}>
        <primitive object={built.group} />
      </group>
    </group>
  );
}

function Scene({ frame, mats }: { frame: StageProps['frame']; mats: Mats }) {
  const rooms = frame.current.rooms;
  const corridor = useMemo(() => buildCorridor(mats, rooms), [mats, rooms]);
  useEffect(() => () => corridor.dispose(), [corridor]);
  const [near, setNear] = useState(() => Math.round(frame.current.walk));
  const last = useRef(near);
  useFrame(() => {
    const at = Math.round(clamp(frame.current.walk, 0, rooms - 1));
    if (at !== last.current) {
      last.current = at;
      setNear(at);
    }
  });
  const shown = [near - 1, near, near + 1].filter((k) => k >= 0 && k < rooms);
  return (
    <>
      <Environment />
      <Rig frame={frame} />
      <hemisphereLight args={['#f4f8fb', '#aab4bc', 0.32]} />
      <directionalLight position={[1.5, 4, 3]} intensity={1.0} color="#fff8f0" />
      <directionalLight position={[-3, 2, -2]} intensity={0.35} color="#d6ecff" />
      <primitive object={corridor.group} />
      {shown.map((k) => (
        <Fixture key={k} k={k} mats={mats} frame={frame} />
      ))}
    </>
  );
}

export default function ClinicStage({ frame, live, onReady, onLost }: StageProps) {
  const [steps, setSteps] = useState(0);
  const narrow = typeof window !== 'undefined' && window.innerWidth <= 760;
  const dpr = governedDpr([1, narrow ? 1.25 : 1.5], steps);
  const mats = useMemo(() => makeMats(), []);
  useEffect(() => () => mats.dispose(), [mats]);
  const leaving = useRef(false);
  useEffect(
    () => () => {
      leaving.current = true;
    },
    [],
  );
  return (
    <Canvas
      frameloop="demand"
      dpr={dpr}
      camera={{ fov: 38, near: 0.1, far: 95, position: [0, 0.22, REST] }}
      gl={{ antialias: true, alpha: false, powerPreference: 'high-performance' }}
      style={{ position: 'absolute', inset: 0 }}
      aria-hidden="true"
      onCreated={(state) => {
        state.gl.toneMapping = ACESFilmicToneMapping;
        state.gl.toneMappingExposure = 0.86;
        state.gl.outputColorSpace = SRGBColorSpace;
        state.gl.transmissionResolutionScale = 0.8;
        state.gl.setClearColor(new Color(GROUND));
        state.scene.fog = new FogExp2(GROUND, 0.022);
        state.gl.domElement.setAttribute('aria-hidden', 'true');
        state.gl.domElement.addEventListener('webglcontextlost', (e) => {
          if (leaving.current) return;
          e.preventDefault();
          onLost();
        });
        onReady(() => state.invalidate());
      }}
    >
      {live ? <AdaptiveQuality onDownscale={() => setSteps((n) => Math.min(n + 1, 3))} /> : null}
      <Scene frame={frame} mats={mats} />
    </Canvas>
  );
}

