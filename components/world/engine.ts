/**
 * The world's renderer (docs/world.md): three.js over one canvas, loaded only when the world opens. It draws the
 * course from `course.ts` in the theme's own colours (the page's ground is the world's space, its ink the lines), runs
 * the ball's physics at a fixed step, and reports a heads-up display to React a few times a second.
 *
 * Its frame loop runs only while the world is open and the tab is visible, and stops on `dispose()` (the rAF
 * allowlist, lib/__tests__/raf-loop-allowlist.test.ts).
 */
import * as THREE from 'three';
import {
  BALL_R,
  buildCourse,
  grade,
  maxPoints,
  newBall,
  points,
  step,
  type Ball,
  type Course,
  type Steer,
  type WorldBlock,
  type WorldEvent,
  type WorldPage,
} from './course';

export interface WorldLabels {
  /** "page   W = {{width}} px" and the like, already translated, with `{{name}}` slots. */
  pageWidth: string;
  hole: string;
  boost: string;
  boostLine: string;
  finale: string;
  finaleLine: string;
  push: string;
  pushLine: string;
  finish: string;
  minSpeed: string;
}

export interface WorldHud {
  phase: 'intro' | 'flying-in' | 'playing' | 'fell' | 'finished';
  speed: number;
  toFinish: number;
  time: number;
  nodes: number;
  words: number;
  jumps: number;
  points: number;
  max: number;
  grade?: 'S' | 'A' | 'B' | 'C';
}

export interface World {
  start(): void;
  again(): void;
  dispose(): void;
}

const fill = (s: string, v: Record<string, string | number>) => s.replace(/\{\{(\w+)\}\}/g, (_, k) => String(v[k] ?? ''));

/** A CSS colour (any syntax the browser knows, oklch included) as a three.js colour, through a 1px canvas. */
function cssColor(css: string): THREE.Color {
  const c = document.createElement('canvas');
  c.width = c.height = 1;
  const g = c.getContext('2d')!;
  g.fillStyle = css;
  g.fillRect(0, 0, 1, 1);
  const [r, gr, b] = g.getImageData(0, 0, 1, 1).data;
  return new THREE.Color(r / 255, gr / 255, b / 255);
}

function themeColors(host: HTMLElement) {
  const cs = getComputedStyle(host);
  const bg = cssColor(cs.getPropertyValue('--site-bg').trim() || cs.backgroundColor);
  const ink = cssColor(cs.getPropertyValue('--site-text').trim() || cs.color);
  const mix = (t: number) => bg.clone().lerp(ink, t);
  return { bg, ink, mix, font: cs.getPropertyValue('--site-font-sans').trim() || 'sans-serif', mono: cs.getPropertyValue('--site-font-mono').trim() || 'monospace' };
}
type Theme = ReturnType<typeof themeColors>;

const css = (c: THREE.Color, a = 1) => `rgba(${Math.round(c.r * 255)},${Math.round(c.g * 255)},${Math.round(c.b * 255)},${a})`;

function wrap(g: CanvasRenderingContext2D, text: string, x: number, y: number, maxW: number, lineH: number, maxLines: number) {
  const wordsList = text.split(' ');
  let line = '';
  let n = 0;
  for (const w of wordsList) {
    const next = line ? `${line} ${w}` : w;
    if (g.measureText(next).width > maxW && line) {
      g.fillText(line, x, y + n * lineH);
      line = w;
      if (++n >= maxLines) return n;
    } else line = next;
  }
  if (line && n < maxLines) {
    g.fillText(line, x, y + n * lineH);
    n++;
  }
  return n;
}

