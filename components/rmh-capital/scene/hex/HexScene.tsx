/**
 * The firm's mark as an object: the hexagon ring extruded and bevelled, the centre dot a sphere. It sways slowly
 * and tilts toward the pointer (up to 10 degrees). On the deep green ground it is polished emerald lacquer with a
 * mint dot; on paper it is inked metal with an emerald dot. Lit by one key light and a small studio reflection
 * (three's RoomEnvironment through PMREM, generated on the GPU: no file is fetched).
 */
import { useEffect, useMemo, useRef } from 'react';
import { useFrame, useThree } from '@react-three/fiber';
import { ExtrudeGeometry, MeshPhysicalMaterial, Path, PMREMGenerator, Shape, SphereGeometry } from 'three';
import type { Group, PerspectiveCamera } from 'three';
import { RoomEnvironment } from 'three/examples/jsm/environments/RoomEnvironment.js';
import { gsap } from '../../tape/gsap';
import { useScene } from '../context';
import type { SceneProps } from '../context';
import { HEX_DOT_R, HEX_INNER, HEX_OUTER, hexRotation, hexToWorld } from './hex-shape';

export interface HexSceneProps extends SceneProps {
  /** The ground it sits on. */
  tone?: 'paper' | 'deep';
}

const K = 0.028;

function useHexGeometry() {
  return useMemo(() => {
    const shape = new Shape();
    HEX_OUTER.forEach((p, i) => {
      const [x, y] = hexToWorld(p, K);
      if (i === 0) shape.moveTo(x, y);
      else shape.lineTo(x, y);
    });
    shape.closePath();
    const hole = new Path();
    HEX_INNER.forEach((p, i) => {
      const [x, y] = hexToWorld(p, K);
      if (i === 0) hole.moveTo(x, y);
      else hole.lineTo(x, y);
    });
    hole.closePath();
    shape.holes.push(hole);
    const depth = 0.22;
    const g = new ExtrudeGeometry(shape, {
      depth,
      bevelEnabled: true,
      bevelThickness: 0.07,
      bevelSize: 0.06,
      bevelSegments: 6,
      curveSegments: 1,
    });
    g.translate(0, 0, -depth / 2);
    return g;
  }, []);
}

function materialsFor(tone: 'paper' | 'deep') {
  if (tone === 'deep') {
    return {
      ring: new MeshPhysicalMaterial({
        color: '#07563b',
        roughness: 0.24,
        metalness: 0.05,
        clearcoat: 1,
        clearcoatRoughness: 0.03,
        envMapIntensity: 0.7,
      }),
      dot: new MeshPhysicalMaterial({
        color: '#6fe3b5',
        roughness: 0.22,
        metalness: 0,
        clearcoat: 1,
        clearcoatRoughness: 0.06,
        envMapIntensity: 0.9,
      }),
    };
  }
  return {
    ring: new MeshPhysicalMaterial({
      color: '#1a2420',
      roughness: 0.34,
      metalness: 0.88,
      clearcoat: 0.5,
      clearcoatRoughness: 0.18,
      envMapIntensity: 0.45,
    }),
    dot: new MeshPhysicalMaterial({
      color: '#0a6b4a',
      roughness: 0.18,
      metalness: 0.05,
      clearcoat: 1,
      clearcoatRoughness: 0.04,
      envMapIntensity: 1,
    }),
  };
}

export default function HexScene({ tone = 'paper' }: HexSceneProps) {
  const ctx = useScene();
  const gl = useThree((s) => s.gl);
  const scene = useThree((s) => s.scene);
  const camera = useThree((s) => s.camera) as PerspectiveCamera;
  const ring = useHexGeometry();
  const dot = useMemo(() => new SphereGeometry(HEX_DOT_R * K, 48, 32), []);
  const mats = useMemo(() => materialsFor(tone), [tone]);
  const group = useRef<Group>(null);

  // A small studio to reflect, made on the GPU once per stage.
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

  useEffect(() => {
    camera.fov = 30;
    camera.position.set(0, 0, 5.6);
    camera.lookAt(0, 0, 0);
    camera.updateProjectionMatrix();
  }, [camera]);

  // The sway asks for its next frame 1/30 s on, not at once: half the draws of a 60 Hz screen, and the slow sway
  // reads the same. The pending call is dropped with the scene.
  const next = useRef<gsap.core.Tween | null>(null);
  useEffect(
    () => () => {
      next.current?.kill();
      next.current = null;
    },
    [],
  );

  useEffect(
    () => () => {
      ring.dispose();
      dot.dispose();
      mats.ring.dispose();
      mats.dot.dispose();
    },
    [ring, dot, mats],
  );

  useFrame((state) => {
    const r = hexRotation(state.clock.getElapsedTime(), ctx.pointer);
    if (group.current) {
      group.current.rotation.x = r.x;
      group.current.rotation.y = r.y;
    }
    // The sway never rests: ask for the next frame while the host is on screen (the stage drops it otherwise).
    if (ctx.visible && !next.current) {
      next.current = gsap.delayedCall(1 / 30, () => {
        next.current = null;
        ctx.invalidate();
      });
    }
  });

  return (
    <>
      <ambientLight intensity={tone === 'deep' ? 0.35 : 0.6} />
      <directionalLight position={[-3, 4, 5]} intensity={tone === 'deep' ? 2.4 : 2} color="#fffdf6" />
      <group ref={group}>
        <mesh geometry={ring} material={mats.ring} />
        <mesh geometry={dot} material={mats.dot} />
      </group>
    </>
  );
}
