/**
 * THE LIGHT: a ball of plasma in WebGL 1 (docs/design/navigation.md, "What it costs"). Two draws a frame: the glass with its
 * fire, one square whose shader only works inside the ball, and every line and light of the tree, one buffer made once. What
 * moves is numbers (`Pose`); no picture, buffer or program is made or thrown away by the frame.
 */
import { fromWheel, toWheel, together } from './colour';
import { ease } from './ease';
import { Pace } from './pace';
import { BALL, COLOURS, HAND, INKS, NAMES, PARTS, PER, SIZE, type Part, type Pose } from './pose';
import { GLASS_F, GLASS_V, LAY_F, LAY_V, LIGHT_F, LIGHT_V, LIMBS } from './shaders';
import { MOST, STRANDS, WILD, twigsOf } from './tree';

type GL = WebGLRenderingContext;
type Uniforms = Record<string, WebGLUniformLocation | null>;

type Mesh = { data: Float32Array; index: Uint16Array };
/** Lines and lights: a corner (4), what it is (4), how fat (1). */
function shapes() {
  const data: number[] = [];
  const index: number[] = [];
  const strip = (steps: number, make: (t: number, side: number) => number[]) => {
    const from = data.length / 9;
    for (let s = 0; s <= steps; s++) {
      data.push(...make(s / steps, -1), ...make(s / steps, 1));
      const o = from + s * 2;
      if (s) index.push(o - 2, o - 1, o, o - 1, o + 1, o);
    }
  };
  const light = (limb: number, kind: number, b: number[], fat: number) => {
    const o = data.length / 9;
    for (const [x, y] of [
      [-1, -1],
      [1, -1],
      [-1, 1],
      [1, 1],
    ])
      data.push(x!, y!, limb, kind, ...b, fat);
    index.push(o, o + 1, o + 2, o + 1, o + 3, o + 2);
  };
  return {
    strip,
    light,
    done: (): Mesh => ({
      data: new Float32Array(data),
      index: new Uint16Array(index),
    }),
  };
}
/** Every line and light of the tree. */
function mesh(): Mesh {
  const { strip, light, done } = shapes();
  const twigs = Array.from({ length: MOST + WILD }, (_, i) => twigsOf(i, i >= MOST)).flat();
  const every = Array.from({ length: LIMBS }, (_, i) => i);
  for (const i of every) strip(22, (t, side) => [t, side, i, 1, 0, 9.5, 0.006, 0, 1]);
  for (const w of twigs) strip(6, (s, side) => [s, side, w.limb, 2, w.from, w.turn, w.long, w.curl, 1]);
  for (const i of every)
    for (const s of STRANDS)
      // The one that reaches for the hand is all restless, and the strongest of them.
      strip(32, (t, side) => {
        const [wild, fat] = i === HAND ? [0.13, s.fat * 1.9] : [s.wild, s.fat];
        return [t, side, i, 0, s.phase, s.freq, s.amp, wild, fat];
      });
  for (const w of twigs) light(w.limb, 4, [w.from, w.turn, w.long, w.curl], 0.8 + 0.4 * Math.abs(w.turn));
  for (const i of every) light(i, 5, [(i * 0.618) % 1, 0.16 + 0.05 * ((i * 7) % 3), 0.02, 0], 1);
  for (const i of every) light(i, 3, [0, 9.5, 0, 0], i < MOST ? 1 : 0.55);
  return done();
}
/** The boughs of the great tree, by which its small names hang: of each its limb, where it leaves that, and its end. */
function leaves(boughs: Float32Array): Mesh {
  const { strip, light, done } = shapes();
  for (let i = 0; i * 4 < boughs.length; i++) {
    const [limb, from, x, y] = boughs.subarray(i * 4) as unknown as [number, number, number, number];
    const own = [from, x, y, i];
    strip(12, (t, side) => [t, side, limb, 7, ...own, 1]);
    strip(20, (t, side) => [t, side, limb, 6, ...own, 1]);
    light(limb, 8, own, 1);
  }
  return done();
}

