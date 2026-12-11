/**
 * The clinic walk's three.js stage (react-three-fiber), lazy-loaded by `ClinicScene.tsx` so three never enters another route's
 * bundle. The page's own loop owns time and the walk; this draws what it is told (`frame`) and only when asked: the canvas
 * is `frameloop="demand"` and the page calls `invalidate` once per frame while it runs, or once per settled room under Still.
 *
 * The walk is a route through a building, not a hall: `route.ts` is the floor plan (fourteen pieces: a lobby, a doorway into a
 * low vestibule, the research bay, a T-junction, a round scan room, a glazed airlock, the dark optics lab, a curved corridor,
 * the neural gallery, a ramp down into the foundry, a roller-door passage, the round theatre and the recovery suite; five
 * turns, three to the right and two to the left) and `building.ts` builds it. The camera rides the route's centre line, its
 * heading is the line's tangent averaged over ten metres (five either side) so each corner turns gently, and it leans toward the room's plinth at
 * rest and looks along the way in between. One scroll screen takes it from one room's rest to the next.
 *
 * Cost, per frame: one render pass (no transmission, no shadow maps, no post-processing). Only the pieces that can be seen
 * from where the camera is are drawn (`visiblePieces`: its own, the next, and those a straight line of sight reaches through the
 * doorways; two to four of fourteen), each a handful of merged meshes; the products are merged to about a dozen draws each and only
 * the ones in those pieces are drawn. Typically 40 to 80 draw calls and 15k to 60k triangles in view. The big surfaces are plain
 * standard materials; clearcoat, anisotropy and sheen are on the products only. Pixel ratio is capped at 1.5 (1.25 on a narrow
 * screen) and the canvas at 2.5 megapixels, and multisampling is used only on a canvas small enough to afford it.
 *
 * Cost, off the scroll path: the pieces and the products are built one at a time in idle time (`idle.ts`), nearest first, and
 * their shader programs and textures are prepared the same way (`compileAsync`, `initTexture`), so walking into a room finds
 * it ready. A walk that gets there first builds what it needs on the spot.
 *
 * Quality: three tiers (`quality.ts`) chosen at mount and moved by the frame times of the frames the walk moved for. No React state
 * changes on the scroll path; state changes only when the tier, the pixel step or the window size does.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import { Canvas, useFrame, useThree } from '@react-three/fiber';
import {
  ACESFilmicToneMapping,
  Color,
  FogExp2,
  type HemisphereLight,
  type Material,
  type DirectionalLight,
  PMREMGenerator,
  type PerspectiveCamera,
  type Scene as ThreeScene,
  SRGBColorSpace,
  type Texture,
  Vector3,
} from 'three';
import { RoomEnvironment } from 'three/examples/jsm/environments/RoomEnvironment.js';
import { displayRefreshHz } from '@/lib/render/refresh-rate';
import { clamp } from '@/lib/core/math';
import { buildBuilding, type Building } from './building';
import { IdleQueue } from './idle';
import { makeMats, type Mats } from './kit';
import { Products } from './products';
import { dprFor, LEVELS, levelOf, QualityGovernor, startTier, TIERS, tierOverride, wantsAntialias, type TierSpec } from './quality';
import { orFallback } from '@/lib/errors/settle';
import type { StageProps } from './frame';
import { cameraAt, PIECES, PLINTH_AHEAD, STATIONS, walkToS, yawAt } from './route';
import { setAnisotropy } from './textures';

/** The far end of the hall: fog and clear colour. A little cooler and darker than the lit walls, so distance reads as depth. */
const GROUND = '#d6dde2';
/** The look's reach, horizontally: the camera looks at a point 2 m across the walk and 3.8 m on (`LEAN` is that angle). */
const LOOK_REACH = Math.hypot(2, PLINTH_AHEAD);

/** The image-based light: three's own room, made into a prefiltered map at start. Nothing is downloaded. */
function Environment({ intensity }: { intensity: number }) {
  const gl = useThree((s) => s.gl);
  const scene = useThree((s) => s.scene);
  useEffect(() => {
    const pmrem = new PMREMGenerator(gl);
    const room = new RoomEnvironment();
    const target = pmrem.fromScene(room, 0.03);
    scene.environment = target.texture;
    return () => {
      scene.environment = null;
      target.dispose();
      pmrem.dispose();
      room.dispose();
    };
  }, [gl, scene]);
  useEffect(() => {
    scene.environmentIntensity = intensity;
  }, [scene, intensity]);
  return null;
}

