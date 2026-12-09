/**
 * The globe, line-drawn on paper: meridians every 15 degrees (an hour of the clock apart) and parallels as fine
 * lines, the land as a field of dots, a pin at each office, and the route through the offices, west to east, as
 * great-circle arcs inked emerald to cobalt. The night side is a soft deep-green shade from the real sun position
 * (the `time` prop), and the land dots in the dark turn from emerald to ink, so the reader sees which office is
 * awake.
 *
 * It turns so the meridian facing the reader is the one the page asks for: `lon`, else the stack's progress
 * through `stops` when `stackId` names a stack on the tape, else the `office`'s meridian. It is the site's liquid
 * globe in line drawing (liquid.ts holds the maths): a press and drag take hold of it and turn it freely, it
 * coasts when let go and rides one spring back to the page's meridian (the same spring carries every turn the page
 * asks for); a press sends the Ricker wave of `lib/fluid` over the surface from the spot under the pointer and
 * rocks the ball a few degrees like jelly; a held press sinks into a soft dimple; each new city's pin drops a small
 * wave of its own. The wave lifts everything on the surface by the same amount, in the vertex shaders (body, shade,
 * graticule, meridian, land dots, route, outline) and on the CPU for the pins. It draws only while something moves:
 * at rest the stage asks for no frames.
 *
 * Only Globe.tsx loads this module (lazily, through Scene). No text is drawn here: the office names and their
 * times are the page's own DOM.
 */
import { useEffect, useMemo, useRef } from 'react';
import { useFrame, useThree } from '@react-three/fiber';
import {
  BufferGeometry,
  CatmullRomCurve3,
  Color,
  CylinderGeometry,
  Euler,
  Float32BufferAttribute,
  Line,
  LineBasicMaterial,
  Matrix3,
  Matrix4,
  MeshBasicMaterial,
  Points,
  Quaternion,
  ShaderMaterial,
  SphereGeometry,
  TubeGeometry,
  Vector2,
  Vector3,
  Vector4,
} from 'three';
import type { Group, Material, Mesh, PerspectiveCamera } from 'three';
import { RIPPLE, VelocityTracker } from '@/lib/fluid';
import { ARC_FROM, ARC_TO, arcColor } from '../../ui/arc-math';
import { useScene } from '../context';
import type { SceneProps } from '../context';
import {
  DOT_STEP,
  DRAW_SECONDS,
  GLOBE_FILL,
  GLOBE_OFFICES,
  GLOBE_TILT,
  PIN_H,
  PIN_LIT,
  RIM,
  drawEase,
  faceAtIndex,
  fitDistance,
  graticule,
  landDots,
  limbCircle,
  officeFace,
  officeRoute,
  pinShows,
  sunVector,
  toVec,
  wrap180,
} from './globe-math';
import type { GlobeInput, OfficeId, Vec3 } from './globe-math';
import {
  DROP_DWELL,
  DROP_SCALE,
  LIMB_GLSL,
  MAX_RIPPLES,
  STILL_PX,
  WAVE_GLSL,
  capSpin,
  dragTurn,
  horizonPoint,
  kickWobble,
  newWobble,
  placeRipple,
  pokeKick,
  releaseKick,
  ripplesAlive,
  settleStep,
  stepDimple,
  stepWobble,
  surfaceHeight,
  unbandTilt,
  unprojectToSphere,
  dimpleShape,
} from './liquid';
import type { RippleSlot, Turn } from './liquid';

export interface GlobeSceneProps extends SceneProps {
  /** The office drawn in signal orange; its meridian faces the reader unless `lon` or the stack says otherwise. */
  office?: OfficeId;
  /** The meridian to face, in degrees east (overrides `office` and the stack). */
  lon?: number;
  /** A stack on the tape whose progress turns the globe through `stops`. */
  stackId?: string;
  /** The meridians the stack's items stand at, in order. Default: the offices, west to east. */
  stops?: readonly number[];
  /** Now, in ms since 1970, for the night side; leave it out to draw no night. */
  time?: number;
  /** The pointer's presses and holds, written by the wrapper (Globe.tsx). */
  input?: GlobeInput;
}

const FOV = 20;
const INK = '#0b1411';
const BODY = '#f8f9f6';
const DEEP = '#0a1f1a';
const SIGNAL = '#e8430a';
const LINE = '#0a1f1a';
const OUTLINE = '#7b867f';
const NIGHT_OPACITY = 0.07;
const DEFAULT_STOPS = GLOBE_OFFICES.map((o) => o.face);

