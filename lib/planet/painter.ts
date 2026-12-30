import { ARMS, ARM_FRAGMENT, ARM_VERTEX, DROPS, FRAGMENT, REACH, VERTEX } from './shader';
import type { Drop, Skin } from './water';

export type Ink = readonly [number, number, number];

/** A thread on its way from the planet to its place. */
export interface Arm {
  /** Where it leaves the threads in the ball, and where its middle hangs. */
  root: { x: number; y: number };
  bend: { x: number; y: number };
  drop: Drop;
  /** How far it has the light: 1 for the place that is named. */
  lit: number;
  hue: Ink;
}

export interface Scene {
  /** The canvas's box in the window, CSS px. */
  box: { left: number; top: number; width: number; height: number };
  window: { width: number; height: number };
  planet: Drop;
  drops: readonly Drop[];
  moon: Drop;
  ember: readonly [Drop, Drop];
  skin: Skin;
  /** How far the skin's movement counts: 1 at the window's edge, less once the planet is out. */
  swell: number;
  join: number;
  time: number;
  /** How far the ball has turned about its own axis, and rolled with the page, radians. */
  turn: number;
  roll: number;
  /** How far the sphere in it has turned in four dimensions, radians. */
  hyper: number;
  /** The thread that is lit: the place on screen (THREADS in shader.ts). */
  here: readonly [number, number, number];
  /** The most steps a ray takes in the glass. */
  steps: number;
  /** 1 while words are read off the planet, 0 where there are none. */
  calm: number;
  /** How dark what is behind the glass is, 0 to 1. */
  night: number;
  arms: readonly Arm[];
  /** How far the open planet's own night has come up, 0 to 1, and its colour. */
  dusk: number;
  dark: Ink;
  /** 1 where the start is on the left, -1 where it is on the right. */
  side: 1 | -1;
  ink: Ink;
  signal: Ink;
  /** The theme's four glasses, which the threads are drawn out of. */
  dyes: readonly Ink[];
  /** The page's own colour, which the glass lets through. */
  ground: Ink;
}

/** How large a cell of the canvas is, px (`cells`). */
const CELL = 40;
/** The most cells there can be: a window of 5120 by 2880. */
const CELLS = 128 * 72;
/** How many pieces a tendril is cut in. */
const PIECES = 40;

/**
 * The cells of the window that any of the balls or its light reaches, as triangles in the canvas's own coordinates. The rest
 * of the window is not looked at: with the planet out that is half of a large one. Neighbours share their corners, so no
 * seam shows. Returns how many numbers it wrote, or 0 for more cells than there is room for.
 */
export function cells(
  into: Float32Array,
  size: { width: number; height: number },
  balls: readonly { x: number; y: number; r: number }[],
): number {
  const across = Math.ceil(size.width / CELL);
  const down = Math.ceil(size.height / CELL);
  if (across * down > CELLS) return 0;
  let n = 0;
  for (let row = 0; row < down; row++) {
    for (let col = 0; col < across; col++) {
      const [l, t] = [col * CELL, row * CELL];
      const near = balls.some((b) => {
        const dx = Math.max(l - b.x, 0, b.x - l - CELL);
        const dy = Math.max(t - b.y, 0, b.y - t - CELL);
        return b.r > 0.5 && dx * dx + dy * dy < (b.r + REACH) ** 2;
      });
      if (!near) continue;
      const [x0, x1] = [(l / size.width) * 2 - 1, ((l + CELL) / size.width) * 2 - 1];
      const [y0, y1] = [1 - (t / size.height) * 2, 1 - ((t + CELL) / size.height) * 2];
      into.set([x0, y0, x1, y0, x0, y1, x0, y1, x1, y0, x1, y1], n);
      n += 12;
    }
  }
  return n;
}