/** Where everything is, for both canvases: they show one ball. */
export class Life {
  now: Pose = new Float32Array(SIZE);
  private from: Pose = new Float32Array(SIZE);
  private to: Pose = new Float32Array(SIZE);
  private since = new Float64Array(SIZE).fill(-1e9);
  private last = new Float32Array(SIZE).fill(1);
  /** Until when a number is on its way to its end, and whether they have all been brought there. */
  private lands = 0;
  there = true;
  strikes = new Float64Array(LIMBS).fill(-1e9);
  /** The great tree's boughs, and the one a hand is on. */
  boughs: Float32Array | undefined;
  bough = { at: -1, heat: 0, want: 0 };
  hand = { x: 0, y: 0, pull: 0, tx: 0, ty: 0, want: 0 };
  ink = new Float32Array(COLOURS);
  private wanted: Float32Array | undefined;
  /** The colours on the wheel (colour.ts): where they are, and where they go. */
  private wheel = new Float32Array(COLOURS);
  private round: Float32Array | undefined;
  /** The tree's own seconds. */
  time = 0;
  /** Until when something that was asked for is under way. */
  until = 0;
  private next = 0;
  private nth = 0;

  get known(): boolean {
    return this.wanted !== undefined && this.now[BALL]! > 0;
  }
  /** New ends. A number that is on its way to where it is asked to go is left alone, unless it set off at a `guess`. */
  go(pose: Pose, at: number, last: number, guess?: number): void {
    for (let i = 0; i < SIZE; i++) {
      if (last && this.to[i] === pose[i]) {
        if (this.since[i] === guess) this.since[i] = at;
        continue;
      }
      this.from[i] = last ? this.value(i, at) : pose[i]!;
      this.since[i] = last ? at : -1e9;
      this.last[i] = last || 1;
      this.to[i] = pose[i]!;
      if (!last) this.now[i] = pose[i]!;
    }
    this.lands = Math.max(this.lands, at + last);
    this.until = Math.max(this.until, at + last);
    if (last) this.there = false;
  }
  private value(i: number, at: number): number {
    return this.from[i]! + (this.to[i]! - this.from[i]!) * ease((at - this.since[i]!) / this.last[i]!);
  }
  colours(ink: Float32Array, soft: boolean): void {
    const first = !this.wanted;
    this.wanted = ink;
    const to = toWheel(ink);
    if (!soft || first) {
      this.ink.set(ink);
      this.wheel = to;
      this.round = undefined;
      return;
    }
    // The light's own hue leads.
    together(this.wheel, to, INKS.indexOf('light') * 3);
    this.round = to;
  }
  /** One frame on, `dt` seconds after the last. `at` is the window's clock, ms. */
  step(at: number, dt: number): void {
    this.time += dt;
    // To its end however late this frame is: a thread that was held up all the way must not stay half way.
    if (!this.there) {
      this.there = at >= this.lands;
      if (this.there) this.now.set(this.to);
      else for (let i = 0; i < SIZE; i++) this.now[i] = this.value(i, at);
    }
    if (this.round) {
      const soft = 1 - Math.exp(-dt * 7);
      let most = 0;
      for (let i = 0; i < COLOURS; i++) {
        const by = this.round[i]! - this.wheel[i]!;
        this.wheel[i]! += by * soft;
        most = Math.max(most, Math.abs(by));
      }
      fromWheel(this.wheel, this.ink);
      if (most < 0.002) this.arrive();
    }
    const b = this.bough;
    b.heat += (b.want - b.heat) * (1 - Math.exp(-dt * 14));
    const h = this.hand;
    const quick = 1 - Math.exp(-dt * 16);
    h.pull += (h.want - h.pull) * (1 - Math.exp(-dt * (h.want ? 12 : 6)));
    h.x += (h.tx - h.x) * quick;
    h.y += (h.ty - h.y) * quick;
    // Now and then one limb is struck, for nobody.
    if (this.time < 1.2 || at < this.next || this.now[BALL + 6]! < 0.5) return;
    const chance = (n: number) => Math.abs(Math.sin(n) * 43758.5) % 1;
    if (this.next) this.strikes[Math.floor(chance(++this.nth * 12.9898) * (LIMBS - 1))] = at - 60;
    this.next = at + 900 + 1700 * chance(this.nth * 7.77);
  }
  private arrive(): void {
    if (this.round) this.wheel.set(this.round);
    if (this.wanted) this.ink.set(this.wanted);
    this.round = undefined;
  }
  /** Whether something is under way that was asked for. */
  busy(at: number): boolean {
    return (
      at < this.until + 80 ||
      this.bough.want !== Math.round(this.bough.heat) ||
      this.hand.want > 0 ||
      this.hand.pull > 0.02 ||
      at < this.struck + 900
    );
  }
  struck = -1e9;
  /** Nothing is on its way any more. */
  settle(): void {
    this.from.set(this.to);
    this.now.set(this.to);
    this.since.fill(-1e9);
    this.strikes.fill(-1e9);
    this.hand.pull = this.hand.want = 0;
    this.there = true;
    this.arrive();
  }
}

