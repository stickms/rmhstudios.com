/**
 * The deal toy: a clear acrylic block with chamfered edges, standing on the page, its front face engraved with the
 * page's own strings (the parties, the amount, the firm and its role, the date) and a strip of the firm's $1 to
 * $10 trillion scale with this deal's place on it. It turns toward the pointer (up to 10 degrees) and settles.
 *
 * Cost: one block (two physical materials with transmission), one engraved plane, a floor, a wall and a contact
 * shadow. Transmission renders the opaque floor and wall once more into a half-resolution target. Frames are drawn
 * only while the pointer eases or the entry settles; at rest nothing is drawn.
 *
 * Only `Tombstone.tsx` loads this file, through `<Scene load>`: three never reaches a route chunk from here.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import { useFrame, useThree } from '@react-three/fiber';
import {
  BoxGeometry,
  CanvasTexture,
  CircleGeometry,
  Color,
  ExtrudeGeometry,
  Mesh,
  MeshBasicMaterial,
  MeshPhysicalMaterial,
  PMREMGenerator,
  PlaneGeometry,
  SRGBColorSpace,
  Shape,
} from 'three';
import type { Group, PerspectiveCamera } from 'three';
import { RoomEnvironment } from 'three/examples/jsm/environments/RoomEnvironment.js';
import { useScene } from '../context';
import type { SceneProps } from '../context';
import { damp } from '../pointer';
import {
  BLOCK,
  CAMERA,
  ENTRY_DEG,
  REST_DEG,
  FACE,
  FACE_H,
  FIGURE,
  chamferOutline,
  deg,
  dotTravel,
  faceLayout,
  tiltFor,
} from './tombstone-math';
import type { FaceText } from './tombstone-math';

export type TombstoneTone = 'paper' | 'deep';

export interface TombstoneSceneProps extends SceneProps, FaceText {
  tone?: TombstoneTone;
  /** The ground's colour under the host, as CSS reads it; the floor and wall are painted with it. */
  ground?: string;
}

/** The site's palette, as the face and the block use it on each ground. */
const PALETTE = {
  paper: {
    ground: '#eef0eb',
    ink: '#0b1411',
    ink2: '#3f4c45',
    line: 'rgba(11, 20, 17, 0.32)',
    shift: ['#0a6b4a', '#0a6480', '#1b3fd6'],
    dot: '#0a6b4a',
    shadow: [10, 31, 26, 0.2],
    tint: '#c9ead9',
    edge: '#6fd3a8',
    edgeBody: '#bfe6d2',
    glow: '#0a6b4a',
    glowAt: 0.06,
    faceEnv: 1.1,
    faceSpec: 1,
    faceTransmission: 0.94,
    edgeEnv: 2.6,
  },
  deep: {
    ground: '#0a1f1a',
    ink: '#eef0eb',
    ink2: '#a9b8b0',
    line: 'rgba(238, 240, 235, 0.34)',
    shift: ['#6fe3b5', '#80cada', '#8fb0ff'],
    dot: '#6fe3b5',
    shadow: [0, 0, 0, 0.42],
    tint: '#bfe9d6',
    edge: '#3fbf8f',
    edgeBody: '#2f7f62',
    glow: '#6fe3b5',
    glowAt: 0.1,
    // The studio is a pale room: on the deep ground its reflections would wash the face grey, so they are kept low.
    // Any diffuse share of the white face reads as grey on the deep ground: the face transmits everything.
    faceEnv: 0.3,
    faceSpec: 0.45,
    faceTransmission: 1,
    edgeEnv: 1.3,
  },
} as const;
const SIGNAL = '#e8430a';
const FAMILY = "'Mona Sans', 'Mona Sans Fallback', ui-sans-serif, system-ui, sans-serif";

/** Texture pixels per face unit (the face is 100 units wide). */
const PX = 13;
const TEX_W = Math.round(100 * PX);
const TEX_H = Math.round(FACE_H * PX);

function useBlockGeometry() {
  return useMemo(() => {
    const c = BLOCK.chamfer;
    const shape = new Shape();
    chamferOutline(BLOCK.w - 2 * c, BLOCK.h - 2 * c, c * 1.4).forEach(([x, y], i) => {
      if (i === 0) shape.moveTo(x, y);
      else shape.lineTo(x, y);
    });
    shape.closePath();
    const depth = BLOCK.d - 2 * c;
    const g = new ExtrudeGeometry(shape, {
      depth,
      bevelEnabled: true,
      bevelThickness: c,
      bevelSize: c,
      bevelSegments: 1,
      curveSegments: 1,
    });
    g.translate(0, 0, -depth / 2);
    return g;
  }, []);
}