/** A block's face: the panel, its title and text, and its picture when the picture allows being read. */
function blockTexture(b: WorldBlock, t: Theme, anisotropy: number): THREE.CanvasTexture {
  const scale = Math.min(1, 512 / b.w, 512 / b.h);
  const cw = Math.max(32, Math.round(b.w * scale));
  const ch = Math.max(16, Math.round(b.h * scale));
  const c = document.createElement('canvas');
  c.width = cw;
  c.height = ch;
  const g = c.getContext('2d')!;
  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.anisotropy = anisotropy;
  const draw = (img?: HTMLImageElement) => {
    g.fillStyle = css(t.mix(b.kind === 'heading' ? 0.1 : 0.06));
    g.fillRect(0, 0, cw, ch);
    g.strokeStyle = css(t.ink, 0.35);
    g.lineWidth = 1;
    g.strokeRect(0.5, 0.5, cw - 1, ch - 1);
    let textW = cw - 16;
    if (img) {
      const iw = b.kind === 'media' ? cw : cw * 0.45;
      const ratio = Math.max(iw / img.naturalWidth, ch / img.naturalHeight);
      const sw = iw / ratio;
      const sh = ch / ratio;
      g.drawImage(img, (img.naturalWidth - sw) / 2, (img.naturalHeight - sh) / 2, sw, sh, cw - iw, 0, iw, ch);
      textW = cw - iw - 16;
    }
    if (textW > 40) {
      const size = Math.max(9, Math.round((b.kind === 'heading' ? 26 : 15) * scale));
      g.fillStyle = css(t.ink);
      g.textBaseline = 'top';
      g.font = `600 ${size}px ${t.font}`;
      const used = wrap(g, b.title, 8, 8, textW, size * 1.2, b.kind === 'heading' ? 3 : 2);
      g.fillStyle = css(t.ink, 0.62);
      g.font = `400 ${Math.max(8, size - 3)}px ${t.font}`;
      wrap(g, b.body, 8, 12 + used * size * 1.2, textW, (size - 3) * 1.3, Math.floor((ch - 20 - used * size * 1.2) / ((size - 3) * 1.3)));
    }
    tex.needsUpdate = true;
  };
  draw();
  if (b.image) {
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.decoding = 'async';
    img.onload = () => draw(img);
    img.src = b.image;
  }
  return tex;
}

/** A line of mono text standing in the world, always facing the camera, its height in page pixels. */
function label(text: string, t: Theme, height: number, alpha = 1): THREE.Sprite {
  const size = 48;
  const c = document.createElement('canvas');
  const g = c.getContext('2d')!;
  g.font = `400 ${size}px ${t.mono}`;
  const lines = text.split('\n');
  c.width = Math.ceil(Math.max(...lines.map((l) => g.measureText(l).width))) + 8;
  c.height = Math.ceil(size * 1.25 * lines.length);
  g.font = `400 ${size}px ${t.mono}`;
  g.fillStyle = css(t.ink, alpha);
  g.textBaseline = 'top';
  lines.forEach((l, i) => g.fillText(l, 4, i * size * 1.25));
  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  const s = new THREE.Sprite(new THREE.SpriteMaterial({ map: tex, transparent: true, depthWrite: false, fog: true }));
  const k = height / size;
  s.scale.set(c.width * k, c.height * k, 1);
  s.center.set(0, 0);
  return s;
}

/** Height of a block's slab, by what it is. */
const slab = (b: WorldBlock) => (b.kind === 'heading' ? 46 : b.kind === 'media' ? 28 : b.kind === 'text' ? 12 : 6);