/** One canvas of it. */
export class Light {
  gl: GL | null;
  ready = false;
  /** It had a picture and the browser took it away: it says when it is back. */
  lost = false;
  /** It has been drawn on, so the driver has all it needs. */
  warm = false;
  pace = new Pace();
  part: Part = [-1, -1, 1, 1];
  /** What of it can be seen once nothing is on its way. */
  seen: Part | undefined;
  /** Frames it has shown since it was cleared. */
  drawn = 0;
  private programs: WebGLProgram[] = [];
  private uniforms: Uniforms[] = [];
  private slots: number[] = [];
  private buffers: WebGLBuffer[] = [];
  private count = 0;
  /** The boughs that were made into lines, and how many corners they have. */
  private grown: { of: Float32Array; count: number; buffers: [WebGLBuffer, WebGLBuffer] } | undefined;
  private small: {
    texture: WebGLTexture;
    frame: WebGLFramebuffer;
    w: number;
    h: number;
  } | null = null;
  private wait: { COMPLETION_STATUS_KHR: number } | null = null;
  private G = new Float32Array(LIMBS * 4);
  private K = new Float32Array(LIMBS * 4);

  constructor(public canvas: OffscreenCanvas) {
    this.gl = canvas.getContext('webgl', {
      antialias: false,
      depth: false,
      stencil: false,
      powerPreference: 'low-power',
      // A machine that draws it without a graphics card may be fast enough. How late frames are says that (worker.ts).
      failIfMajorPerformanceCaveat: false,
    });
    if (this.gl) this.begin();
  }

  /** Hands the shaders to the driver and does not ask how it went: asking is what holds a browser up. */
  begin(): void {
    const gl = this.gl!;
    this.wait = gl.getExtension('KHR_parallel_shader_compile');
    this.programs = [
      [GLASS_V, GLASS_F],
      [LIGHT_V, LIGHT_F],
      [LAY_V, LAY_F],
    ].map(([vertex, fragment]) => {
      const p = gl.createProgram();
      for (const [type, text] of [
        [gl.VERTEX_SHADER, vertex!],
        [gl.FRAGMENT_SHADER, fragment!],
      ] as const) {
        const s = gl.createShader(type)!;
        gl.shaderSource(s, text);
        gl.compileShader(s);
        gl.attachShader(p, s);
      }
      gl.bindAttribLocation(p, 0, 'a');
      gl.linkProgram(p);
      return p;
    });
    this.small = null;
    this.grown = undefined;
    this.lost = this.ready = this.warm = false;
    this.drawn = 0;
  }
  lose(): void {
    this.lost = true;
    this.ready = false;
    this.drawn = 0;
  }

