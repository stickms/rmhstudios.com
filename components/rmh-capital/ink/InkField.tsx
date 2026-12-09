/**
 * The live ink's field: the only module in the site that imports three and @react-three/fiber. Reached only through
 * `import('./InkField')` from the controller, after the first idle, so three never joins the entry.
 *
 * One react-three-fiber root on a detached canvas (never in the document), `frameloop: 'never'`: the controller calls
 * `frame()` from gsap.ticker, which advances this root alone (other roots on the page, the 3D scenes, keep their own
 * loop). A priority-1 frame callback takes over rendering and draws up to three scissored regions into the one
 * canvas: the paper field, the deep field (the same plane, the deep palette) and the end wordmark's window (its own
 * mesh, stronger noise, a camera view offset onto the same virtual viewport, pointer tilt and a glow).
 */
import { useLayoutEffect } from 'react';
import * as THREE from 'three';
import { advance, createRoot, useFrame } from '@react-three/fiber';
import type { RootState } from '@react-three/fiber';
import { PULL, composite, contrast, toUnit } from './palette';
import type { InkPalette, Rgb, Trio } from './palette';
import { FIELD_LOOK, HALO, HERO_LOOK, INK_FRAGMENT, INK_VERTEX } from './shaders';
import type { InkLook } from './shaders';
import type { FieldHandle, FieldOptionsIn, FieldStats, FrameInput } from './types';

const DEG = Math.PI / 180;

function makeMaterial(trio: Trio, look: InkLook) {
  const [c1, c2, c3] = trio.map((c) => new THREE.Vector3(...toUnit(c)));
  return new THREE.ShaderMaterial({
    vertexShader: INK_VERTEX,
    fragmentShader: INK_FRAGMENT,
    side: THREE.DoubleSide,
    uniforms: {
      uTime: { value: 0 },
      uSpeed: { value: 1 },
      uNoiseDensity: { value: look.density },
      uNoiseStrength: { value: look.strength },
      uC1: { value: c1 },
      uC2: { value: c2 },
      uC3: { value: c3 },
      uLight: { value: look.light },
      uZ: { value: look.z },
      uGlow: { value: 0 },
      uGlowAt: { value: new THREE.Vector2(0.5, 0.5) },
      uRegion: { value: new THREE.Vector4(0, 0, 1, 1) },
      uPtr: { value: new THREE.Vector2(0.5, 0.5) },
      uPtrK: { value: new THREE.Vector2(1, 1) },
      uPull: { value: 0 },
      uLift: { value: 0 },
    },
  });
}

function makeScene(geometry: THREE.BufferGeometry, material: THREE.ShaderMaterial) {
  const scene = new THREE.Scene();
  const mesh = new THREE.Mesh(geometry, material);
  mesh.position.set(...HALO.position);
  mesh.rotation.set(HALO.rotation[0] * DEG, HALO.rotation[1] * DEG, HALO.rotation[2] * DEG);
  scene.add(mesh);
  return { scene, mesh, material };
}

function makeCamera() {
  const cam = new THREE.PerspectiveCamera(HALO.camera.fov, 1, 0.1, 100);
  cam.position.setFromSphericalCoords(HALO.camera.distance, Math.PI / 2, Math.PI);
  cam.lookAt(0, 0, 0);
  return cam;
}

/** The middle of a trio, as the clear colour: a region the plane does not cover never shows black. */
function middle(trio: Trio): THREE.Color {
  const c = trio[1];
  return new THREE.Color().setRGB(c[0] / 255, c[1] / 255, c[2] / 255, THREE.LinearSRGBColorSpace);
}

/**
 * Aims a material's pointer pull at a region: `box` is the viewport rectangle the region shows (px, top-left origin),
 * `w` x `h` its size in px. The falloff runs in radii, so the pull is round on screen whatever the region's shape.
 */