/** The walk's camera: the route, the pointer look and the sideways shift, from `frame`. Nothing is recomputed while none of them changed. */
function Rig({ frame }: { frame: StageProps['frame'] }) {
  const camera = useThree((s) => s.camera) as PerspectiveCamera;
  const size = useThree((s) => s.size);
  const fw = useMemo(() => new Vector3(), []);
  const last = useRef({ walk: NaN, lookX: NaN, lookY: NaN, shift: NaN, up: NaN, w: 0, h: 0 });
  useFrame(() => {
    const f = frame.current;
    const k = last.current;
    if (k.walk === f.walk && k.lookX === f.lookX && k.lookY === f.lookY && k.shift === f.shift && k.up === f.up && k.w === size.width && k.h === size.height) return;
    k.walk = f.walk;
    k.lookX = f.lookX;
    k.lookY = f.lookY;
    k.shift = f.shift;
    k.up = f.up;
    k.w = size.width;
    k.h = size.height;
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
    camera.far = 80;
    camera.updateProjectionMatrix();
  }, -1);
  return null;
}

/** Every texture a material holds, so the stage can upload them before they are first drawn. */
function texturesOf(root: ThreeScene, into: Set<Texture>) {
  root.traverse((o) => {
    const mat = (o as { material?: Material }).material;
    if (!mat) return;
    for (const v of Object.values(mat)) if (v && (v as Texture).isTexture) into.add(v as Texture);
  });
}

function Scene({ frame, mats, spec }: { frame: StageProps['frame']; mats: Mats; spec: TierSpec }) {
  const gl = useThree((s) => s.gl);
  const scene = useThree((s) => s.scene);
  const camera = useThree((s) => s.camera);
  const rooms = frame.current.rooms;
  const building = useMemo<Building>(() => buildBuilding(mats), [mats]);
  const products = useMemo(() => new Products(mats, STATIONS.length), [mats]);
  const queue = useMemo(() => new IdleQueue(), []);
  const hemi = useRef<HemisphereLight>(null);
  const key = useRef<DirectionalLight>(null);
  const specRef = useRef(spec);
  specRef.current = spec;
  const seen = useRef({ s: NaN, piece: -1, spec: null as TierSpec | null });

  // The tier's switches: material finish, architecture lighting model and glows, the lights that make up for the Lambert surfaces.
  useEffect(() => {
    mats.setFinish(spec.finish);
    building.setTier(spec);
    if (hemi.current) hemi.current.intensity = spec.lambert ? 1.05 : 0.32;
    if (key.current) key.current.intensity = spec.lambert ? 1.5 : 1.0;
    frame.current.idleFps = spec.idleFps;
    seen.current.spec = null;
  }, [mats, building, spec, frame]);

  // Building ahead of the walk: pieces and products, nearest first, then their programs and textures.
  useEffect(() => {
    const prepared = new Set<Texture>();
    const warm = () => {
      void orFallback(() => gl.compileAsync(scene, camera), undefined, { source: 'deeplink:clinic-warm' });
      const found = new Set<Texture>();
      texturesOf(scene, found);
      for (const t of found) {
        if (prepared.has(t)) continue;
        prepared.add(t);
        gl.initTexture(t);
      }
    };
    for (let i = 1; i < building.count; i++) {
      queue.push({
        order: i,
        piece: i,
        cost: 12,
        run: () => {
          building.ensure(i);
          warm();
        },
      });
    }
    STATIONS.forEach((st, k) => {
      // Built first, merged in a second slice, so neither is a long task.
      queue.push({
        order: st.piece.index + 0.5,
        piece: st.piece.index,
        bias: 0.5,
        cost: 25,
        run: () => {
          products.ensure(k, true);
          warm();
          queue.push({ order: st.piece.index + 0.6, piece: st.piece.index, bias: 0.6, cost: 25, run: () => {
              products.merge(k);
              warm();
            },
          });
        },
      });
    });
    if (new URLSearchParams(window.location.search).has('clinicDebug')) {
      (window as unknown as { __clinicStats: unknown }).__clinicStats = () => ({
        pieces: Array.from({ length: building.count }, (_, i) => building.isBuilt(i)).filter(Boolean).length,
        products: STATIONS.filter((_, k) => products.isBuilt(k)).length,
        merged: products.merged.filter(Boolean).length,
        queued: queue.size,
        textures: prepared.size,
      });
    }
    queue.start();
    return () => {
      queue.stop();
      building.dispose();
      products.dispose();
    };
  }, [gl, scene, camera, building, products, queue]);

  useFrame(() => {
    const f = frame.current;
    const walk = clamp(f.walk, 0, rooms - 1);
    const s = walkToS(walk);
    const k = seen.current;
    // Which pieces and products can be seen changes a few dozen times over the whole walk, not every frame.
    if (k.spec === spec && Math.abs(s - k.s) < 0.1) return;
    k.s = s;
    k.spec = spec;
    const pieces = building.show(s);
    const piece = pieces[0]!;
    if (piece !== k.piece) {
      k.piece = piece;
      // Nearest ahead first; what is behind the camera last.
      queue.reorder((job) => Math.abs((job.piece ?? 0) - piece) + (job.bias ?? 0) + ((job.piece ?? 0) < piece ? 3 : 0));
    }
    const want = new Set<number>();
    const nearest = Math.round(walk);
    STATIONS.forEach((st, room) => {
      if (!pieces.includes(st.piece.index)) return;
      if (spec.ahead || room === nearest) want.add(room);
    });
    products.show(want);
  });

  useFrame(() => {
    products.update(frame.current.seconds);
  });

  return (
    <>
      <Environment intensity={spec.env} />
      <Rig frame={frame} />
      <hemisphereLight ref={hemi} args={['#f4f8fb', '#aab4bc', 0.32]} />
      <directionalLight ref={key} position={[1.5, 4, 3]} intensity={1.0} color="#fff8f0" />
      <directionalLight position={[-3, 2, -2]} intensity={0.35} color="#d6ecff" />
      <primitive object={building.group} />
      <primitive object={products.group} />
    </>
  );
}