/** Where the deal's dot runs on the face: from the scale's $1 end to its place, in face units (already mirrored). */
interface DotPath {
  from: number;
  to: number;
  y: number;
}

/**
 * Paints the face: the mark, the strings and the scale strip, on a transparent canvas. The deal's dot is not
 * painted: it is a mesh of its own that travels to its place as the block settles. Returns that dot's path.
 */
function paintFace(canvas: HTMLCanvasElement, text: FaceText, tone: TombstoneTone, rtl: boolean): DotPath | null {
  const ctx = canvas.getContext('2d');
  if (!ctx) return null;
  const pal = PALETTE[tone];
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  // The amount and its unit take the site's figure width and tracking (112.5%, -0.03em); the rest is text width.
  const setFont = (size: number, weight: number, wide = false) => {
    ctx.font = `${weight} ${wide ? `${FIGURE.stretch} ` : ''}${size * PX}px ${FAMILY}`;
    (ctx as CanvasRenderingContext2D & { letterSpacing?: string }).letterSpacing = wide
      ? `${(FIGURE.tracking * size * PX).toFixed(2)}px`
      : '0px';
  };
  const measure = (s: string, size: number, weight: number, wide = false) => {
    setFont(size, weight, wide);
    return ctx.measureText(s).width / PX;
  };
  const layout = faceLayout(text, measure);
  // Under RTL the face mirrors: every run starts from the right edge.
  const X = (x: number) => (rtl ? 100 - x : x) * PX;
  ctx.direction = rtl ? 'rtl' : 'ltr';
  ctx.textBaseline = 'alphabetic';

  // The mark: the hexagon ring and its dot, from the logo's 100-unit box.
  const m = layout.mark;
  const k = (m.size * PX) / 100;
  const ox = rtl ? X(m.x) - m.size * PX : X(m.x);
  const oy = m.y * PX;
  const ring = new Path2D('M50 4 90 27v46L50 96 10 73V27Zm0 20L27.5 37v26L50 76l22.5-13V37Z');
  ctx.save();
  ctx.translate(ox, oy);
  ctx.scale(k, k);
  ctx.fillStyle = pal.ink;
  ctx.fill(ring, 'evenodd');
  ctx.beginPath();
  ctx.arc(50, 50, 7, 0, Math.PI * 2);
  ctx.fillStyle = pal.dot;
  ctx.fill();
  ctx.restore();

  // The amount and its unit read as one left-to-right run in every language ("$955 billion", as the page's own
  // figure does): under RTL the pair is laid out unmirrored, its right end on the face's start edge.
  const amountRun = layout.runs.find((r) => r.kind === 'amount');
  const unitRun = layout.runs.find((r) => r.kind === 'unit');
  const pairBeside = Boolean(rtl && amountRun && unitRun && Math.abs(unitRun.y - amountRun.y) < 0.01);
  let pairLeft = 0;
  if (pairBeside && amountRun && unitRun) {
    const wA = measure(amountRun.text, amountRun.size, amountRun.weight, true);
    const wU = measure(unitRun.text, unitRun.size, unitRun.weight, true);
    const gapU = unitRun.x - amountRun.x - wA;
    pairLeft = X(amountRun.x) - (wA + gapU + wU) * PX;
  }
  for (const r of layout.runs) {
    setFont(r.size, r.weight, r.wide);
    const end = Boolean(r.alignEnd) !== rtl;
    ctx.textAlign = end ? 'right' : 'left';
    let drawX = X(r.x);
    if (pairBeside && amountRun && unitRun && (r === amountRun || r === unitRun)) {
      ctx.direction = 'ltr';
      ctx.textAlign = 'left';
      drawX = r === amountRun ? pairLeft : pairLeft + (unitRun.x - amountRun.x) * PX;
    }
    if (r.kind === 'amount') {
      const w = ctx.measureText(r.text).width;
      const x0 = pairBeside ? drawX : rtl ? X(r.x) - w : X(r.x);
      const grad = ctx.createLinearGradient(x0, 0, x0 + w, 0);
      grad.addColorStop(0, pal.shift[0]);
      grad.addColorStop(0.5, pal.shift[1]);
      grad.addColorStop(1, pal.shift[2]);
      ctx.fillStyle = grad;
    } else {
      ctx.fillStyle =
        r.kind === 'what' || r.kind === 'role' || r.kind === 'date' || r.kind === 'scale-label' ? pal.ink2 : pal.ink;
    }
    ctx.fillText(r.text, drawX, r.y * PX);
    ctx.direction = rtl ? 'rtl' : 'ltr';
  }

  // The hairline over the firm's lines.
  ctx.fillStyle = pal.line;
  const lx = Math.min(X(layout.rule.x0), X(layout.rule.x1));
  ctx.fillRect(lx, layout.rule.y * PX, Math.abs(X(layout.rule.x1) - X(layout.rule.x0)), Math.max(2, 0.22 * PX));

  // The scale strip: the axis and a tick per decade.
  const s = layout.scale;
  if (!s) return null;
  {
    const y = s.y * PX;
    const sx0 = Math.min(X(s.x0), X(s.x1));
    ctx.fillRect(sx0, y - 1, Math.abs(X(s.x1) - X(s.x0)), 2);
    s.ticks.forEach((t, i) => {
      const h = (i % 3 === 0 ? 1.6 : 0.9) * PX;
      ctx.fillRect(X(t) - 1, y - h, 2, h);
    });
  }
  const mirror = (x: number) => (rtl ? 100 - x : x);
  return { from: mirror(s.x0), to: mirror(s.dot), y: s.y };
}

