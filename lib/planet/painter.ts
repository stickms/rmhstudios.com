import { DROPS, FRAGMENT, VERTEX } from './shader';
import type { Drop, Skin } from './water';

export type Ink = readonly [number, number, number];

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
  night: boolean;
  /** 1 where the start is on the left, -1 where it is on the right. */
  side: 1 | -1;
  ink: Ink;
  signal: Ink;
  /** The page's own colour, which the glass lets through. */
  ground: Ink;
}

/** The planet's one canvas. `null` where there is no WebGL 2: the stylesheet's still planet stays. */
export class Painter {
  private readonly at: Record<string, WebGLUniformLocation | null> = {};
  private readonly numbers = new Float32Array(DROPS * 3);
  private readonly skin = new Float32Array(96);
  /** Device px a CSS px. */
  private density = 0;

  private constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly gl: WebGL2RenderingContext,
    private readonly program: WebGLProgram,
  ) {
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
    const program = gl.createProgram();
    for (const [type, source] of [
      [gl.VERTEX_SHADER, VERTEX],
      [gl.FRAGMENT_SHADER, FRAGMENT],
    ] as const) {
      const shader = gl.createShader(type);
      if (!shader) return ready(null);
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    const aside = gl.getExtension('KHR_parallel_shader_compile');
    const look = () => {
      if (gl.isContextLost()) ready(null);
      else if (aside && !gl.getProgramParameter(program, aside.COMPLETION_STATUS_KHR)) setTimeout(look, 16);
      else ready(gl.getProgramParameter(program, gl.LINK_STATUS) ? Painter.with(canvas, gl, program) : null);
    };
    look();
  }

  private static with(canvas: HTMLCanvasElement, gl: WebGL2RenderingContext, program: WebGLProgram): Painter {
    gl.useProgram(program);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const corner = gl.getAttribLocation(program, 'a');
    gl.enableVertexAttribArray(corner);
    gl.vertexAttribPointer(corner, 2, gl.FLOAT, false, 0, 0);
    return new Painter(canvas, gl, program);
  }

  paint(scene: Scene, density: number): void {
    const { gl, canvas, at, numbers } = this;
    const { box } = scene;
    const width = Math.max(1, Math.round(box.width * density));
    const height = Math.max(1, Math.round(box.height * density));
    if (canvas.width !== width || canvas.height !== height || this.density !== density) {
      canvas.width = width;
      canvas.height = height;
      this.density = density;
      gl.viewport(0, 0, width, height);
    }
    const three = (drops: readonly Drop[]) => {
      drops.forEach((d, i) => numbers.set([d.x, d.y, Math.max(0, d.r)], i * 3));
      return numbers.subarray(0, Math.max(1, drops.length) * 3);
    };
    const drops = scene.drops.slice(0, DROPS);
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
    gl.uniform1f(at.Night!, scene.night ? 1 : 0);
    gl.uniform1f(at.Side!, scene.side);
    gl.uniform3fv(at.Ink!, scene.ink as [number, number, number]);
    gl.uniform3fv(at.Signal!, scene.signal as [number, number, number]);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  release(): void {
    this.gl.deleteProgram(this.program);
    this.gl.getExtension('WEBGL_lose_context')?.loseContext();
  }
}
