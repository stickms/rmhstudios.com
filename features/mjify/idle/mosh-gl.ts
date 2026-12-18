/**
 * The decoder half of the datamosh (spec 8.4): applies the block modes of mosh-plan.ts to the stale frame on the GPU.
 * Two frame textures are ping-ponged; one pass per scroll step writes the next frame, a second draws it to the canvas.
 * Every texture holds rows top first, as the captures do; only the pass to the canvas flips. Nothing is drawn unless
 * the page scrolled: the cost is one full-frame pass and one copy per scroll frame (at most 1280 x 1280).
 *
 * Portable by construction: WebGL2 core only (no extension), every texture at the frame's size or the block grid's
 * (captures are scaled down to the frame before upload, so a dense desktop screen does not hold two 2304-pixel copies),
 * nothing allocated per frame, and a low-power context so a laptop with two GPUs stays on the integrated one. The
 * renderer is made while the takeover prepares, so the shaders compile off the scroll path (a first compile can take
 * tens of milliseconds on a phone); its textures and backing store are only allocated when the first scroll begins it.
 * It draws to a page canvas or, in the mosh's worker (./mosh.worker.ts), to an OffscreenCanvas: nothing here needs the
 * document.
 */
import { MOSH_DRAG, MOSH_INTRA, MOSH_SKIP } from './mosh-plan';
import { context2d, isBitmap, type MoshCanvas, type MoshSource, releaseCanvas, scratchCanvas } from './mosh-surface';

const VERTEX = `#version 300 es
layout(location = 0) in vec2 aPos;
void main() {
  gl_Position = vec4(aPos, 0.0, 1.0);
}
`;