function aim(
  mat: THREE.ShaderMaterial,
  box: { left: number; top: number; width: number; height: number },
  p: { x: number; y: number; radius: number; pull: number },
  lift: number,
) {
  const u = mat.uniforms;
  (u.uPtr.value as THREE.Vector2).set((p.x - box.left) / box.width, 1 - (p.y - box.top) / box.height);
  (u.uPtrK.value as THREE.Vector2).set(box.width / p.radius, box.height / p.radius);
  u.uPull.value = p.pull;
  u.uLift.value = lift;
}

function Driver({ draw, onReady }: { draw: (state: RootState) => void; onReady: () => void }) {
  useFrame((state) => draw(state), 1);
  useLayoutEffect(() => {
    onReady();
  }, [onReady]);
  return null;
}

export async function createField({ palette, onLost }: FieldOptionsIn): Promise<FieldHandle> {
  const canvas = document.createElement('canvas');
  canvas.width = 1;
  canvas.height = 1;
  let lost = false;
  const handleLost = (e: Event) => {
    e.preventDefault();
    if (lost) return;
    lost = true;
    onLost();
  };
  canvas.addEventListener('webglcontextlost', handleLost);

  const root = createRoot(canvas);
  await root.configure({
    gl: {
      antialias: false,
      alpha: false,
      depth: true,
      stencil: false,
      powerPreference: 'low-power',
      preserveDrawingBuffer: false,
    },
    size: { width: 1, height: 1, top: 0, left: 0 },
    dpr: 1,
    linear: true,
    flat: true,
    frameloop: 'never',
  });

  const plane = new THREE.PlaneGeometry(HALO.plane.size, HALO.plane.size, HALO.plane.segX, HALO.plane.segY);
  const paper = makeScene(plane, makeMaterial(palette.paper, FIELD_LOOK));
  const deep = makeScene(plane, makeMaterial(palette.deep, FIELD_LOOK));
  const heroPaper = makeScene(plane, makeMaterial(palette.paper, HERO_LOOK));
  const heroDeep = makeScene(plane, makeMaterial(palette.deep, HERO_LOOK));
  const camera = makeCamera();
  const heroCam = makeCamera();
  const clear = { paper: middle(palette.paper), deep: middle(palette.deep) };

  let input: FrameInput | null = null;
  let size = { w: 1, h: 1 };
  let wantStats = false;
  let stats: FieldStats | null = null;

  const draw = ({ gl }: RootState) => {
    if (!input) return;
    const L = input.layout;
    if (size.w !== L.width || size.h !== L.height) {
      size = { w: L.width, h: L.height };
      gl.setSize(L.width, L.height, false);
    }
    const TH = L.height;
    gl.setScissorTest(true);
    camera.aspect = (L.vw + 2 * L.mx) / (L.vh + 2 * L.my);
    camera.updateProjectionMatrix();
    for (const tone of ['paper', 'deep'] as const) {
      if (!input[tone]) continue;
      const s = tone === 'paper' ? paper : deep;
      s.material.uniforms.uTime.value = input.phase;
      const y = TH - L.rows[tone] - L.H;
      (s.material.uniforms.uRegion.value as THREE.Vector4).set(0, y, L.W, L.H);
      aim(s.material, { left: -L.mx, top: -L.my, width: L.vw + 2 * L.mx, height: L.vh + 2 * L.my }, input.pointer, tone === 'deep' ? PULL.lift : 0);
      gl.setViewport(0, y, L.W, L.H);
      gl.setScissor(0, y, L.W, L.H);
      gl.setClearColor(clear[tone], 1);
      gl.render(s.scene, camera);
    }
    const h = input.hero;
    if (h) {
      const s = h.tone === 'deep' ? heroDeep : heroPaper;
      const { op } = h;
      heroCam.aspect = op.full.w / op.full.h;
      heroCam.setViewOffset(op.full.w, op.full.h, op.view.left, op.view.top, op.view.width, op.view.height);
      heroCam.updateProjectionMatrix();
      s.mesh.rotation.y = (HALO.rotation[1] + h.tiltX * 8) * DEG;
      s.mesh.rotation.x = (HALO.rotation[0] + h.tiltY * 6) * DEG;
      const u = s.material.uniforms;
      u.uTime.value = input.phase * 1.25;
      u.uGlow.value = h.tone === 'deep' ? h.glow * 0.32 : 0;
      (u.uGlowAt.value as THREE.Vector2).set(h.glowX, h.glowY);
      const y = TH - op.sy - op.ch;
      (u.uRegion.value as THREE.Vector4).set(0, y, op.cw, op.ch);
      aim(s.material, { left: op.view.left - L.mx, top: op.view.top - L.my, width: op.view.width, height: op.view.height }, input.pointer, h.tone === 'deep' ? PULL.lift : 0);
      gl.setViewport(0, y, op.cw, op.ch);
      gl.setScissor(0, y, op.cw, op.ch);
      gl.setClearColor(clear[h.tone], 1);
      gl.render(s.scene, heroCam);
    }
    if (wantStats) {
      wantStats = false;
      stats = readStats(gl.getContext(), input, palette);
    }
  };

  let store: ReturnType<typeof root.render> | null = null;
  await new Promise<void>((resolve) => {
    store = root.render(<Driver draw={draw} onReady={resolve} />);
  });

  return {
    canvas,
    frame(next, withStats = false) {
      if (lost || !store) return null;
      input = next;
      wantStats = withStats;
      stats = null;
      advance(performance.now() / 1000, false, store.getState());
      return stats;
    },
    dispose() {
      canvas.removeEventListener('webglcontextlost', handleLost);
      const gl = store?.getState().gl;
      root.unmount();
      for (const s of [paper, deep, heroPaper, heroDeep]) s.material.dispose();
      plane.dispose();
      gl?.dispose();
      gl?.forceContextLoss();
      store = null;
    },
  };
}