/** Reads the frame times of the frames the walk moved for and moves the ladder; asks nothing of React unless the step changes. */
function Governor({ frame, governor, onLevel }: { frame: StageProps['frame']; governor: QualityGovernor; onLevel: (level: number) => void }) {
  const hold = useRef(12);
  useFrame((_, delta) => {
    if (!frame.current.moving) return;
    if (hold.current > 0) {
      hold.current--;
      return;
    }
    const next = governor.push(delta * 1000);
    if (next !== null) {
      hold.current = 10;
      onLevel(next);
    }
  });
  return null;
}

export default function ClinicStage({ frame, live, onReady, onLost }: StageProps) {
  const start = useMemo(() => {
    const forced = tierOverride();
    const tier = startTier();
    setAnisotropy(TIERS[tier].tier === 'high' ? 4 : TIERS[tier].tier === 'medium' ? 2 : 1);
    return { tier, forced: forced !== null };
  }, []);
  const [level, setLevel] = useState(() => levelOf(start.tier));
  const [view, setView] = useState(() => ({ w: window.innerWidth, h: window.innerHeight }));
  const spec = TIERS[LEVELS[level]!.tier];
  const real = typeof window === 'undefined' ? 1 : window.devicePixelRatio || 1;
  const dpr = dprFor(spec, view.w, view.h, real, LEVELS[level]!.sub);
  // Multisampling is fixed when the context is made; it is decided once, from the first size and ratio.
  const antialias = useMemo(() => wantsAntialias(TIERS[start.tier], view.w, view.h, dprFor(TIERS[start.tier], view.w, view.h, real, 0)), []); // eslint-disable-line react-hooks/exhaustive-deps
  const governor = useMemo(() => {
    const floor = levelOf(start.tier);
    return new QualityGovernor(floor, floor, start.forced ? floor + 1 : LEVELS.length - 1, 1000 / (Math.min(displayRefreshHz(), 60) * 0.72), (1000 / Math.min(displayRefreshHz(), 60)) * 1.15);
  }, [start]);
  const mats = useMemo(() => makeMats(), []);
  useEffect(() => () => mats.dispose(), [mats]);
  const leaving = useRef(false);
  useEffect(
    () => () => {
      leaving.current = true;
    },
    [],
  );
  useEffect(() => {
    let timer = 0;
    const onResize = () => {
      window.clearTimeout(timer);
      timer = window.setTimeout(() => setView({ w: window.innerWidth, h: window.innerHeight }), 150);
    };
    window.addEventListener('resize', onResize);
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener('resize', onResize);
    };
  }, []);
  return (
    <Canvas
      frameloop="demand"
      dpr={dpr}
      camera={{ fov: 38, near: 0.1, far: 80, position: [STATIONS[0]!.rest.x, 0.22, STATIONS[0]!.rest.z] }}
      gl={{ antialias, alpha: false, stencil: false, powerPreference: 'high-performance' }}
      style={{ position: 'absolute', inset: 0 }}
      aria-hidden="true"
      onCreated={(state) => {
        state.gl.toneMapping = ACESFilmicToneMapping;
        state.gl.toneMappingExposure = 0.86;
        state.gl.outputColorSpace = SRGBColorSpace;
        state.gl.setClearColor(new Color(GROUND));
        state.scene.fog = new FogExp2(GROUND, 0.022);
        state.gl.domElement.setAttribute('aria-hidden', 'true');
        state.gl.domElement.addEventListener('webglcontextlost', (e) => {
          if (leaving.current) return;
          e.preventDefault();
          onLost();
        });
        // A test hook: `?clinicDebug` exposes the renderer and scene for the measurements in the task notes.
        if (new URLSearchParams(window.location.search).has('clinicDebug')) {
          (window as unknown as { __clinic: unknown }).__clinic = { gl: state.gl, scene: state.scene, pieces: PIECES.length };
        }
        onReady(() => state.invalidate());
      }}
    >
      {live ? <Governor frame={frame} governor={governor} onLevel={setLevel} /> : null}
      <Scene frame={frame} mats={mats} spec={spec} />
    </Canvas>
  );
}