/** The planet's one canvas. `null` where there is no WebGL 2: the stylesheet's still planet stays. */
export class Painter {
  private readonly at: Record<string, WebGLUniformLocation | null> = {};
  private readonly numbers = new Float32Array(DROPS * 3);
  private readonly skin = new Float32Array(96);
  private readonly armAt: Record<string, WebGLUniformLocation | null> = {};
  private readonly from = new Float32Array(ARMS * 4);
  private readonly to = new Float32Array(ARMS * 4);
  private readonly hues = new Float32Array(ARMS * 3);
  private readonly grid = new Float32Array(CELLS * 12);
  /** What is drawn from: the whole canvas, its cells, a tendril's pieces, and the four corners of the night. */
  private readonly whole: WebGLVertexArrayObject;
  private readonly some: WebGLVertexArrayObject;
  private readonly someBuffer: WebGLBuffer;
  private readonly ribbon: WebGLVertexArrayObject;
  private readonly sheet: WebGLVertexArrayObject;

  private constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly gl: WebGL2RenderingContext,
    private readonly program: WebGLProgram,
    private readonly arm: WebGLProgram,
  ) {
    const shape = (numbers: Float32Array | number, use: number) => {
      const array = gl.createVertexArray();
      const buffer = gl.createBuffer();
      gl.bindVertexArray(array);
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      if (typeof numbers === 'number') gl.bufferData(gl.ARRAY_BUFFER, numbers, use);
      else gl.bufferData(gl.ARRAY_BUFFER, numbers, use);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
      return { array, buffer };
    };
    this.whole = shape(new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW).array;
    ({ array: this.some, buffer: this.someBuffer } = shape(this.grid.byteLength, gl.DYNAMIC_DRAW));
    const strip = Array.from({ length: PIECES + 1 }, (_, i) => [i / PIECES, -1, i / PIECES, 1]).flat();
    this.ribbon = shape(new Float32Array(strip), gl.STATIC_DRAW).array;
    this.sheet = shape(new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW).array;
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    for (const name of [
      'View',
      'Size',
      'Planet',
      'From',
      'To',
      'Hue',
      'Time',
      'Pass',
      'NightInk',
      'Signal',
      'Side',
      'Dusk',
      'Calm',
    ]) {
      this.armAt[name] = gl.getUniformLocation(arm, `u${name}`);
    }
    for (const name of [
      'View',
      'Window',
      'Planet',
      'Drop',
      'Count',
      'Moon',
      'Ember',
      'Skin',
      'Join',
      'Time',
      'Turn',
      'Hyper',
      'Here',
      'Steps',
      'Calm',
      'Ground',
      'Night',
      'Side',
      'Ink',
      'Signal',
      'Dye',
    ]) {
      this.at[name] = gl.getUniformLocation(program, `u${name}`);
    }
  }

  private mark: WebGLSync | null = null;
  /** Whether everything drawn up to the first time this is asked has reached the canvas. Never waits for it. */
  drawn(): boolean {
    const { gl } = this;
    if (!this.mark) {
      this.mark = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
      gl.flush();
      return false;
    }
    return gl.getSyncParameter(this.mark, gl.SYNC_STATUS) === gl.SIGNALED;
  }

  /**
   * Hands over the painter of a canvas, or null where there can be none. At once where the driver has the program (it keeps
   * those of earlier pages), and otherwise when it is done with it: the page is not held up for a compiler.
   */
  static on(canvas: HTMLCanvasElement, ready: (painter: Painter | null) => void): void {
    const gl = canvas.getContext('webgl2', {
      alpha: true,
      antialias: false,
      depth: false,
      powerPreference: 'low-power',
    });
    if (!gl) return ready(null);
    const build = (vertex: string, fragment: string) => {
      const program = gl.createProgram();
      for (const [type, source] of [
        [gl.VERTEX_SHADER, vertex],
        [gl.FRAGMENT_SHADER, fragment],
      ] as const) {
        const shader = gl.createShader(type);
        if (!shader) return null;
        gl.shaderSource(shader, source);
        gl.compileShader(shader);
        gl.attachShader(program, shader);
      }
      gl.bindAttribLocation(program, 0, 'a');
      gl.linkProgram(program);
      return program;
    };
    const program = build(VERTEX, FRAGMENT);
    const arm = build(ARM_VERTEX, ARM_FRAGMENT);
    if (!program || !arm) return ready(null);
    const both = (what: number) => gl.getProgramParameter(program, what) && gl.getProgramParameter(arm, what);
    const aside = gl.getExtension('KHR_parallel_shader_compile');
    // Firefox has no such extension, and there the page would stand still until the driver answers. A fence behind the
    // compiler's work says when it is done, and asking it never waits.
    const fence = aside ? null : gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
    if (fence) gl.flush();
    const done = () =>
      aside ? both(aside.COMPLETION_STATUS_KHR) : !fence || gl.getSyncParameter(fence, gl.SYNC_STATUS) === gl.SIGNALED;
    const look = () => {
      if (gl.isContextLost()) ready(null);
      else if (!done()) setTimeout(look, 16);
      else ready(both(gl.LINK_STATUS) ? new Painter(canvas, gl, program, arm) : null);
    };
    look();
  }

  /**
   * The canvas has `most` pixels a CSS px, and changes size only with the box. With a `share` under 1 the picture is drawn
   * that much smaller beside it, and laid over the canvas by the graphics card.
   */
  paint(scene: Scene, most: number, share = 1): void {
    const { gl, canvas, at, numbers } = this;
    const { box } = scene;
    const across = Math.max(1, Math.round(box.width * most));
    const down = Math.max(1, Math.round(box.height * most));
    if (canvas.width !== across || canvas.height !== down) {
      canvas.width = across;
      canvas.height = down;
    }
    const density = most * share;
    const width = share < 1 ? Math.max(1, Math.round(box.width * density)) : across;
    const height = share < 1 ? Math.max(1, Math.round(box.height * density)) : down;
    gl.bindFramebuffer(gl.FRAMEBUFFER, share < 1 ? this.smaller(across, down) : null);
    gl.viewport(0, 0, width, height);
    const three = (drops: readonly Drop[]) => {
      drops.forEach((d, i) => numbers.set([d.x, d.y, Math.max(0, d.r)], i * 3));
      return numbers.subarray(0, Math.max(1, drops.length) * 3);
    };
    const drops = scene.drops.slice(0, DROPS);
    gl.clear(gl.COLOR_BUFFER_BIT);
    const arms = this.reach(scene, width / density, height / density, density);
    gl.useProgram(this.program);
    gl.uniform4f(at.View!, box.left, box.top, height / density, density);
    gl.uniform2f(at.Window!, scene.window.width, scene.window.height);
    gl.uniform3fv(at.Planet!, three([scene.planet]));
    gl.uniform3fv(at.Drop!, three(drops));
    gl.uniform1i(at.Count!, drops.length);
    gl.uniform3fv(at.Moon!, three([scene.moon]));
    gl.uniform3fv(at.Ember!, three(scene.ember));
    scene.skin.height.forEach((h, i) => (this.skin[i] = h * scene.swell));
    gl.uniform1fv(at.Skin!, this.skin);
    gl.uniform1f(at.Join!, scene.join);
    gl.uniform1f(at.Time!, scene.time);
    // The sines are worked out here once, and not again for every pixel.
    const angles = (a: number, b: number) => [Math.cos(a), Math.sin(a), Math.cos(b), Math.sin(b)] as const;
    gl.uniform4f(at.Turn!, ...angles(scene.turn, scene.roll));
    gl.uniform4f(at.Hyper!, ...angles(scene.hyper, scene.hyper * 0.618));
    gl.uniform3f(at.Here!, ...scene.here);
    gl.uniform1f(at.Steps!, scene.steps);
    gl.uniform1f(at.Calm!, scene.calm);
    gl.uniform3f(at.Ground!, ...scene.ground);
    gl.uniform1f(at.Night!, scene.night);
    gl.uniform1f(at.Side!, scene.side);
    gl.uniform3fv(at.Ink!, scene.ink as [number, number, number]);
    gl.uniform3fv(at.Signal!, scene.signal as [number, number, number]);
    gl.uniform3fv(at.Dye!, scene.dyes.flat());
    // While the planet is out the canvas is the window, and most of that is empty.
    const size = { width: width / density, height: height / density };
    // The same goes for the limb until the canvas is the sidebar's again.
    const found =
      scene.swell && box.width < scene.window.width * 0.9
        ? 0
        : cells(
            this.grid,
            size,
            [scene.planet, scene.moon, ...drops, ...scene.ember].map((d) => ({
              x: d.x - box.left,
              y: d.y - box.top,
              r: d.r + (scene.swell ? 24 : 0),
            })),
          );
    gl.enable(gl.BLEND);
    if (found) {
      gl.bindVertexArray(this.some);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.someBuffer);
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, this.grid, 0, found);
      gl.drawArrays(gl.TRIANGLES, 0, found / 2);
    } else {
      gl.bindVertexArray(this.whole);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }
    if (arms) {
      gl.useProgram(this.arm);
      gl.uniform1i(this.armAt.Pass!, 2);
      gl.bindVertexArray(this.ribbon);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, (PIECES + 1) * 2, arms);
    }
    if (share < 1) {
      gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, null);
      gl.blitFramebuffer(0, 0, width, height, 0, 0, across, down, gl.COLOR_BUFFER_BIT, gl.LINEAR);
    }
  }

  private aside: { buffer: WebGLFramebuffer; colour: WebGLTexture; width: number; height: number } | null = null;
  /** Room for a picture smaller than the canvas. It is made once a size of canvas, and none of it before it is asked for. */
  private smaller(width: number, height: number): WebGLFramebuffer {
    const { gl } = this;
    this.aside ??= { buffer: gl.createFramebuffer(), colour: gl.createTexture(), width: 0, height: 0 };
    const { aside } = this;
    if (aside.width < width || aside.height < height) {
      [aside.width, aside.height] = [Math.max(aside.width, width), Math.max(aside.height, height)];
      gl.bindTexture(gl.TEXTURE_2D, aside.colour);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, aside.width, aside.height, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.bindFramebuffer(gl.FRAMEBUFFER, aside.buffer);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, aside.colour, 0);
    }
    return aside.buffer;
  }

  /** The night behind the open planet, and its threads on their way out to the places, under the glass. Says how many. */
  private reach(scene: Scene, width: number, height: number, density: number): number {
    const { gl, armAt: at, from, to, hues } = this;
    const arms = scene.arms.slice(0, ARMS);
    if (!arms.length && scene.dusk <= 0) return 0;
    arms.forEach(({ root, bend, drop, lit, hue }, i) => {
      from.set([root.x, root.y, bend.x, bend.y], i * 4);
      to.set([drop.x, drop.y, Math.max(0, drop.r), lit], i * 4);
      hues.set(hue, i * 3);
    });
    gl.useProgram(this.arm);
    gl.enable(gl.BLEND);
    gl.uniform4f(at.View!, scene.box.left, scene.box.top, height, density);
    gl.uniform2f(at.Size!, width, height);
    gl.uniform3f(at.Planet!, scene.planet.x, scene.planet.y, Math.max(0, scene.planet.r));
    gl.uniform4fv(at.From!, from);
    gl.uniform4fv(at.To!, to);
    gl.uniform3fv(at.Hue!, hues);
    gl.uniform1f(at.Time!, scene.time);
    gl.uniform1f(at.Side!, scene.side);
    gl.uniform1f(at.Dusk!, scene.dusk);
    gl.uniform1f(at.Calm!, scene.calm);
    gl.uniform3f(at.NightInk!, ...scene.dark);
    gl.uniform3f(at.Signal!, ...scene.signal);
    gl.uniform1i(at.Pass!, 0);
    gl.bindVertexArray(this.sheet);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    gl.uniform1i(at.Pass!, 1);
    gl.bindVertexArray(this.ribbon);
    if (arms.length) gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, (PIECES + 1) * 2, arms.length);
    return arms.length;
  }

  release(): void {
    this.gl.deleteProgram(this.program);
    this.gl.deleteProgram(this.arm);
    this.gl.getExtension('WEBGL_lose_context')?.loseContext();
  }
}