/** Samples the regions just drawn (same task: no preserved buffer needed) and rates them on each ground. */
function readStats(gl: WebGLRenderingContext | WebGL2RenderingContext, input: FrameInput, palette: InkPalette): FieldStats {
  const L = input.layout;
  const read = (top: number, w: number, h: number) => {
    const buf = new Uint8Array(w * h * 4);
    gl.readPixels(0, L.height - top - h, w, h, gl.RGBA, gl.UNSIGNED_BYTE, buf);
    return buf;
  };
  const rate = (buf: Uint8Array, ground: Rgb, mode: 'multiply' | 'screen') => {
    let min = Infinity;
    let sum = 0;
    let n = 0;
    for (let i = 0; i < buf.length; i += 16) {
      const c = composite([buf[i], buf[i + 1], buf[i + 2]], ground, mode);
      const r = contrast(c, ground);
      min = Math.min(min, r);
      sum += r;
      n++;
    }
    return { min: Math.round(min * 100) / 100, mean: Math.round((sum / Math.max(1, n)) * 100) / 100 };
  };
  const g = palette.grounds;
  const paperBuf = input.paper ? read(L.rows.paper, L.W, L.H) : null;
  const deepBuf = input.deep ? read(L.rows.deep, L.W, L.H) : null;
  const h = input.hero;
  const heroBuf = h ? read(h.op.sy, h.op.cw, h.op.ch) : null;
  return {
    paper: paperBuf ? rate(paperBuf, g.paper, 'multiply') : null,
    tint: paperBuf ? rate(paperBuf, g.tint, 'multiply') : null,
    deep: deepBuf ? rate(deepBuf, g.deep, 'screen') : null,
    hero: heroBuf && h ? rate(heroBuf, h.tone === 'deep' ? g.deep : g.paper, h.tone === 'deep' ? 'screen' : 'multiply') : null,
  };
}
