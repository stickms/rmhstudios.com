/**
 * The decoder half of the datamosh (spec 8.4): applies the block modes of mosh-plan.ts to the stale frame on the GPU.
 * Two frame textures are ping-ponged; one pass per scroll step writes the next frame, a second draws it to the canvas.
 * Every texture holds rows top first, as the captures do; only the pass to the canvas flips. Nothing is drawn unless
 * the page scrolled: the cost is one full-frame pass and one copy per scroll frame (at most 1280 x 1280).
 */
import { MOSH_INTRA, MOSH_MOVE } from './mosh-plan';

const VERTEX = `#version 300 es
layout(location = 0) in vec2 aPos;
void main() {
  gl_Position = vec4(aPos, 0.0, 1.0);
}
`;

// One frame from the last: per block, keep the pixel, carry it along the scroll with the page's change added, or clear
// it so the live page shows. Colors are premultiplied.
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
  if (mode != ${MOSH_MOVE}u) {
    outColor = prev;
    return;
  }
  ivec2 src = p + uShift;
  if (src.x < 0 || src.y < 0 || src.x >= int(uSide) || src.y >= int(uSide)) {
    outColor = vec4(0.0);
    return;
  }
  vec4 c = texelFetch(uPrev, src, 0);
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
  /** Starts from `frame` (the takeover's canvas, premultiplied) and `capture`, the page the encoder last saw. */
  begin(frame: HTMLCanvasElement, capture: HTMLCanvasElement): boolean;
  /**
   * One step. `shift` is in frame pixels (the frame at p comes from p + shift); the offsets are in CSS pixels into
   * the captures. With `nextCapture` the page seen after the step is that picture, which then becomes the capture.
   */
  step(
    modes: Uint8Array,
    blocks: number,
    shift: { x: number; y: number },
    beforeOff: { x: number; y: number },
    afterOff: { x: number; y: number },
    nextCapture?: HTMLCanvasElement,
  ): boolean;
  dispose(): void;
}

export interface MoshOptions {
  side: number;
  sizeCss: number;
  blockCss: number;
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

export function createMoshRenderer(canvas: HTMLCanvasElement, options: MoshOptions): MoshRenderer | null {
  const { side } = options;
  canvas.width = side;
  canvas.height = side;
  const gl = canvas.getContext('webgl2', {
    alpha: true,
    antialias: false,
    depth: false,
    stencil: false,
    premultipliedAlpha: true,
    preserveDrawingBuffer: false,
  });
  if (!gl) return null;
  const step = compile(gl, VERTEX, STEP);
  const copy = compile(gl, VERTEX, COPY);
  if (!step || !copy) return null;
  let lost = false;
  let disposed = false;
  const onLost = (e: Event) => {
    e.preventDefault();
    lost = true;
  };
  canvas.addEventListener('webglcontextlost', onLost);

  const quad = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, quad);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const vao = gl.createVertexArray();
  gl.bindVertexArray(vao);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  gl.disable(gl.BLEND);
  gl.disable(gl.DEPTH_TEST);

  const texture = (filter: number) => {
    const t = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, t);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    return t;
  };
  const frames = [0, 1].map(() => {
    const t = texture(gl.NEAREST);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, side, side);
    const fb = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t, 0);
    return { t, fb };
  });
  let current = 0;
  let before = texture(gl.LINEAR);
  let after = texture(gl.LINEAR);
  const modesTex = texture(gl.NEAREST);

  const upload = (t: WebGLTexture, source: TexImageSource, premultiply: boolean) => {
    gl.bindTexture(gl.TEXTURE_2D, t);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, premultiply);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, source);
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
  gl.viewport(0, 0, side, side);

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

  const present = () => copyTo(frames[current]!.t, null, true);

  return {
    begin(frame, capture) {
      if (lost || disposed) return false;
      const src = texture(gl.LINEAR);
      // Uploaded unflipped, a canvas is top row first, like the frames; the context's colors are kept premultiplied.
      upload(src, frame, true);
      gl.bindFramebuffer(gl.FRAMEBUFFER, frames[current]!.fb);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      copyTo(src, frames[current]!.fb, false);
      gl.deleteTexture(src);
      upload(before, capture, false);
      upload(after, capture, false);
      present();
      return gl.getError() === gl.NO_ERROR;
    },

    step(modes, blocks, shift, beforeOff, afterOff, nextCapture) {
      if (lost || disposed) return false;
      if (nextCapture) upload(after, nextCapture, false);
      gl.activeTexture(gl.TEXTURE3);
      gl.bindTexture(gl.TEXTURE_2D, modesTex);
      gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8UI, blocks, blocks, 0, gl.RED_INTEGER, gl.UNSIGNED_BYTE, modes);
      const next = 1 - current;
      gl.useProgram(step);
      gl.bindFramebuffer(gl.FRAMEBUFFER, frames[next]!.fb);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, frames[current]!.t);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, before);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, after);
      gl.uniform2i(loc.shift, shift.x, shift.y);
      gl.uniform2f(loc.beforeOff, beforeOff.x, beforeOff.y);
      gl.uniform2f(loc.afterOff, afterOff.x, afterOff.y);
      draw();
      current = next;
      if (nextCapture) {
        // The new picture is now the page the encoder has seen, before and after alike.
        const old = before;
        before = after;
        after = old;
        upload(after, nextCapture, false);
      }
      present();
      return true;
    },

    dispose() {
      if (disposed) return;
      disposed = true;
      canvas.removeEventListener('webglcontextlost', onLost);
      if (!lost) {
        for (const f of frames) {
          gl.deleteFramebuffer(f.fb);
          gl.deleteTexture(f.t);
        }
        gl.deleteTexture(before);
        gl.deleteTexture(after);
        gl.deleteTexture(modesTex);
        gl.deleteBuffer(quad);
        gl.deleteVertexArray(vao);
        gl.deleteProgram(step);
        gl.deleteProgram(copy);
      }
      gl.getExtension('WEBGL_lose_context')?.loseContext();
    },
  };
}
