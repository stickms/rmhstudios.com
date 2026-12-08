/**
 * The Deals axis in depth: each transaction a column of coins at its amount, one coin per power of ten (a thinner
 * coin for the fraction on top), and the combined total as a column of glass coins. The same coin is the same
 * colour in every column, emerald for the first power of ten to cobalt for the thirteenth, so equal heights read as
 * equal sizes. The deal under the reader's pointer or focus rises a little and takes the mint ink; a compared pair
 * pulses once.
 *
 * The camera looks down a little, through a gentle perspective, at the window of the strip the reader can see, at
 * one CSS pixel per unit along the floor (`cameraFor`): every column stands exactly where the page's axis puts its
 * amount, under its ticket, while the tape moves. Nothing here draws unless the tape moves, the window resizes or a
 * column is still easing. No text in WebGL.
 */
import { useEffect, useMemo, useRef } from 'react';
import { useFrame, useThree } from '@react-three/fiber';
import {
  BufferGeometry,
  Color,
  CylinderGeometry,
  Float32BufferAttribute,
  InstancedMesh,
  LineBasicMaterial,
  LineSegments,
  MeshPhysicalMaterial,
  MeshStandardMaterial,
  Object3D,
  PMREMGenerator,
} from 'three';
import type { PerspectiveCamera } from 'three';
import { RoomEnvironment } from 'three/examples/jsm/environments/RoomEnvironment.js';
import { useScene } from '../context';
import type { SceneProps } from '../context';
import { damp } from '../pointer';
import {
  COIN_FILL,
  DROP,
  PULSE_S,
  buildFor,
  cameraFor,
  coinArrival,
  coinColor,
  coinSizes,
  coinsFor,
  columnX,
  pairKey,
  pulse,
  ringSegments,
} from './coin-math';
import type { CoinColumnSpec } from './coin-math';

/** The strip and its visible window, measured by the wrapper each frame (strip px, physical). */
export interface CoinView {
  /** The window's left edge from the strip's left edge. */
  left: number;
  width: number;
  height: number;
  /** The strip's full width. */
  strip: number;
  /**
   * The part of the strip on screen: the viewport's left edge from the strip's left edge, and its width. The window
   * is clamped inside the strip, so near the strip's ends it is not the screen; columns build by where they stand on
   * the screen.
   */
  seenLeft: number;
  seenWidth: number;
  rtl: boolean;
}

export interface CoinSceneProps extends SceneProps {
  columns: readonly CoinColumnSpec[];
  active?: string | null;
  compared?: readonly [string, string] | null;
  view: () => CoinView | null;
}

const MINT = '#6fe3b5';
const SKY = '#8fb0ff';
/** The side of a coin is its colour a little darker than its face. */
const SIDE = 0.62;
/** Line segments per glass rim. */
const RIM_SEGMENTS = 64;

interface Slot {
  column: number;
  /** Its place in the column, bottom first, and how many coins the column has. */
  index: number;
  count: number;
  bottom: number;
  size: number;
  ink: Color;
}