const DOT_VERT = /* glsl */ `
  ${WAVE_GLSL}
  uniform vec3 uSun;
  uniform float uSize;
  varying float vDay;
  varying float vFace;
  void main() {
    vec3 n = normalize(position);
    vDay = dot(n, uSun);
    vFace = normalize(normalMatrix * n).z;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position + n * rcHeight(n), 1.0);
    // Smaller toward the outline, as the rows close up there, so the edge never clots.
    gl_PointSize = uSize * (0.35 + 0.65 * clamp(vFace, 0.0, 1.0));
  }
`;
const DOT_FRAG = /* glsl */ `
  uniform vec3 uDay;
  uniform vec3 uNight;
  uniform float uHasSun;
  uniform float uLimb;
  varying float vDay;
  varying float vFace;
  void main() {
    float d = length(gl_PointCoord - 0.5);
    float a = 1.0 - smoothstep(0.38, 0.5, d);
    if (a <= 0.0) discard;
    float day = uHasSun > 0.5 ? smoothstep(-0.05, 0.05, vDay) : 1.0;
    vec3 col = mix(uNight, uDay, day);
    gl_FragColor = vec4(col, a * mix(0.5, 0.78, day) * smoothstep(uLimb - 0.08, uLimb + 0.26, vFace));
    #include <colorspace_fragment>
  }
`;
// The route: its vertex colours, drawn on from Los Angeles to Tokyo as `uDraw` runs 0 to 1 (`aF` is each
// vertex's share of the route). The globe's body hides what passes behind it; near the outline the route fades
// out (`uLimb` is the outline's angle from the camera), so it goes over the horizon instead of standing off the
// edge in the air.
const ARC_VERT = /* glsl */ `
  ${WAVE_GLSL}
  attribute vec3 color;
  attribute float aF;
  varying vec3 vColor;
  varying float vF;
  varying float vAng;
  void main() {
    vColor = color;
    vF = aF;
    vec3 rn = normalize(position);
    vec4 mv = modelViewMatrix * vec4(position + rn * rcHeight(rn), 1.0);
    vec3 c = (modelViewMatrix * vec4(0.0, 0.0, 0.0, 1.0)).xyz;
    vAng = acos(clamp(dot(normalize(mv.xyz), normalize(c)), -1.0, 1.0));
    gl_Position = projectionMatrix * mv;
  }
`;
const ARC_FRAG = /* glsl */ `
  uniform float uDraw;
  uniform float uLimb;
  varying vec3 vColor;
  varying float vF;
  varying float vAng;
  void main() {
    float a = 1.0 - smoothstep(uLimb * (${RIM} - 0.05), uLimb * ${RIM}, vAng);
    if (a <= 0.0 || vF > uDraw) discard;
    gl_FragColor = vec4(vColor, a);
    #include <colorspace_fragment>
  }
`;
const NIGHT_VERT = /* glsl */ `
  ${WAVE_GLSL}
  varying vec3 vN;
  void main() {
    vN = normalize(position);
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position + vN * rcHeight(vN), 1.0);
  }
`;
const NIGHT_FRAG = /* glsl */ `
  uniform vec3 uSun;
  uniform vec3 uColor;
  uniform float uOpacity;
  varying vec3 vN;
  void main() {
    float dark = 1.0 - smoothstep(-0.22, 0.04, dot(normalize(vN), uSun));
    gl_FragColor = vec4(uColor, dark * uOpacity);
    #include <colorspace_fragment>
  }
`;

/** The wave's uniforms, one object shared by every material: the ripples, the dimple and what the outline needs. */
function makeWaveUniforms() {
  return {
    uRip: { value: Array.from({ length: MAX_RIPPLES }, () => new Vector4(0, 0, 1, -1)) },
    uRipK: { value: Array.from({ length: MAX_RIPPLES }, () => 0) },
    uDimple: { value: new Vector4(0, 0, 1, 0) },
    uHorizon: { value: new Vector2(1, 0.15) },
    uDist: { value: 6 },
    uViewToBody: { value: new Matrix3() },
  };
}
type WaveUniforms = ReturnType<typeof makeWaveUniforms>;

/**
 * Three's own line and basic materials, kept as they are (colour, opacity) with the surface lifted along its
 * normal in the vertex shader. `limb` swells the screen-space outline ring instead.
 */