  /** Whether the shaders are there. Asked once a frame, without waiting. Throws where the driver will not have them. */
  check(): boolean {
    const { gl, wait, programs } = this;
    if (this.ready) return true;
    if (!gl || gl.isContextLost()) return false;
    if (wait && !programs.every((p) => gl.getProgramParameter(p, wait.COMPLETION_STATUS_KHR))) return false;
    this.uniforms = programs.map((p) => {
      if (!gl.getProgramParameter(p, gl.LINK_STATUS))
        throw new Error(
          (gl.getAttachedShaders(p) ?? []).map((s) => gl.getShaderInfoLog(s)).join('') || gl.getProgramInfoLog(p)!,
        );
      const many: number = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS);
      return Object.fromEntries(
        Array.from({ length: many }, (_, i) => {
          const name = gl.getActiveUniform(p, i)!.name.replace('[0]', '');
          return [name, gl.getUniformLocation(p, name)];
        }),
      );
    });
    // No graphics card: every pixel here is one the page's own frames wait for.
    let name = String(gl.getParameter(gl.RENDERER));
    // Firefox says it here, and warns when it is asked the other way.
    const card = /^webkit webgl$/i.test(name) && gl.getExtension('WEBGL_debug_renderer_info');
    if (card) name = String(gl.getParameter(card.UNMASKED_RENDERER_WEBGL));
    this.pace.dear = /swiftshader|llvmpipe|softpipe|software|basic render/i.test(name);
    this.slots = ['a', 'b', 'f'].map((name) => gl.getAttribLocation(programs[1]!, name));
    const { data, index } = mesh();
    this.count = index.length;
    this.buffers = [new Float32Array([-1, -1, 0, 0, 1, -1, 0, 0, -1, 1, 0, 0, 1, 1, 0, 0]), data].map((numbers) => {
      const buffer = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      gl.bufferData(gl.ARRAY_BUFFER, numbers, gl.STATIC_DRAW);
      return buffer;
    });
    this.buffers.push(gl.createBuffer());
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.buffers[2]!);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, index, gl.STATIC_DRAW);
    gl.enable(gl.BLEND);
    this.ready = true;
    return true;
  }

  clear(): void {
    const { gl } = this;
    this.drawn = 0;
    if (!gl) return;
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
  }

  private square(program: number): void {
    const gl = this.gl!;
    gl.useProgram(this.programs[program]!);
    for (const slot of this.slots) if (slot) gl.disableVertexAttribArray(slot);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffers[0]!);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 0, 0);
  }

  draw({ now, ink, hand, strikes, time, boughs, bough, there: landed }: Life, at: number): void {
    const gl = this.gl!;
    const [W, H] = [this.canvas.width, this.canvas.height];
    const [w, h] = [Math.round(W * this.pace.share), Math.round(H * this.pace.share)];
    const aside = this.pace.share < 1;
    const ball = Object.fromEntries(PARTS.map((name, i) => [name, now[BALL + i]!])) as Record<
      (typeof PARTS)[number],
      number
    >;
    const { rx, ry, x, y } = ball;
    const [x0, y0, x1, y1] = this.part;
    // All of it is worked out in px of the screen, whatever the compositor has made of the canvas.
    const [wide, high] = [(x1 - x0) * rx, (y1 - y0) * ry];
    const one = wide / w;
    gl.bindFramebuffer(gl.FRAMEBUFFER, aside ? this.beside(W, H) : null);
    gl.viewport(0, 0, w, h);
    const { seen } = this;
    if (seen && landed && ball.grown > 0.99) {
      const px = (v: number, from: number, to: number, all: number) => Math.round(((v - from) / (to - from)) * all);
      const [left, right] = [px(seen[0], x0, x1, w), px(seen[2], x0, x1, w)];
      const [low, up] = [h - px(seen[3], y0, y1, h), h - px(seen[1], y0, y1, h)];
      gl.enable(gl.SCISSOR_TEST);
      gl.scissor(left, low, right - left, up - low);
    }
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    let struck = 0;
    for (let i = 0; i < LIMBS; i++) {
      const [from, to] = [i * PER, i * 4];
      this.K.set(now.subarray(from, from + 4), to);
      const age = (at - strikes[i]!) / 1000;
      if (age < 2) struck = Math.max(struck, Math.exp(-age * 4));
      this.G[to] = now[from + 4]!;
      this.G[to + 1] = now[from + 5]!;
      this.G[to + 2] = Math.min(age, 99);
      this.G[to + 3] = now[from + 6]!;
    }
    // From the core to the hand, always a little beside itself.
    this.K.set([hand.x, hand.y, (hand.y - y) * 0.35, (hand.x - x) * 0.2], HAND * 4);
    this.G.set([1, hand.pull * 1.4, 99, hand.pull * ball.pull], HAND * 4);

    const both = (u: Uniforms) => {
      gl.uniform4f(u.uO!, x, y, ball.core, time);
      gl.uniform4f(u.uB!, -x0 * rx, -y0 * ry, rx, ry);
      gl.uniform4f(u.uV!, wide, high, one, 1);
      gl.uniform4f(u.uH!, hand.x, hand.y, hand.pull * ball.pull, ball.disc);
    };
    const [glass, light] = this.uniforms as [Uniforms, Uniforms];
    this.square(0);
    gl.blendFunc(gl.ONE, gl.ZERO);
    both(glass);
    gl.uniform4f(glass.uE!, struck, ball.halo, Math.min(x1 - 1, 0.3) * rx, 1 - ball.twigs);
    INKS.forEach((name, i) => {
      const id = `u${name.replace(/(^|-)./g, (c) => c.at(-1)!.toUpperCase())}`;
      gl.uniform3f(glass[id]!, ink[i * 3]!, ink[i * 3 + 1]!, ink[i * 3 + 2]!);
    });
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

    // Light on light goes toward white and never over it, on the page as in the ball.
    gl.useProgram(this.programs[1]!);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_COLOR);
    both(light);
    gl.uniform4fv(light.uK!, this.K);
    gl.uniform4fv(light.uG!, this.G);
    gl.uniform3fv(light.uC!, ink.subarray(INKS.length * 3));
    gl.uniform4fv(light.uN!, now.subarray(NAMES));
    gl.uniform4f(light.uQ!, ball.fat, ball.weave, ball.twigs, ball.up);
    gl.uniform3f(light.uHot!, ink[9]!, ink[10]!, ink[11]!);
    gl.uniform3f(light.uW!, ball.grown, bough.at, bough.heat);
    this.lines(this.buffers[1]!, this.buffers[2]!, this.count);
    if (boughs?.length && ball.grown > 0.01) {
      if (this.grown?.of !== boughs) this.grow(boughs);
      const { buffers, count } = this.grown!;
      this.lines(...buffers, count);
    }
    this.drawn++;
    gl.disable(gl.SCISSOR_TEST);
    if (!aside) return;
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, W, H);
    this.square(2);
    gl.blendFunc(gl.ONE, gl.ZERO);
    gl.uniform2f(this.uniforms[2]!.uPart!, w / W, h / H);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }

  private lines(corners: WebGLBuffer, index: WebGLBuffer, count: number): void {
    const gl = this.gl!;
    gl.bindBuffer(gl.ARRAY_BUFFER, corners);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, index);
    this.slots.forEach((slot, i) => {
      gl.enableVertexAttribArray(slot);
      gl.vertexAttribPointer(slot, i === 2 ? 1 : 4, gl.FLOAT, false, 36, i * 16);
    });
    gl.drawElements(gl.TRIANGLES, count, gl.UNSIGNED_SHORT, 0);
  }
  /** Lines for other boughs than it had. */
  private grow(of: Float32Array): void {
    const gl = this.gl!;
    const { data, index } = leaves(of);
    const buffers = this.grown?.buffers ?? ([gl.createBuffer(), gl.createBuffer()] as [WebGLBuffer, WebGLBuffer]);
    gl.bindBuffer(gl.ARRAY_BUFFER, buffers[0]);
    gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, buffers[1]);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, index, gl.STATIC_DRAW);
    this.grown = { of, count: index.length, buffers };
  }

  /** Where the small picture is drawn: as large as the canvas, so that it is made once. */
  private beside(w: number, h: number): WebGLFramebuffer {
    const gl = this.gl!;
    const { small } = this;
    if (small?.w === w && small.h === h) return small.frame;
    if (small) {
      gl.deleteTexture(small.texture);
      gl.deleteFramebuffer(small.frame);
    }
    const [texture, frame] = [gl.createTexture(), gl.createFramebuffer()];
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    for (const side of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, side, gl.CLAMP_TO_EDGE);
    for (const way of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, way, gl.LINEAR);
    gl.bindFramebuffer(gl.FRAMEBUFFER, frame);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
    this.small = { texture, frame, w, h };
    return frame;
  }
}
