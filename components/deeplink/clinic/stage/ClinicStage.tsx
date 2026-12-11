/**
 * The clinic walk's three.js stage (react-three-fiber), lazy-loaded by `ClinicScene.tsx` so three never enters another route's
 * bundle. The page's own loop owns time and the walk; this draws what it is told (`frame`) and only when asked: the canvas
 * is `frameloop="demand"` and the page calls `invalidate` once per frame while it runs, or once per settled room under Still.
 *
 * The walk is a route through a building, not a hall: `route.ts` is the floor plan (fourteen pieces: a lobby, a doorway into a
 * low vestibule, the research bay, a T-junction, a round scan room, a glazed airlock, the dark optics lab, a curved corridor,
 * the neural gallery, a ramp down into the foundry, a roller-door passage, the round theatre and the recovery suite; five
 * turns, three to the right and two to the left) and `building.ts` builds it. The camera rides the route's centre line, its
 * heading is the line's tangent averaged over four metres so each corner turns gently, and it leans toward the room's plinth at
 * rest and looks along the way in between. One scroll screen takes it from one room's rest to the next.
 *
 * Cost: a few merged meshes per piece (walls, floor, ceiling, trim, decor, each material once), and only the pieces within
 * 36 m of the camera along the route are drawn (three to six of fourteen); about 100 to 150 draw calls and under 150k triangles in
 * view with the products. At most three objects (the current room and its neighbours) of up to ten thousand triangles each;
 * one transmission pass while a glass lens is in view; no shadow maps. Pixel ratio is capped at 1.5 (1.25 on a narrow screen)
 * and steps down when `AdaptiveQuality` sees slow frames.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import { Canvas, useFrame, useThree } from '@react-three/fiber';
import { ACESFilmicToneMapping, Color, FogExp2, type Group, PMREMGenerator, type PerspectiveCamera, SRGBColorSpace, Vector3 } from 'three';
import { RoomEnvironment } from 'three/examples/jsm/environments/RoomEnvironment.js';
import AdaptiveQuality from '@/components/render/AdaptiveQuality';
import { governedDpr } from '@/lib/render/useRenderQuality';
import { clamp, lerp } from '@/lib/core/math';
import { buildBuilding, plinthAt, plinthHeading, PRODUCT_SCALE } from './building';
import { disposeGeometry, makeMats, type Built, type Mats } from './kit';
import { buildFor } from './objects';
import type { StageProps } from './frame';
import { cameraAt, PLINTH_AHEAD, STATIONS, walkToS, yawAt } from './route';

/** The far end of the hall: fog and clear colour. A little cooler and darker than the lit walls, so distance reads as depth. */
const GROUND = '#d6dde2';
const smooth = (a: number, b: number, x: number) => {
  const k = clamp((x - a) / (b - a), 0, 1);
  return k * k * (3 - 2 * k);
};
/** The look's reach, horizontally: the camera looks at a point 2 m across the walk and 3.8 m on (`LEAN` is that angle). */
const LOOK_REACH = Math.hypot(2, PLINTH_AHEAD);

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

/** The walk's camera: the route, the pointer look and the sideways shift, from `frame`. */
function Rig({ frame }: { frame: StageProps['frame'] }) {
  const camera = useThree((s) => s.camera) as PerspectiveCamera;
  const size = useThree((s) => s.size);
  const fw = useMemo(() => new Vector3(), []);
  useFrame(() => {
    const f = frame.current;
    const walk = clamp(f.walk, 0, f.rooms - 1);
    // On the route, to the side opposite the plinth, crossing over between rooms.
    const { x, z, level, s, fr } = cameraAt(walk);
    // A faint bob of the eye while moving, none at rest; the eye rides the floor down the ramp.
    const bob = 0.025 * Math.sin(s * 2.4) * Math.sin(Math.PI * fr);
    const y = 0.22 + level + bob;
    // The heading is the route's, leaned toward the plinth's side at rest, plus the pointer.
    const yaw = yawAt(walk, f.lookX);
    // On a tall, narrow screen the product sits above the words card: look a little lower and a little closer.
    const tall = clamp((size.height / size.width - 1) / 0.6, 0, 1);
    const dy0 = 0.3 - 0.45 * tall - (0.22 + bob);
    const len = Math.hypot(LOOK_REACH, dy0);
    fw.set((-Math.sin(yaw) * LOOK_REACH) / len, dy0 / len + f.lookY * 0.09, (-Math.cos(yaw) * LOOK_REACH) / len).normalize();
    camera.position.set(x, y, z);
    camera.lookAt(x + fw.x, y + fw.y, z + fw.z);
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
  const heading = plinthHeading(k);
  const turn = useRef<Group>(null);
  useEffect(() => () => disposeGeometry(built.group), [built]);
  useFrame(() => {
    const t = frame.current.seconds;
    if (turn.current) turn.current.rotation.y = (built.yaw ?? 0) + t * (built.spin ?? 0.3);
    built.update?.(t);
  });
  return (
    <group position={at} rotation-y={heading} scale={PRODUCT_SCALE}>
      <group ref={turn}>
        <primitive object={built.group} />
      </group>
    </group>
  );
}

function Scene({ frame, mats }: { frame: StageProps['frame']; mats: Mats }) {
  const rooms = frame.current.rooms;
  const building = useMemo(() => buildBuilding(mats), [mats]);
  useEffect(() => () => building.dispose(), [building]);
  const [near, setNear] = useState(() => Math.round(frame.current.walk));
  const last = useRef(near);
  useFrame(() => {
    building.show(walkToS(clamp(frame.current.walk, 0, rooms - 1)));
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
      <primitive object={building.group} />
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
      camera={{ fov: 38, near: 0.1, far: 95, position: [STATIONS[0]!.rest.x, 0.22, STATIONS[0]!.rest.z] }}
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