function waveMaterial<M extends Material>(mat: M, u: WaveUniforms, limb = false): M {
  mat.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, u);
    shader.vertexShader = shader.vertexShader
      .replace('#include <common>', `#include <common>\n${WAVE_GLSL}${limb ? LIMB_GLSL : ''}`)
      .replace(
        '#include <begin_vertex>',
        limb
          ? '#include <begin_vertex>\ntransformed.xy *= rcLimbScale(position.xy);'
          : '#include <begin_vertex>\nvec3 rcN = normalize(position);\ntransformed += rcN * rcHeight(rcN);',
      );
  };
  mat.customProgramCacheKey = () => (limb ? 'rc-wave-limb' : 'rc-wave');
  return mat;
}

function polylinesToSegments(lines: [number, number][][], r: number): BufferGeometry {
  const pos: number[] = [];
  for (const line of lines) {
    for (let i = 1; i < line.length; i++) {
      pos.push(...toVec(line[i - 1]![0], line[i - 1]![1], r), ...toVec(line[i]![0], line[i]![1], r));
    }
  }
  const g = new BufferGeometry();
  g.setAttribute('position', new Float32BufferAttribute(pos, 3));
  return g;
}

function useGlobeParts() {
  return useMemo(() => {
    const grid = graticule();
    const gridGeo = polylinesToSegments([...grid.meridians, ...grid.parallels], 1);
    const wave = makeWaveUniforms();
    const gridMat = waveMaterial(new LineBasicMaterial({ color: LINE, transparent: true, opacity: 0.17, depthWrite: false }), wave);

    const meridianGeo = GLOBE_OFFICES.map((o) => {
      const pts: number[] = [];
      for (let i = 0; i <= 90; i++) pts.push(...toVec(o.lon, -90 + 2 * i, 1.0005));
      const g = new BufferGeometry();
      g.setAttribute('position', new Float32BufferAttribute(pts, 3));
      return g;
    });
    const meridianMat = waveMaterial(
      new LineBasicMaterial({ color: ARC_FROM, transparent: true, opacity: 0.7, depthWrite: false }),
      wave,
    );

    const dots = landDots(DOT_STEP);
    const dotPos = new Float32Array(dots.length * 3);
    dots.forEach(([lon, lat], i) => dotPos.set(toVec(lon, lat, 1.001), i * 3));
    const dotGeo = new BufferGeometry();
    dotGeo.setAttribute('position', new Float32BufferAttribute(dotPos, 3));
    const dotMat = new ShaderMaterial({
      vertexShader: DOT_VERT,
      fragmentShader: DOT_FRAG,
      transparent: true,
      depthWrite: false,
      uniforms: {
        ...wave,
        uSun: { value: new Vector3(0, 0, 1) },
        uSize: { value: 4 },
        uDay: { value: new Color(ARC_FROM) },
        uNight: { value: new Color(DEEP) },
        uHasSun: { value: 0 },
        uLimb: { value: 0.15 },
      },
    });

    const bodyGeo = new SphereGeometry(0.994, 96, 64);
    const bodyMat = waveMaterial(new MeshBasicMaterial({ color: BODY }), wave);
    const nightGeo = new SphereGeometry(0.997, 96, 64);
    const nightMat = new ShaderMaterial({
      vertexShader: NIGHT_VERT,
      fragmentShader: NIGHT_FRAG,
      transparent: true,
      depthWrite: false,
      uniforms: {
        ...wave,
        uSun: { value: new Vector3(0, 0, 1) },
        uColor: { value: new Color(DEEP) },
        uOpacity: { value: 0 },
      },
    });

    // The route, inked from emerald at Los Angeles to cobalt at Tokyo by its share of the whole length.
    const arcGeo = officeRoute(96).map((leg) => {
      const curve = new CatmullRomCurve3(leg.points.map((p) => new Vector3(...p)));
      const tube = new TubeGeometry(curve, 160, 0.0042, 6, false);
      const pos = tube.getAttribute('position');
      const colors: number[] = [];
      const share: number[] = [];
      const c = new Color();
      const f0 = leg.f[0]!;
      const f1 = leg.f[leg.f.length - 1]!;
      // A tube's vertices run ring by ring along the curve: ring i of (tubularSegments + 1) sits at u = i / 160.
      const perRing = 7;
      for (let i = 0; i < pos.count; i++) {
        const u = Math.floor(i / perRing) / 160;
        const f = f0 + (f1 - f0) * u;
        c.set(arcColor(f * 100, 100, ARC_FROM, ARC_TO));
        colors.push(c.r, c.g, c.b);
        share.push(f);
      }
      tube.setAttribute('color', new Float32BufferAttribute(colors, 3));
      tube.setAttribute('aF', new Float32BufferAttribute(share, 1));
      return tube;
    });
    const arcMat = new ShaderMaterial({
      vertexShader: ARC_VERT,
      fragmentShader: ARC_FRAG,
      transparent: true,
      uniforms: { ...wave, uDraw: { value: 0 }, uLimb: { value: 0.16 } },
    });

    const stemGeo = new CylinderGeometry(0.0032, 0.0032, 1, 6);
    const headGeo = new SphereGeometry(1, 20, 14);
    const inkMat = new MeshBasicMaterial({ color: INK });
    const signalMat = new MeshBasicMaterial({ color: SIGNAL });

    const limbGeo = new BufferGeometry();
    const ring: number[] = [];
    for (let i = 0; i <= 256; i++) {
      const a = (2 * Math.PI * i) / 256;
      ring.push(Math.cos(a), Math.sin(a), 0);
    }
    limbGeo.setAttribute('position', new Float32BufferAttribute(ring, 3));
    const limbMat = waveMaterial(new LineBasicMaterial({ color: OUTLINE }), wave, true);

    const meridians = meridianGeo.map((g) => {
      const line = new Line(g, meridianMat);
      line.renderOrder = 2;
      line.visible = false;
      return line;
    });
    const dotField = new Points(dotGeo, dotMat);
    dotField.renderOrder = 3;
    // The outline stays put while the globe turns: the stage's camera never moves round it.
    const limb = new Line(limbGeo, limbMat);

    return {
      wave,
      gridGeo,
      gridMat,
      meridians,
      dots: dotField,
      dotMat,
      bodyGeo,
      bodyMat,
      nightGeo,
      nightMat,
      arcGeo,
      arcMat,
      stemGeo,
      headGeo,
      inkMat,
      signalMat,
      limb,
      dispose() {
        for (const g of [gridGeo, ...meridianGeo, dotGeo, bodyGeo, nightGeo, ...arcGeo, stemGeo, headGeo, limbGeo]) g.dispose();
        for (const m of [gridMat, meridianMat, dotMat, bodyMat, nightMat, arcMat, inkMat, signalMat, limbMat]) m.dispose();
      },
    };
  }, []);
}