// One frame from the last: per block, keep the pixel, carry it along the scroll (with the page's change added where the
// encoder knows the page), or clear it so the live page shows. A carried pixel that would come from beyond the frame
// repeats the frame's edge, as a codec's motion vectors past the picture do: the edge streaks. Colors are premultiplied.
const STEP = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
precision highp usampler2D;
uniform sampler2D uPrev;
uniform sampler2D uBefore;
uniform sampler2D uAfter;
uniform usampler2D uModes;
uniform float uSize;
uniform float uSide;
uniform float uBlock;
uniform ivec2 uShift;
uniform vec2 uBeforeOff;
uniform vec2 uAfterOff;
uniform float uGain;
out vec4 outColor;
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  vec2 css = (vec2(p) + 0.5) * uSize / uSide;
  uint mode = texelFetch(uModes, ivec2(floor(css / uBlock)), 0).r;
  vec4 prev = texelFetch(uPrev, p, 0);
  if (mode == ${MOSH_INTRA}u) {
    outColor = vec4(0.0);
    return;
  }
  if (mode == ${MOSH_SKIP}u) {
    outColor = prev;
    return;
  }
  vec4 c = texelFetch(uPrev, clamp(p + uShift, ivec2(0), ivec2(int(uSide) - 1)), 0);
  if (mode == ${MOSH_DRAG}u) {
    outColor = c;
    return;
  }
  vec3 change = texture(uAfter, (css + uAfterOff) / uSize).rgb - texture(uBefore, (css + uBeforeOff) / uSize).rgb;
  outColor = vec4(clamp(c.rgb + change * uGain * c.a, vec3(0.0), vec3(c.a)), c.a);
}
`;

// The first frame: the takeover's last picture, resampled to the frame's size. `uFlip` reads a canvas source the way
// WebGL hands it over.
const COPY = `#version 300 es
precision highp float;
uniform sampler2D uSrc;
uniform float uSide;
uniform bool uFlip;
out vec4 outColor;
void main() {
  vec2 uv = gl_FragCoord.xy / uSide;
  if (uFlip) uv.y = 1.0 - uv.y;
  outColor = texture(uSrc, uv);
}
`;

export interface MoshRenderer {
  /**
   * Allocates the frames and starts from `frame` (the takeover's picture: its WebGL canvas drawn in this task, or a
   * bitmap of it) and `capture`, the page the encoder last saw. False when it cannot start (a lost context, no 2D
   * context to scale the capture with): the caller then returns the page as it used to.
   */
  begin(frame: MoshSource, capture: MoshSource): boolean;
  /**
   * One step. `modes` has one byte per block. `shift` is in frame pixels (the frame at p comes from p + shift); the
   * offsets are in CSS pixels into the captures. With `nextCapture` the page seen after the step is that picture,
   * which then becomes the capture.
   */
  step(
    modes: Uint8Array,
    shift: { x: number; y: number },
    beforeOff: { x: number; y: number },
    afterOff: { x: number; y: number },
    nextCapture?: MoshSource,
  ): boolean;
  dispose(): void;
}

export interface MoshOptions {
  /** The frame's side in device pixels. */
  side: number;
  sizeCss: number;
  blockCss: number;
  /** Blocks a side. */
  blocks: number;
  gain: number;
}

function compile(gl: WebGL2RenderingContext, vs: string, fs: string): WebGLProgram | null {
  const program = gl.createProgram();
  for (const [type, src] of [
    [gl.VERTEX_SHADER, vs],
    [gl.FRAGMENT_SHADER, fs],
  ] as const) {
    const shader = gl.createShader(type);
    if (!shader) return null;
    gl.shaderSource(shader, src);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
    gl.deleteShader(shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    gl.deleteProgram(program);
    return null;
  }
  return program;
}

export function createMoshRenderer(canvas: MoshCanvas, options: MoshOptions): MoshRenderer | null {
  const { side, blocks } = options;
  // A pixel until it is begun: a takeover that is never scrolled holds no frame-sized buffer for it.
  canvas.width = 1;
  canvas.height = 1;
  // The two canvases' overloads do not merge; both hand back a WebGL2 context for these options.
  const gl = (canvas as OffscreenCanvas).getContext('webgl2', {
    alpha: true,
    antialias: false,
    depth: false,
    stencil: false,
    premultipliedAlpha: true,
    preserveDrawingBuffer: false,
    powerPreference: 'low-power',
  }) as WebGL2RenderingContext | null;
  if (!gl) return null;
  const step = compile(gl, VERTEX, STEP);
  const copy = compile(gl, VERTEX, COPY);
  if (!step || !copy) {
    gl.getExtension('WEBGL_lose_context')?.loseContext();
    return null;
  }
  let lost = false;
  let disposed = false;
  const onLost = (e: Event) => {
    e.preventDefault();
    lost = true;
  };
  // An OffscreenCanvas fires it too; neither canvas's event map names it.
  (canvas as EventTarget).addEventListener('webglcontextlost', onLost);

  const quad = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, quad);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const vao = gl.createVertexArray();
  gl.bindVertexArray(vao);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  gl.disable(gl.BLEND);
  gl.disable(gl.DEPTH_TEST);
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);

  const texture = (filter: number, format: number, w: number) => {
    const t = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, t);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texStorage2D(gl.TEXTURE_2D, 1, format, w, w);
    return t;
  };
  interface Buffers {
    frames: { t: WebGLTexture; fb: WebGLFramebuffer }[];
    /** The page the encoder has seen, and the slot a recapture is uploaded to before it takes that place. */
    seen: WebGLTexture;
    incoming: WebGLTexture;
    modes: WebGLTexture;
  }
  let bufs: Buffers | null = null;
  let current = 0;
  const allocate = (): Buffers => {
    canvas.width = side;
    canvas.height = side;
    gl.viewport(0, 0, side, side);
    const frames = [0, 1].map(() => {
      const t = texture(gl.NEAREST, gl.RGBA8, side);
      const fb = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t, 0);
      return { t, fb };
    });
    return {
      frames,
      seen: texture(gl.LINEAR, gl.RGBA8, side),
      incoming: texture(gl.LINEAR, gl.RGBA8, side),
      modes: texture(gl.NEAREST, gl.R8UI, blocks),
    };
  };

  // Captures arrive at the screen's density (up to 2304 pixels a side); they are drawn down to the frame first. A bitmap
  // is drawn through the scratch canvas whatever its size: browsers disagree on whether the unpack flags apply to one,
  // and do not on a canvas, so its alpha arrives as asked.
  let scratch: MoshCanvas | null = null;
  const fitted = (source: MoshSource): Exclude<MoshSource, ImageBitmap> | null => {
    if (!isBitmap(source) && source.width === side && source.height === side) return source;
    scratch ??= scratchCanvas();
    if (scratch.width !== side) scratch.width = side;
    if (scratch.height !== side) scratch.height = side;
    const ctx = context2d(scratch, false);
    if (!ctx) return null;
    ctx.clearRect(0, 0, side, side);
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(source, 0, 0, side, side);
    return scratch;
  };
  const upload = (t: WebGLTexture, source: MoshSource, premultiply: boolean): boolean => {
    const fit = fitted(source);
    if (!fit) return false;
    gl.bindTexture(gl.TEXTURE_2D, t);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, premultiply);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, fit);
    return true;
  };

  const u = (p: WebGLProgram, name: string) => gl.getUniformLocation(p, name);
  const loc = {
    prev: u(step, 'uPrev'),
    before: u(step, 'uBefore'),
    after: u(step, 'uAfter'),
    modes: u(step, 'uModes'),
    size: u(step, 'uSize'),
    side: u(step, 'uSide'),
    block: u(step, 'uBlock'),
    shift: u(step, 'uShift'),
    beforeOff: u(step, 'uBeforeOff'),
    afterOff: u(step, 'uAfterOff'),
    gain: u(step, 'uGain'),
    src: u(copy, 'uSrc'),
    copySide: u(copy, 'uSide'),
    flip: u(copy, 'uFlip'),
  };
  gl.useProgram(step);
  gl.uniform1i(loc.prev, 0);
  gl.uniform1i(loc.before, 1);
  gl.uniform1i(loc.after, 2);
  gl.uniform1i(loc.modes, 3);
  gl.uniform1f(loc.size, options.sizeCss);
  gl.uniform1f(loc.side, side);
  gl.uniform1f(loc.block, options.blockCss);
  gl.uniform1f(loc.gain, options.gain);
  gl.useProgram(copy);
  gl.uniform1i(loc.src, 0);
  gl.uniform1f(loc.copySide, side);

  const draw = () => gl.drawArrays(gl.TRIANGLES, 0, 3);

  /** Draws texture `t` into `fb` (null: the canvas, flipped to its bottom-up rows). */
  const copyTo = (t: WebGLTexture, fb: WebGLFramebuffer | null, flip: boolean) => {
    gl.useProgram(copy);
    gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, t);
    gl.uniform1i(loc.flip, flip ? 1 : 0);
    draw();
  };

  const present = (b: Buffers) => copyTo(b.frames[current]!.t, null, true);

  return {
    begin(frame, capture) {
      if (lost || disposed || bufs) return false;
      const b = allocate();
      bufs = b;
      // Uploaded unflipped, a canvas is top row first, like the frames; the colors are kept premultiplied. The frame is
      // the frame's size already, so it lands in `incoming`, which nothing holds yet, and is drawn from there.
      if (!upload(b.incoming, frame, true)) return false;
      copyTo(b.incoming, b.frames[current]!.fb, false);
      // No readPixels or getError here: either would stall the pipeline on the first scroll. Chromium, WebKit and
      // Gecko all hand over a WebGL canvas drawn in the same task; a browser that handed over a cleared one would
      // only show the live page, as a return would.
      if (!upload(b.seen, capture, false)) return false;
      present(b);
      return true;
    },

    step(modes, shift, beforeOff, afterOff, nextCapture) {
      const b = bufs;
      if (lost || disposed || !b || gl.isContextLost()) return false;
      if (nextCapture && !upload(b.incoming, nextCapture, false)) return false;
      gl.activeTexture(gl.TEXTURE3);
      gl.bindTexture(gl.TEXTURE_2D, b.modes);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, blocks, blocks, gl.RED_INTEGER, gl.UNSIGNED_BYTE, modes);
      const next = 1 - current;
      gl.useProgram(step);
      gl.bindFramebuffer(gl.FRAMEBUFFER, b.frames[next]!.fb);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, b.frames[current]!.t);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, b.seen);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, nextCapture ? b.incoming : b.seen);
      gl.uniform2i(loc.shift, shift.x, shift.y);
      gl.uniform2f(loc.beforeOff, beforeOff.x, beforeOff.y);
      gl.uniform2f(loc.afterOff, afterOff.x, afterOff.y);
      draw();
      current = next;
      if (nextCapture) [b.seen, b.incoming] = [b.incoming, b.seen];
      present(b);
      return true;
    },

    dispose() {
      if (disposed) return;
      disposed = true;
      (canvas as EventTarget).removeEventListener('webglcontextlost', onLost);
      if (!lost) {
        if (bufs) {
          for (const f of bufs.frames) {
            gl.deleteFramebuffer(f.fb);
            gl.deleteTexture(f.t);
          }
          gl.deleteTexture(bufs.seen);
          gl.deleteTexture(bufs.incoming);
          gl.deleteTexture(bufs.modes);
        }
        gl.deleteBuffer(quad);
        gl.deleteVertexArray(vao);
        gl.deleteProgram(step);
        gl.deleteProgram(copy);
      }
      gl.getExtension('WEBGL_lose_context')?.loseContext();
      // Safari keeps a canvas's backing store until it is collected; a zero size gives it back now (iOS caps the total).
      if (scratch) releaseCanvas(scratch);
      scratch = null;
      releaseCanvas(canvas);
    },
  };
}