export default function CoinScene({ columns, active = null, compared = null, view }: CoinSceneProps) {
  const ctx = useScene();
  const gl = useThree((s) => s.gl);
  const scene = useThree((s) => s.scene);
  const camera = useThree((s) => s.camera) as PerspectiveCamera;

  // The coins: one instanced mesh for the deals, one for the glass total; one unit cylinder scaled per coin.
  const solids = useMemo(() => columns.filter((c) => !c.ghost), [columns]);
  const ghosts = useMemo(() => columns.filter((c) => c.ghost), [columns]);
  const slots = useMemo(() => {
    const out: Slot[] = [];
    solids.forEach((c, column) => {
      const coins = coinsFor(c.amount);
      for (const coin of coins)
        out.push({
          column,
          index: coin.index,
          count: coins.length,
          bottom: coin.bottom,
          size: coin.size,
          ink: new Color(coinColor(coin.index)),
        });
    });
    return out;
  }, [solids]);
  const glassSlots = useMemo(() => {
    const out: Slot[] = [];
    ghosts.forEach((c, column) => {
      const coins = coinsFor(c.amount);
      for (const coin of coins)
        out.push({
          column,
          index: coin.index,
          count: coins.length,
          bottom: coin.bottom,
          size: coin.size,
          ink: new Color(SKY),
        });
    });
    return out;
  }, [ghosts]);

  const geo = useMemo(() => {
    const g = new CylinderGeometry(1, 1, 1, 64, 1);
    g.translate(0, 0.5, 0);
    return g;
  }, []);
  const mats = useMemo(
    () => ({
      // Side and face share the instance colour; the side is darker by its own base colour.
      side: new MeshStandardMaterial({
        color: new Color(SIDE, SIDE, SIDE),
        roughness: 0.42,
        metalness: 0.35,
        envMapIntensity: 0.55,
      }),
      face: new MeshStandardMaterial({ color: 0xffffff, roughness: 0.3, metalness: 0.25, envMapIntensity: 0.7 }),
      glass: new MeshPhysicalMaterial({
        color: SKY,
        roughness: 0.08,
        metalness: 0,
        transparent: true,
        opacity: 0.1,
        depthWrite: false,
        envMapIntensity: 1.1,
        clearcoat: 1,
      }),
      rim: new LineBasicMaterial({ color: SKY, transparent: true, opacity: 0.55, depthWrite: false }),
    }),
    [],
  );
  const coinsMesh = useMemo(() => {
    const m = new InstancedMesh(geo, [mats.side, mats.face, mats.side], Math.max(1, slots.length));
    m.count = slots.length;
    m.frustumCulled = false;
    slots.forEach((s, i) => m.setColorAt(i, s.ink));
    return m;
  }, [geo, mats, slots]);
  const glassMesh = useMemo(() => {
    const m = new InstancedMesh(geo, mats.glass, Math.max(1, glassSlots.length));
    m.count = glassSlots.length;
    m.frustumCulled = false;
    m.renderOrder = 2;
    return m;
  }, [geo, mats, glassSlots]);
  // The glass coins' rims: one ring at the face of each, unit radius, scaled with the column, bottom first, so a
  // draw range over them draws the rings on one after another.
  const rimGeo = useMemo(() => {
    const pts: number[] = [];
    for (const s of glassSlots) {
      pts.push(...ringSegments(1, s.bottom + s.size * COIN_FILL, RIM_SEGMENTS));
    }
    const g = new BufferGeometry();
    g.setAttribute('position', new Float32BufferAttribute(pts, 3));
    return g;
  }, [glassSlots]);
  const rims = useMemo(() => {
    const l = new LineSegments(rimGeo, mats.rim);
    l.frustumCulled = false;
    l.renderOrder = 3;
    return l;
  }, [rimGeo, mats]);

  useEffect(
    () => () => {
      coinsMesh.dispose();
      glassMesh.dispose();
    },
    [coinsMesh, glassMesh],
  );
  useEffect(() => () => rimGeo.dispose(), [rimGeo]);
  useEffect(
    () => () => {
      geo.dispose();
      mats.side.dispose();
      mats.face.dispose();
      mats.glass.dispose();
      mats.rim.dispose();
    },
    [geo, mats],
  );

  // A small studio for the coins to catch, made on the GPU once per stage (no file is fetched).
  useEffect(() => {
    const pmrem = new PMREMGenerator(gl);
    const room = new RoomEnvironment();
    const env = pmrem.fromScene(room, 0.04).texture;
    scene.environment = env;
    room.dispose();
    pmrem.dispose();
    ctx.invalidate();
    return () => {
      if (scene.environment === env) scene.environment = null;
      env.dispose();
    };
  }, [gl, scene, ctx]);

  // Per column: how far it has risen (0 to 1) and how much mint it has taken.
  const lift = useRef<number[]>([]);
  const pulseAt = useRef<{ key: string; t: number }>({ key: pairKey(compared), t: 1 });
  const pk = pairKey(compared);
  if (pk !== pulseAt.current.key) pulseAt.current = { key: pk, t: pk ? 0 : 1 };
  useEffect(() => ctx.invalidate(), [active, pk, columns, ctx]);

  const tmp = useMemo(() => new Object3D(), []);
  const color = useMemo(() => new Color(), []);
  const mint = useMemo(() => new Color(MINT), []);

  useFrame((_, dt) => {
    const v = view();
    if (!v || v.width <= 0 || v.height <= 0) return;
    const size = coinSizes(v.height);
    const cam = cameraFor(v.left, v.width, v.height, size.floor);
    camera.fov = cam.fov;
    camera.near = cam.depth * 0.2;
    camera.far = cam.depth * 3;
    camera.position.set(...cam.position);
    camera.rotation.set(cam.rotationX, 0, 0);
    camera.updateProjectionMatrix();

    // The compare pulse runs once, over PULSE_S. On demand frames the first delta after a rest is the whole rest, so
    // a step is capped (as damp() caps its own) or the pulse would finish in the frame it starts.
    let swell = 0;
    const pulsing = pulseAt.current;
    if (pulsing.t < 1) {
      pulsing.t = Math.min(1, pulsing.t + Math.min(Math.max(dt, 0), 0.1) / PULSE_S);
      swell = pulse(pulsing.t);
    }
    const pair = compared ?? null;

    let easing = pulsing.t < 1;
    const k: number[] = [];
    const built: number[] = [];
    solids.forEach((c, i) => {
      const to = c.id === active ? 1 : 0;
      const from = lift.current[i] ?? 0;
      const next = damp(from, to, 7, dt);
      const settled = Math.abs(next - to) < 1e-3 ? to : next;
      lift.current[i] = settled;
      if (settled !== to) easing = true;
      const pulsed = pair && (pair[0] === c.id || pair[1] === c.id) ? swell : 0;
      k[i] = Math.max(settled, pulsed);
      // Under the still setting nothing builds: every column stands complete (the stage is not mounted then, but a
      // late switch must not leave a half-laid column).
      built[i] = buildFor(columnX(c.at, v.strip, v.rtl) - v.seenLeft, v.seenWidth, v.rtl);
    });

    slots.forEach((s, i) => {
      const c = solids[s.column]!;
      const kk = k[s.column] ?? 0;
      const x = columnX(c.at, v.strip, v.rtl);
      // Laid on as the column arrives: each coin falls the last few pitches into its place.
      const a = coinArrival(built[s.column] ?? 1, s.count, s.index);
      const fall = (1 - a) * DROP;
      // A risen column spreads a little, so its coins read one by one.
      const y = (s.bottom * (1 + 0.08 * kk) + kk * (size.lift / size.pitch) + fall) * size.pitch;
      const r = a > 0 ? size.radius : 0;
      tmp.position.set(x, y, 0);
      tmp.scale.set(r, Math.max(0.001, s.size * COIN_FILL * size.pitch), r);
      tmp.updateMatrix();
      coinsMesh.setMatrixAt(i, tmp.matrix);
      color.copy(s.ink).lerp(mint, kk * 0.85);
      coinsMesh.setColorAt(i, color);
    });
    coinsMesh.instanceMatrix.needsUpdate = true;
    if (coinsMesh.instanceColor) coinsMesh.instanceColor.needsUpdate = true;

    // The glass total draws on instead of falling: its rims are drawn ring by ring, and each glass coin fills up to
    // its rim as the line passes it.
    const g = ghosts[0];
    const gb = g ? buildFor(columnX(g.at, v.strip, v.rtl) - v.seenLeft, v.seenWidth, v.rtl) : 1;
    const rings = gb * glassSlots.length;
    glassSlots.forEach((s, i) => {
      const c = ghosts[s.column]!;
      const fill = Math.min(1, Math.max(0, rings - i));
      tmp.position.set(columnX(c.at, v.strip, v.rtl), s.bottom * size.pitch, 0);
      tmp.scale.set(fill > 0 ? size.radius : 0, Math.max(0.001, s.size * COIN_FILL * size.pitch * fill), size.radius);
      tmp.updateMatrix();
      glassMesh.setMatrixAt(i, tmp.matrix);
    });
    glassMesh.instanceMatrix.needsUpdate = true;
    // Two vertices per segment, RIM_SEGMENTS segments per ring.
    rimGeo.setDrawRange(0, Math.round(rings * RIM_SEGMENTS) * 2);
    // The rims are built in coin units at unit radius: scale them to the column (one ghost column; more share x 0).
    if (g) {
      rims.position.set(columnX(g.at, v.strip, v.rtl), 0, 0);
      rims.scale.set(size.radius, size.pitch, size.radius);
    }

    if (easing) ctx.invalidate();
  });

  return (
    <>
      <ambientLight intensity={0.45} color="#eef0eb" />
      <directionalLight position={[-0.6, 1.4, 1]} intensity={2.2} color="#fffdf6" />
      <directionalLight position={[1, 0.3, 0.6]} intensity={0.5} color={SKY} />
      <primitive object={coinsMesh} />
      <primitive object={glassMesh} />
      <primitive object={rims} />
    </>
  );
}