type Parts = ReturnType<typeof useGlobeParts>;

/** One office's pin: a hairline stem and a bead, in ink, or taller and in signal orange while it is the lit one. */
function Pin({
  index,
  parts,
  lit,
  holder,
}: {
  index: number;
  parts: Parts;
  lit: { current: OfficeId | undefined };
  holder: (g: Group | null) => void;
}) {
  const o = GLOBE_OFFICES[index]!;
  const normal = useMemo(() => new Vector3(...toVec(o.lon, o.lat)), [o]);
  const q = useMemo(() => new Quaternion().setFromUnitVectors(new Vector3(0, 1, 0), normal), [normal]);
  const stem = useRef<Mesh>(null);
  const head = useRef<Mesh>(null);
  const shown = useRef<boolean | null>(null);
  useFrame(() => {
    const on = lit.current === o.id;
    if (shown.current === on || !stem.current || !head.current) return;
    shown.current = on;
    const h = on ? PIN_H * PIN_LIT : PIN_H;
    const mat = on ? parts.signalMat : parts.inkMat;
    stem.current.material = mat;
    head.current.material = mat;
    stem.current.position.set(0, h / 2, 0);
    stem.current.scale.set(1, h, 1);
    head.current.position.set(0, h, 0);
    head.current.scale.setScalar(on ? 0.02 : 0.014);
  });
  return (
    <group ref={holder} position={normal} quaternion={q}>
      <mesh ref={stem} geometry={parts.stemGeo} material={parts.inkMat} renderOrder={4} />
      <mesh ref={head} geometry={parts.headGeo} material={parts.inkMat} renderOrder={4} />
    </group>
  );
}