/** Face units (100 across the face, y down from its top) to the block's local x and y. */
const faceX = (x: number) => -FACE.w / 2 + (x / 100) * FACE.w;
const faceY = (y: number) => FACE.h / 2 - (y / 100) * FACE.w;
/** The dot's radius, in face units. */
const DOT_R = 1.15;

/** The floor's contact shadow: a soft ellipse in the ground's own dark, on a transparent canvas. */
function paintShadow(canvas: HTMLCanvasElement, tone: TombstoneTone) {
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const [r, g, b, a] = PALETTE[tone].shadow;
  const { width: w, height: h } = canvas;
  ctx.clearRect(0, 0, w, h);
  ctx.save();
  ctx.translate(w / 2, h / 2);
  ctx.scale(1, h / w);
  const grad = ctx.createRadialGradient(0, 0, 0, 0, 0, w / 2);
  grad.addColorStop(0, `rgba(${r}, ${g}, ${b}, ${a})`);
  grad.addColorStop(0.45, `rgba(${r}, ${g}, ${b}, ${a * 0.55})`);
  grad.addColorStop(1, `rgba(${r}, ${g}, ${b}, 0)`);
  ctx.fillStyle = grad;
  ctx.beginPath();
  ctx.arc(0, 0, w / 2, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();
}

export default function TombstoneScene({
  tone = 'paper',
  ground,
  title,
  amount,
  unit,
  what,
  firm,
  role,
  date,
  scale,
}: TombstoneSceneProps) {
  const ctx = useScene();
  const gl = useThree((s) => s.gl);
  const scene = useThree((s) => s.scene);
  const camera = useThree((s) => s.camera) as PerspectiveCamera;
  const pal = PALETTE[tone];
  const groundColor = ground ?? pal.ground;

  const block = useBlockGeometry();
  const facePlane = useMemo(() => new PlaneGeometry(FACE.w, FACE.h), []);
  const floorPlane = useMemo(() => new PlaneGeometry(60, 60), []);
  const shadowPlane = useMemo(() => new PlaneGeometry(BLOCK.w * 1.3, BLOCK.d * 2.6), []);

  // The two acrylic materials: the faces nearly clear, the chamfers and sides holding the green, as thick acrylic does.
  const mats = useMemo(() => {
    const face = new MeshPhysicalMaterial({
      color: '#ffffff',
      transmission: pal.faceTransmission,
      thickness: BLOCK.d,
      roughness: 0.05,
      ior: 1.5,
      attenuationColor: new Color(pal.tint),
      attenuationDistance: 1.6,
      specularIntensity: pal.faceSpec,
      envMapIntensity: pal.faceEnv,
      toneMapped: false,
    });
    const edge = new MeshPhysicalMaterial({
      color: pal.edgeBody,
      transmission: 0.6,
      thickness: BLOCK.w,
      roughness: 0.04,
      ior: 1.5,
      attenuationColor: new Color(pal.edge),
      attenuationDistance: 1.5,
      emissive: new Color(pal.glow),
      emissiveIntensity: pal.glowAt,
      envMapIntensity: pal.edgeEnv,
      toneMapped: false,
    });
    return [face, edge];
  }, [pal]);

  const flat = useMemo(() => {
    const color = new Color(groundColor);
    return {
      floor: new MeshBasicMaterial({ color, toneMapped: false }),
      wall: new MeshBasicMaterial({ color, toneMapped: false }),
    };
  }, [groundColor]);

  // The engraving and the shadow, painted on 2D canvases.
  const [faceCanvas] = useState(() => {
    const c = document.createElement('canvas');
    c.width = TEX_W;
    c.height = TEX_H;
    return c;
  });
  const faceTex = useMemo(() => {
    const t = new CanvasTexture(faceCanvas);
    t.colorSpace = SRGBColorSpace;
    t.anisotropy = 4;
    return t;
  }, [faceCanvas]);
  const faceMat = useMemo(
    () =>
      new MeshBasicMaterial({
        map: faceTex,
        transparent: true,
        depthWrite: false,
        toneMapped: false,
        polygonOffset: true,
        polygonOffsetFactor: -2,
      }),
    [faceTex],
  );
  const shadow = useMemo(() => {
    const c = document.createElement('canvas');
    c.width = 256;
    c.height = 128;
    paintShadow(c, tone);
    const t = new CanvasTexture(c);
    t.colorSpace = SRGBColorSpace;
    return { tex: t, mat: new MeshBasicMaterial({ map: t, transparent: true, depthWrite: false, toneMapped: false }) };
  }, [tone]);

  // The deal's dot on the scale strip: a small disc of its own, in the one signal colour.
  const dotPath = useRef<DotPath | null>(null);
  const dotGeo = useMemo(() => new CircleGeometry((DOT_R / 100) * FACE.w, 24), []);
  // Transparent so it is drawn after the acrylic and never into the transmission pass (it would show twice, refracted).
  const dotMat = useMemo(
    () =>
      new MeshBasicMaterial({
        color: SIGNAL,
        transparent: true,
        depthWrite: false,
        toneMapped: false,
        polygonOffset: true,
        polygonOffsetFactor: -4,
      }),
    [],
  );
  const dot = useRef<Mesh>(null);

  // Paint now (in whatever face is loaded), and again once Mona Sans has loaded.
  const scaleAt = scale?.position;
  const scaleFrom = scale?.from;
  const scaleTo = scale?.to;
  useEffect(() => {
    let live = true;
    const rtl = document.documentElement.dir === 'rtl';
    const strip =
      scaleAt === undefined || scaleFrom === undefined || scaleTo === undefined
        ? undefined
        : { position: scaleAt, from: scaleFrom, to: scaleTo };
    const text: FaceText = { title, amount, unit, what, firm, role, date, scale: strip };
    const paint = () => {
      if (!live) return;
      dotPath.current = paintFace(faceCanvas, text, tone, rtl);
      faceTex.needsUpdate = true;
      ctx.invalidate();
    };
    paint();
    const fonts = document.fonts;
    if (fonts) {
      Promise.all([
        fonts.load(`600 40px 'Mona Sans'`, title),
        fonts.load(`560 ${FIGURE.stretch} 40px 'Mona Sans'`, amount),
        fonts.load(`500 ${FIGURE.stretch} 40px 'Mona Sans'`, unit),
        fonts.load(`400 40px 'Mona Sans'`, role),
      ])
        // A face that fails to load repaints in the fallback face.
        .then(paint, paint);
    }
    return () => {
      live = false;
    };
  }, [faceCanvas, faceTex, tone, title, amount, unit, what, firm, role, date, scaleAt, scaleFrom, scaleTo, ctx]);

  // A small studio with one green strip, so the chamfers catch the site's green as the block turns.
  useEffect(() => {
    const pmrem = new PMREMGenerator(gl);
    const room = new RoomEnvironment();
    const stripGeo = new BoxGeometry(0.6, 6, 8);
    const stripMat = new MeshBasicMaterial({ color: new Color(0.12, 1.4, 0.75) });
    const strip = new Mesh(stripGeo, stripMat);
    strip.position.set(-6.5, 3, 1);
    room.add(strip);
    // A softbox behind the camera, turned on its corner: the diagonal sheen across the face.
    const boxGeo = new BoxGeometry(3.2, 3.2, 0.1);
    const boxMat = new MeshBasicMaterial({ color: new Color(2.2, 2.2, 2.1) });
    const softbox = new Mesh(boxGeo, boxMat);
    softbox.position.set(-3.4, -1.6, 9);
    softbox.lookAt(0, 0, 0);
    softbox.rotateZ(Math.PI / 4);
    room.add(softbox);
    const env = pmrem.fromScene(room, 0.04).texture;
    scene.environment = env;
    room.dispose();
    stripGeo.dispose();
    boxGeo.dispose();
    boxMat.dispose();
    stripMat.dispose();
    pmrem.dispose();
    // The transmission pass only sees a flat floor and wall: half resolution is enough.
    const scaleBefore = gl.transmissionResolutionScale;
    gl.transmissionResolutionScale = 0.5;
    ctx.invalidate();
    return () => {
      gl.transmissionResolutionScale = scaleBefore;
      if (scene.environment === env) scene.environment = null;
      env.dispose();
    };
  }, [gl, scene, ctx]);

  useEffect(() => {
    camera.fov = CAMERA.fov;
    camera.position.set(...CAMERA.position);
    camera.lookAt(...CAMERA.target);
    camera.updateProjectionMatrix();
    ctx.invalidate();
  }, [camera, ctx]);

  useEffect(
    () => () => {
      block.dispose();
      facePlane.dispose();
      floorPlane.dispose();
      shadowPlane.dispose();
    },
    [block, facePlane, floorPlane, shadowPlane],
  );
  useEffect(() => () => mats.forEach((m) => m.dispose()), [mats]);
  useEffect(
    () => () => {
      flat.floor.dispose();
      flat.wall.dispose();
    },
    [flat],
  );
  useEffect(
    () => () => {
      faceMat.dispose();
      faceTex.dispose();
    },
    [faceMat, faceTex],
  );
  useEffect(
    () => () => {
      dotGeo.dispose();
      dotMat.dispose();
    },
    [dotGeo, dotMat],
  );
  useEffect(
    () => () => {
      shadow.mat.dispose();
      shadow.tex.dispose();
    },
    [shadow],
  );

  // Pointer tilt (the stage eases the pointer and asks for frames while it travels) plus the entry settle.
  const group = useRef<Group>(null);
  const entry = useRef(deg(ENTRY_DEG));
  useFrame((_, dt) => {
    if (ctx.visible && entry.current !== 0) {
      const next = damp(entry.current, 0, 2.6, dt);
      entry.current = Math.abs(next) < 1e-4 ? 0 : next;
      ctx.invalidate();
    }
    const tilt = tiltFor(ctx.pointer);
    const g = group.current;
    if (g) {
      g.rotation.x = tilt.x;
      g.rotation.y = deg(REST_DEG) + tilt.y + entry.current;
    }
    // The dot runs from $1 to the deal's place on the scale while the block settles.
    const d = dot.current;
    const path = dotPath.current;
    if (d) {
      d.visible = path !== null;
      if (path) {
        const x = path.from + (path.to - path.from) * dotTravel(entry.current / deg(ENTRY_DEG));
        d.position.set(faceX(x), faceY(path.y), BLOCK.d / 2 + 0.004);
      }
    }
  });

  const foot = -BLOCK.h / 2;
  return (
    <>
      <ambientLight intensity={tone === 'deep' ? 0.4 : 0.7} />
      <directionalLight position={[-2, 6, 3]} intensity={1.8} color="#fffdf6" />
      <directionalLight position={[4, 1.5, -3]} intensity={tone === 'deep' ? 1.4 : 0.9} color={pal.glow} />
      {/* The page: a floor and a wall in the ground's own colour (opaque, so the acrylic has something to bend). */}
      <mesh geometry={floorPlane} material={flat.floor} rotation={[-Math.PI / 2, 0, 0]} position={[0, foot, 0]} />
      <mesh geometry={floorPlane} material={flat.wall} position={[0, 0, -6]} />
      <mesh
        geometry={shadowPlane}
        material={shadow.mat}
        rotation={[-Math.PI / 2, 0, 0]}
        position={[0, foot + 0.002, 0.02]}
      />
      {/* The block turns about its foot, as a standing object does. */}
      <group position={[0, foot, 0]}>
        <group ref={group}>
          <group position={[0, BLOCK.h / 2, 0]}>
            <mesh geometry={block} material={mats} />
            <mesh geometry={facePlane} material={faceMat} position={[0, 0, BLOCK.d / 2 + 0.002]} />
            <mesh ref={dot} geometry={dotGeo} material={dotMat} visible={false} />
          </group>
        </group>
      </group>
    </>
  );
}