export function createWorld(
  canvas: HTMLCanvasElement,
  host: HTMLElement,
  page: WorldPage,
  labels: WorldLabels,
  onHud: (hud: WorldHud) => void,
): World {
  const t = themeColors(host);
  const course: Course = buildCourse(page);
  const W = course.width;
  const dpr = Math.min(window.devicePixelRatio || 1, matchMedia('(pointer: coarse)').matches ? 1.5 : 1.75);
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: dpr < 1.5, powerPreference: 'high-performance' });
  renderer.setPixelRatio(dpr);
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  const aniso = Math.min(8, renderer.capabilities.getMaxAnisotropy());

  const scene = new THREE.Scene();
  scene.background = t.bg;
  scene.fog = new THREE.Fog(t.bg, 1400, 5600);
  const camera = new THREE.PerspectiveCamera(50, 1, 4, 20000);
  scene.add(new THREE.HemisphereLight(t.ink, t.bg, 1.4));
  const sun = new THREE.DirectionalLight(t.ink, 1.2);
  sun.position.set(-0.4, 1, 0.6);
  scene.add(sun);

  // Page x and y to world X and Z: the column is centred on X = 0, and the camera looks toward smaller y (-Z).
  const X = (x: number) => x - W / 2;
  const disposables: { dispose(): void }[] = [];
  const keep = <T extends { dispose(): void }>(d: T) => (disposables.push(d), d);

  // The floor: the page's ground, a grid every 100px and the column's edges, from the start to past the finish.
  const L = course.start - course.finish + 1200;
  const midZ = (course.start + course.finish) / 2;
  const floor = new THREE.Mesh(keep(new THREE.PlaneGeometry(W + 4000, L + 4000)), keep(new THREE.MeshBasicMaterial({ color: t.mix(0.03) })));
  floor.rotation.x = -Math.PI / 2;
  floor.position.set(0, -0.5, midZ);
  scene.add(floor);
  {
    const pts: number[] = [];
    const z0 = course.finish - 600;
    const z1 = course.start + 600;
    for (let x = 0; x <= W; x += 100) pts.push(X(x), 0, z0, X(x), 0, z1);
    for (let z = Math.ceil(z0 / 100) * 100; z <= z1; z += 100) pts.push(X(0), 0, z, X(W), 0, z);
    const g = keep(new THREE.BufferGeometry());
    g.setAttribute('position', new THREE.Float32BufferAttribute(pts, 3));
    scene.add(new THREE.LineSegments(g, keep(new THREE.LineBasicMaterial({ color: t.mix(0.14) }))));
    const edges = keep(new THREE.BufferGeometry());
    edges.setAttribute('position', new THREE.Float32BufferAttribute([X(0), 0.5, z0, X(0), 0.5, z1, X(W), 0.5, z0, X(W), 0.5, z1], 3));
    scene.add(new THREE.LineSegments(edges, keep(new THREE.LineBasicMaterial({ color: t.mix(0.7) }))));
    // Distance ticks every 500px up both edges, counting from the start: how far the ball has climbed.
    for (let d = 0; course.start - d > course.finish; d += 500) {
      for (const side of [-1, 1]) {
        const s = label(String(d), t, 18, 0.7);
        s.position.set(side < 0 ? X(0) - 70 : X(W) + 16, 0, course.start - d);
        scene.add(s);
      }
    }
  }

  // The blocks: slabs in the page's places, their faces the page's own words and pictures.
  const sideMat = keep(new THREE.MeshLambertMaterial({ color: t.mix(0.2) }));
  const edgeMat = keep(new THREE.LineBasicMaterial({ color: t.mix(0.55) }));
  for (const b of page.blocks) {
    const h = slab(b);
    const geo = keep(new THREE.BoxGeometry(b.w, h, b.h));
    const top = keep(new THREE.MeshBasicMaterial({ map: keep(blockTexture(b, t, aniso)) }));
    const mesh = new THREE.Mesh(geo, [sideMat, sideMat, top, sideMat, sideMat, sideMat]);
    mesh.position.set(X(b.x + b.w / 2), h / 2, b.y + b.h / 2);
    scene.add(mesh);
    const edges = new THREE.LineSegments(keep(new THREE.EdgesGeometry(geo)), edgeMat);
    edges.position.copy(mesh.position);
    scene.add(edges);
  }
  // The page's title stands over the finish, and the sections tick off along the start line.
  {
    const s = label(page.title, t, 64);
    s.position.set(X(0), 40, course.finish - 120);
    scene.add(s);
    page.sections.slice(0, 14).forEach((name, i, all) => {
      const n = label(`${String(i + 1).padStart(2, '0')} ${name}`, t, 14, 0.75);
      n.position.set(X((W / Math.max(1, all.length)) * i), 0, course.start + 120);
      scene.add(n);
    });
    const w = label(fill(labels.pageWidth, { width: W }), t, 16);
    w.position.set(X(0), 0, course.start + 70);
    scene.add(w);
    const f = label(labels.finish, t, 20);
    f.position.set(X(W / 2) - 40, 0, course.finish + 40);
    scene.add(f);
  }

  // The ground under a point (the ball's, a hole's): the top of whatever slab it is over, so it rolls up onto posts and off them.
  const groundAt = (x: number, y: number) => {
    let g = 0;
    for (const b of page.blocks) if (x > b.x && x < b.x + b.w && y > b.y && y < b.y + b.h) g = Math.max(g, slab(b));
    return g;
  };

  // The holes, the pads and the push zones, each labelled with the number that matters. A hole breaks through the
  // slab it is on, so it is drawn on the slab's top.
  const holeMat = keep(new THREE.MeshBasicMaterial({ color: t.bg.clone().lerp(new THREE.Color(0, 0, 0), 0.6) }));
  const ringMat = keep(new THREE.MeshBasicMaterial({ color: t.ink, side: THREE.DoubleSide }));
  for (const h of course.holes) {
    const hole = new THREE.Mesh(keep(new THREE.CircleGeometry(h.r, 40)), holeMat);
    hole.rotation.x = -Math.PI / 2;
    const top = groundAt(h.x, h.y);
    hole.position.set(X(h.x), top + 0.6, h.y);
    scene.add(hole);
    const ring = new THREE.Mesh(keep(new THREE.RingGeometry(h.r, h.r + 2, 40)), ringMat);
    ring.rotation.x = -Math.PI / 2;
    ring.position.set(X(h.x), top + 0.8, h.y);
    scene.add(ring);
    const s = label(fill(labels.hole, { radius: Math.round(h.r) }), t, 13, 0.85);
    s.position.set(X(h.x + h.r + 6), top + 4, h.y);
    scene.add(s);
  }
  const padMat = keep(new THREE.MeshBasicMaterial({ color: t.ink, transparent: true, opacity: 0.85 }));
  for (const p of course.pads) {
    // Three chevrons pointing toward the finish.
    for (let i = 0; i < 3; i++) {
      const w = p.x1 - p.x0;
      const shape = new THREE.Shape();
      const d = (p.y1 - p.y0) / 3;
      const y0 = p.y1 - i * d;
      shape.moveTo(-w / 2, 0);
      shape.lineTo(0, -d * 0.8);
      shape.lineTo(w / 2, 0);
      shape.lineTo(w / 2, -d * 0.35);
      shape.lineTo(0, -d * 1.15);
      shape.lineTo(-w / 2, -d * 0.35);
      const m = new THREE.Mesh(keep(new THREE.ShapeGeometry(shape)), padMat);
      m.rotation.x = -Math.PI / 2;
      m.position.set(X((p.x0 + p.x1) / 2), 0.7, y0);
      scene.add(m);
    }
    const head = p.kind === 'finale' ? labels.finale : labels.boost;
    const line = p.kind === 'finale' ? fill(labels.finaleLine, { height: Math.round((p.lift * p.lift) / 3200) }) : fill(labels.boostLine, { speed: p.speed, height: Math.round((p.lift * p.lift) / 3200) });
    const s = label(`${head}\n${line}`, t, 12, 0.9);
    s.position.set(X(p.x1) + 8, 6, p.y0);
    scene.add(s);
  }
  for (const p of course.pushes) {
    const s = label(`${fill(labels.push, { dir: p.accel > 0 ? '→' : '←' })}\n${fill(labels.pushLine, { accel: Math.abs(p.accel) })}`, t, 12, 0.85);
    s.position.set(X(p.accel > 0 ? p.x0 : p.x1) + 4, 34, p.y0 + 20);
    scene.add(s);
  }

  // Nodes: small solids that spin until the ball takes them.
  const nodeGeo = keep(new THREE.OctahedronGeometry(9));
  const nodeMat = keep(new THREE.MeshLambertMaterial({ color: t.ink, emissive: t.mix(0.3) }));
  const nodeMeshes = new Map<number, THREE.Mesh>();
  for (const n of course.nodes) {
    const m = new THREE.Mesh(nodeGeo, nodeMat);
    m.position.set(X(n.x), 26, n.y);
    scene.add(m);
    nodeMeshes.set(n.id, m);
  }

  // The ball and its shadow.
  const ball3 = new THREE.Mesh(keep(new THREE.SphereGeometry(BALL_R, 32, 20)), keep(new THREE.MeshStandardMaterial({ color: t.ink, roughness: 0.3, metalness: 0.25 })));
  scene.add(ball3);
  const shadow = new THREE.Mesh(keep(new THREE.CircleGeometry(BALL_R, 24)), keep(new THREE.MeshBasicMaterial({ color: new THREE.Color(0, 0, 0), transparent: true, opacity: 0.35, depthWrite: false })));
  shadow.rotation.x = -Math.PI / 2;
  scene.add(shadow);

  let ball: Ball = newBall(course);
  let phase: WorldHud['phase'] = 'intro';
  let flyT = 0;
  let ground = 0;
  const input: Steer = { side: 0, throttle: 0, hop: false };
  const keys = new Set<string>();
  let wheel = 0;

  const camPos = new THREE.Vector3();
  const camLook = new THREE.Vector3();
  // The intro frames the first stretch of the climb from above and to the side, the rest running off into the fog.
  const introSpan = Math.min(L * 0.5, 2400);
  const introPos = () => new THREE.Vector3(X(W) + W * 0.55, Math.min(1500, 520 + introSpan * 0.32), course.start + 420);
  const introLook = () => new THREE.Vector3(0, 0, course.start - introSpan * 0.55);
  const chase = (pos: THREE.Vector3, look: THREE.Vector3) => {
    const bx = X(ball.x);
    pos.set(bx * 0.6, 170 + Math.max(0, ball.z) * 0.4 + ground, ball.y + 360);
    look.set(bx * 0.85, 10 + ground, ball.y - 460);
  };
  camPos.copy(introPos());
  camLook.copy(introLook());

  const resize = () => {
    const w = canvas.clientWidth || window.innerWidth;
    const h = canvas.clientHeight || window.innerHeight;
    renderer.setSize(w, h, false);
    camera.aspect = w / h;
    camera.fov = w < h ? 68 : 50;
    camera.updateProjectionMatrix();
  };
  resize();
  const ro = new ResizeObserver(resize);
  ro.observe(canvas);

  const hud = (): WorldHud => ({
    phase,
    speed: Math.round(ball.v),
    toFinish: Math.max(0, Math.round(ball.y - course.finish)),
    time: ball.time,
    nodes: ball.nodes.size,
    words: ball.words,
    jumps: ball.jumps,
    points: points(ball),
    max: maxPoints(course),
    grade: phase === 'finished' ? grade(ball, course) : undefined,
  });

  const onEvent = (e: WorldEvent) => {
    if (e.kind === 'node') {
      const m = nodeMeshes.get(e.id);
      if (m) m.visible = false;
    } else if (e.kind === 'fell') phase = 'fell';
    else if (e.kind === 'finished') phase = 'finished';
  };

  const down = (e: KeyboardEvent) => {
    if (phase !== 'playing') return;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'a', 'd', 'w', 's', ' '].includes(k)) {
      e.preventDefault();
      keys.add(k);
    }
  };
  const up = (e: KeyboardEvent) => keys.delete(e.key.length === 1 ? e.key.toLowerCase() : e.key);
  const onWheel = (e: WheelEvent) => {
    e.preventDefault();
    if (phase === 'playing') wheel = Math.max(-1, Math.min(1, wheel - e.deltaY / 300));
  };
  // Touch: hold on either side of the screen to steer, swipe up to speed up and down to brake, tap to hop.
  let touch: { x: number; y: number; t: number } | null = null;
  let touchSide = 0;
  const pdown = (e: PointerEvent) => {
    if (e.pointerType === 'mouse' || phase !== 'playing') return;
    touch = { x: e.clientX, y: e.clientY, t: performance.now() };
    touchSide = e.clientX < window.innerWidth / 2 ? -1 : 1;
  };
  const pmove = (e: PointerEvent) => {
    if (!touch) return;
    const dy = e.clientY - touch.y;
    if (Math.abs(dy) > 30) wheel = Math.max(-1, Math.min(1, -dy / 200));
  };
  const pup = (e: PointerEvent) => {
    if (touch && performance.now() - touch.t < 180 && Math.hypot(e.clientX - touch.x, e.clientY - touch.y) < 12) keys.add('tap');
    touch = null;
    touchSide = 0;
  };
  window.addEventListener('keydown', down, true);
  window.addEventListener('keyup', up, true);
  canvas.addEventListener('wheel', onWheel, { passive: false });
  canvas.addEventListener('pointerdown', pdown);
  canvas.addEventListener('pointermove', pmove);
  window.addEventListener('pointerup', pup);

  let raf = 0;
  let last = performance.now();
  let acc = 0;
  let hudAt = 0;
  let disposed = false;
  const DT = 1 / 120;
  const tmpPos = new THREE.Vector3();
  const tmpLook = new THREE.Vector3();

  const frame = (now: number) => {
    raf = 0;
    if (disposed) return;
    const dt = Math.min(0.05, (now - last) / 1000);
    last = now;

    if (phase === 'intro') {
      // A slow turn around the whole page while the reader decides to start.
      const a = Math.sin(now / 7000);
      const p = introPos();
      camPos.set(p.x - (1 - a) * W * 0.55, p.y, p.z + a * 120);
      camLook.copy(introLook());
    } else if (phase === 'flying-in') {
      flyT = Math.min(1, flyT + dt / 1.4);
      const e = flyT < 0.5 ? 4 * flyT ** 3 : 1 - (-2 * flyT + 2) ** 3 / 2;
      chase(tmpPos, tmpLook);
      camPos.lerp(tmpPos, e * 0.25 + 0.02);
      camLook.lerp(tmpLook, e * 0.25 + 0.02);
      if (flyT >= 1) phase = 'playing';
    } else {
      input.side = (keys.has('ArrowRight') || keys.has('d') ? 1 : 0) - (keys.has('ArrowLeft') || keys.has('a') ? 1 : 0) || touchSide;
      input.throttle = (keys.has('ArrowUp') || keys.has('w') ? 1 : 0) - (keys.has('ArrowDown') || keys.has('s') ? 1 : 0) || wheel;
      input.hop = keys.has(' ') || keys.has('tap');
      keys.delete('tap');
      wheel *= Math.pow(0.04, dt);
      if (phase === 'playing') {
        acc += dt;
        while (acc >= DT) {
          acc -= DT;
          for (const e of step(ball, course, input, DT)) onEvent(e);
          input.hop = false;
        }
      }
      ground += (groundAt(ball.x, ball.y) - ground) * Math.min(1, dt * 14);
      chase(tmpPos, tmpLook);
      const k = Math.min(1, dt * 5);
      camPos.lerp(tmpPos, k);
      camLook.lerp(tmpLook, k);
    }

    ball3.position.set(X(ball.x), BALL_R + ball.z + ground, ball.y);
    ball3.rotation.x -= (ball.v * dt) / BALL_R;
    ball3.rotation.z -= (ball.vx * dt) / BALL_R;
    shadow.visible = ball.state === 'rolling';
    shadow.position.set(X(ball.x), ground + 1, ball.y);
    shadow.scale.setScalar(Math.max(0.4, 1 - ball.z / 300));
    for (const m of nodeMeshes.values()) if (m.visible) m.rotation.y += dt * 2;

    camera.position.copy(camPos);
    camera.lookAt(camLook);
    renderer.render(scene, camera);

    if (now - hudAt > 100) {
      hudAt = now;
      onHud(hud());
    }
    if (!document.hidden) raf = requestAnimationFrame(frame);
  };
  const onVis = () => {
    if (!document.hidden && !raf && !disposed) {
      last = performance.now();
      raf = requestAnimationFrame(frame);
    }
  };
  document.addEventListener('visibilitychange', onVis);
  raf = requestAnimationFrame(frame);
  onHud(hud());

  return {
    start() {
      if (phase !== 'intro') return;
      phase = 'flying-in';
      flyT = 0;
      onHud(hud());
    },
    again() {
      ball = newBall(course);
      for (const m of nodeMeshes.values()) m.visible = true;
      keys.clear();
      wheel = 0;
      phase = 'flying-in';
      flyT = 0.5;
      onHud(hud());
    },
    dispose() {
      disposed = true;
      if (raf) cancelAnimationFrame(raf);
      document.removeEventListener('visibilitychange', onVis);
      window.removeEventListener('keydown', down, true);
      window.removeEventListener('keyup', up, true);
      window.removeEventListener('pointerup', pup);
      canvas.removeEventListener('wheel', onWheel);
      canvas.removeEventListener('pointerdown', pdown);
      canvas.removeEventListener('pointermove', pmove);
      ro.disconnect();
      scene.traverse((o) => {
        if (o instanceof THREE.Sprite) {
          o.material.map?.dispose();
          o.material.dispose();
        }
      });
      for (const d of disposables) d.dispose();
      renderer.dispose();
    },
  };
}