/** The office nearest a meridian, by the shortest way round. */
function nearestOffice(lon: number): OfficeId {
  let best = GLOBE_OFFICES[0]!;
  for (const o of GLOBE_OFFICES) if (Math.abs(wrap180(o.face - lon)) < Math.abs(wrap180(best.face - lon))) best = o;
  return best.id;
}

const PIN_NORMALS: Vec3[] = GLOBE_OFFICES.map((o) => toVec(o.lon, o.lat));

export default function GlobeScene({ office, lon, stackId, stops = DEFAULT_STOPS, time, input }: GlobeSceneProps) {
  const ctx = useScene();
  const camera = useThree((s) => s.camera) as PerspectiveCamera;
  const size = useThree((s) => s.size);
  const dpr = useThree((s) => s.viewport.dpr);
  const parts = useGlobeParts();
  const globe = useRef<Group>(null);
  const lit = useRef<OfficeId | undefined>(undefined);
  const pins = useRef<(Group | null)[]>([]);
  // The liquid state, all mutated in place from the frame: the turn's springs, the grab, the waves, the dimple,
  // the rocking, and the scene's own clock (seconds, advanced only by frames).
  const live = useRef({
    turn: null as Turn | null,
    grab: null as null | { lon: number; rawLat: number; vLon: VelocityTracker; vLat: VelocityTracker },
    slots: [null, null, null] as (RippleSlot | null)[],
    dimple: { b: [0, 0, 1] as Vec3, amount: 0 },
    wobble: newWobble(),
    clock: 0,
    // The coast home after a drag rides the release spring; until it settles the tape's `FOLLOW` is not used.
    coast: false,
    // The city whose drop wave last landed, and how long the lit city has been the same (seconds).
    dropped: undefined as OfficeId | undefined,
    still: 0,
    inv: new Quaternion(),
    qw: new Quaternion(),
    eul: new Euler(0, 0, 0, 'YXZ'),
    m4: new Matrix4(),
    v: new Vector3(),
  }).current;
  // The route draws on once, from Los Angeles to Tokyo, as the globe arrives on screen. When the scene loads with
  // the host already in view, the still has shown the whole route, so it stays whole.
  const drawT = useRef(0);
  useEffect(() => {
    if (!ctx.visible) return;
    drawT.current = 1;
    parts.arcMat.uniforms.uDraw!.value = 1;
    ctx.invalidate();
  }, [ctx, parts]);

  useEffect(() => () => parts.dispose(), [parts]);

  // The wrapper wakes the scene for a frame when the pointer presses, moves or lets go.
  useEffect(() => {
    if (!input) return;
    input.wake = ctx.invalidate;
    return () => {
      input.wake = null;
      input.held = null;
      input.pokes.length = 0;
    };
  }, [input, ctx]);

  // A new office, meridian or stack asks for a frame: the turn then keeps asking until it settles.
  useEffect(() => {
    ctx.invalidate();
  }, [office, lon, stackId, stops, ctx]);

  // The night side follows the sun; the wrapper hands a new `time` each minute.
  useEffect(() => {
    const has = time !== undefined;
    const s = has ? sunVector(new Date(time)) : [0, 0, 1];
    (parts.dotMat.uniforms.uSun!.value as Vector3).set(s[0]!, s[1]!, s[2]!);
    (parts.nightMat.uniforms.uSun!.value as Vector3).set(s[0]!, s[1]!, s[2]!);
    parts.dotMat.uniforms.uHasSun!.value = has ? 1 : 0;
    parts.nightMat.uniforms.uOpacity!.value = has ? NIGHT_OPACITY : 0;
    ctx.invalidate();
  }, [time, parts, ctx]);

  // Fit the globe to the host: the camera stands back far enough for the outline to span GLOBE_FILL of it.
  const distance = fitDistance(size.width / Math.max(1, size.height), FOV);
  useEffect(() => {
    camera.fov = FOV;
    camera.near = 0.1;
    camera.far = 100;
    camera.position.set(0, 0, distance);
    camera.lookAt(0, 0, 0);
    camera.updateProjectionMatrix();
    const l = limbCircle(distance);
    parts.limb.position.set(0, 0, l.offset);
    parts.limb.scale.set(l.radius, l.radius, 1);
    // Seen from a finite distance the outline lies where a surface normal faces the camera by 1 / distance.
    parts.dotMat.uniforms.uLimb!.value = 1 / distance;
    parts.arcMat.uniforms.uLimb!.value = Math.asin(1 / distance);
    // The surface point on the horizon, for the wave under each part of the outline.
    const hz = horizonPoint(0, distance);
    parts.wave.uHorizon.value.set(Math.hypot(hz[0], hz[1]), hz[2]);
    parts.wave.uDist.value = distance;
    // A dot is a little under half the dot field's spacing, measured at the centre of the globe.
    const radiusPx = (GLOBE_FILL * Math.min(size.width, size.height)) / 2;
    parts.dotMat.uniforms.uSize!.value = Math.max(2, radiusPx * DOT_STEP * (Math.PI / 180) * 0.46 * dpr);
    ctx.invalidate();
  }, [camera, distance, size, dpr, parts, ctx]);

  useFrame((_, rawDt) => {
    const dt = Math.min(rawDt, 0.1);
    const L = live;
    L.clock += dt;
    const now = L.clock;
    const tape = ctx.tape();
    const stack = stackId ? tape.stacks[stackId] : undefined;
    const face = lon ?? (stack ? faceAtIndex(stops, stack.at) : officeFace(office));
    const turn = (L.turn ??= { lon: { value: face, velocity: 0 }, lat: { value: GLOBE_TILT, velocity: 0 } });
    const g = globe.current;
    let busy = false;

    // Presses: a wave from the exact spot under the pointer, in the globe's own coordinates so it stays with the
    // surface as the globe turns, and a little rocking from the torque of the poke. A press off the ball does nothing.
    if (input && input.pokes.length > 0) {
      L.inv.copy(g ? g.quaternion : L.inv.identity()).invert();
      for (const p of input.pokes.splice(0)) {
        const hit = unprojectToSphere(p.ox, p.oy, p.h, FOV, distance);
        if (!hit) continue;
        L.v.set(hit[0], hit[1], hit[2]).applyQuaternion(L.inv);
        placeRipple(L.slots, { b: [L.v.x, L.v.y, L.v.z], t0: now, k: 1 }, now);
        kickWobble(L.wobble, pokeKick(hit));
      }
    }

    // Taking hold: the point grabbed stays under the pointer; letting go keeps the release speed.
    const held = input?.held ?? null;
    if (held) {
      if (!L.grab) {
        L.grab = { lon: turn.lon.value, rawLat: unbandTilt(turn.lat.value), vLon: new VelocityTracker(), vLat: new VelocityTracker() };
        turn.lon = { value: turn.lon.value, velocity: 0 };
        turn.lat = { value: turn.lat.value, velocity: 0 };
      }
      const radius = (GLOBE_FILL * Math.min(held.now.w, held.now.h)) / 2;
      const t = dragTurn(L.grab, held.now.ox - held.start.ox, -(held.now.oy - held.start.oy), radius);
      turn.lon = { value: t.lon, velocity: 0 };
      turn.lat = { value: t.lat, velocity: 0 };
      const at = performance.now();
      L.grab.vLon.add(t.lon, at);
      L.grab.vLat.add(t.lat, at);
      busy = true;
    } else {
      if (L.grab) {
        const v = capSpin(L.grab.vLon.get(), L.grab.vLat.get());
        turn.lon = { value: turn.lon.value, velocity: v.lon };
        turn.lat = { value: turn.lat.value, velocity: v.lat };
        kickWobble(L.wobble, releaseKick(v.lon, v.lat));
        L.grab = null;
        L.coast = true;
      }
      // A target that moves with the tape is followed closely; after a drag the ball coasts home on the softer spring.
      const follow = !!stack && lon === undefined && !L.coast;
      if (settleStep(turn, face, GLOBE_TILT, dt, follow)) busy = true;
      else L.coast = false;
    }
    if (stepWobble(L.wobble, dt)) busy = true;

    // The pose: the turn, then the rocking about the view's own axes.
    g?.rotation.set((turn.lat.value * Math.PI) / 180, (-turn.lon.value * Math.PI) / 180, 0, 'XYZ');
    if (g && (L.wobble.x.value !== 0 || L.wobble.y.value !== 0)) {
      L.qw.setFromEuler(L.eul.set((L.wobble.x.value * Math.PI) / 180, (L.wobble.y.value * Math.PI) / 180, 0, 'YXZ'));
      g.quaternion.premultiply(L.qw);
    }
    g?.updateMatrixWorld();
    L.inv.copy(g ? g.quaternion : L.inv.identity()).invert();

    // The held press sinks into a dimple that follows the pointer, until the press becomes a drag.
    let pressing = false;
    if (held) {
      const travel = Math.hypot(held.now.ox - held.start.ox, held.now.oy - held.start.oy);
      const hit = travel <= STILL_PX ? unprojectToSphere(held.now.ox, held.now.oy, held.now.h, FOV, distance) : null;
      if (hit) {
        pressing = true;
        L.v.set(hit[0], hit[1], hit[2]).applyQuaternion(L.inv);
        L.dimple.b = [L.v.x, L.v.y, L.v.z];
      }
    }
    L.dimple.amount = stepDimple(L.dimple.amount, pressing, dt);
    if (L.dimple.amount > 0) busy = true;

    // The waves into the shared uniforms; the ones that have run their life leave their slot.
    const w = parts.wave;
    for (let i = 0; i < MAX_RIPPLES; i++) {
      const slot = L.slots[i];
      const age = slot ? now - slot.t0 : -1;
      if (slot && age < RIPPLE.life) {
        w.uRip.value[i]!.set(slot.b[0], slot.b[1], slot.b[2], age);
        w.uRipK.value[i] = slot.k;
      } else {
        L.slots[i] = null;
        w.uRip.value[i]!.w = -1;
        w.uRipK.value[i] = 0;
      }
    }
    if (ripplesAlive(L.slots, now)) busy = true;
    w.uDimple.value.set(L.dimple.b[0], L.dimple.b[1], L.dimple.b[2], dimpleShape(L.dimple.amount));
    w.uViewToBody.value.setFromMatrix4(L.m4.makeRotationFromQuaternion(L.inv));

    // A pin rides up and down with the ground under its foot, and shows while its office faces the reader.
    GLOBE_OFFICES.forEach((o, i) => {
      const pin = pins.current[i];
      if (!pin) return;
      const n = PIN_NORMALS[i]!;
      const h = surfaceHeight(n, L.slots, now, L.dimple);
      pin.position.set(n[0], n[1], n[2]).multiplyScalar(1 + h);
      pin.visible = pinShows(o.lon, o.lat, turn.lon.value, turn.lat.value, lit.current === o.id);
    });

    if (drawT.current < 1) {
      drawT.current = Math.min(1, drawT.current + Math.min(dt, 0.1) / DRAW_SECONDS);
      parts.arcMat.uniforms.uDraw!.value = drawEase(drawT.current);
      busy = true;
    }

    // The lit office follows the page at once. Its drop wave lands only when the page has stayed on that city for
    // `DROP_DWELL` and it is not the last city that dropped: scrolling through several drops nothing.
    const want = office ?? (stack ? nearestOffice(face) : undefined);
    if (want !== lit.current) {
      lit.current = want;
      parts.meridians.forEach((m, i) => {
        m.visible = GLOBE_OFFICES[i]!.id === want;
      });
      L.still = 0;
      // The first city the scene shows is the one it starts on: no wave for it.
      if (L.dropped === undefined) L.dropped = want;
      busy = true;
    } else if (want !== L.dropped) {
      L.still += dt;
      const at = GLOBE_OFFICES.findIndex((o) => o.id === want);
      if (L.still >= DROP_DWELL && at >= 0) {
        placeRipple(L.slots, { b: PIN_NORMALS[at]!, t0: now, k: DROP_SCALE }, now);
        L.dropped = want;
      }
      busy = true;
    }
    if (busy) ctx.invalidate();
  });

  return (
    <>
      <group ref={globe}>
        <mesh geometry={parts.bodyGeo} material={parts.bodyMat} renderOrder={0} />
        <mesh geometry={parts.nightGeo} material={parts.nightMat} renderOrder={1} />
        <lineSegments geometry={parts.gridGeo} material={parts.gridMat} renderOrder={2} />
        {parts.meridians.map((m, i) => (
          <primitive key={GLOBE_OFFICES[i]!.id} object={m} />
        ))}
        <primitive object={parts.dots} />
        {parts.arcGeo.map((g, i) => (
          <mesh key={i} geometry={g} material={parts.arcMat} renderOrder={4} />
        ))}
        {GLOBE_OFFICES.map((o, i) => (
          <Pin
            key={o.id}
            index={i}
            parts={parts}
            lit={lit}
            holder={(g) => {
              pins.current[i] = g;
            }}
          />
        ))}
      </group>
      <primitive object={parts.limb} />
    </>
  );
}
