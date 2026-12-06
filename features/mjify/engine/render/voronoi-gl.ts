/**
 * Depth-cone Voronoi renderer (design section 3, deviation 1). Every cell is an instanced cone whose depth is the
 * distance from its seed, so the depth test leaves each pixel with the nearest seed in a single pass. The renderer
 * never schedules frames; the caller decides when to call `draw`.
 */
import { CONE_RADIUS_CELLS, CONE_SEGMENTS } from '../constants';
import type { RendererOptions, VoronoiRenderer } from '../types';

const CONE_INDEX_COUNT = CONE_SEGMENTS * 3;

const VERTEX_SOURCE = `#version 300 es
precision highp float;
precision highp int;
layout(location = 0) in vec3 aCorner;
layout(location = 1) in vec2 aSeed;
layout(location = 2) in vec4 aColor;
uniform float uSpace;
uniform int uSide;
uniform float uRadius;
flat out vec4 vColor;
out vec2 vOffset;
flat out vec2 vHome;
void main() {
  float radius = uRadius * uSpace / float(uSide);
  vec2 offset = aCorner.xy * radius;
  vec2 p = aSeed + offset;
  gl_Position = vec4(p.x / uSpace * 2.0 - 1.0, 1.0 - p.y / uSpace * 2.0, aCorner.z * 2.0 - 1.0, 1.0);
  vColor = aColor;
  vOffset = offset;
  vec2 cell = vec2(float(gl_InstanceID % uSide), float(gl_InstanceID / uSide));
  vHome = (cell + 0.5) * uSpace / float(uSide);
}
`;

const FRAGMENT_PLAIN = `#version 300 es
precision highp float;
flat in vec4 vColor;
in vec2 vOffset;
flat in vec2 vHome;
out vec4 outColor;
void main() {
  outColor = vec4(vColor.rgb, 1.0);
}
`;

const FRAGMENT_TEXTURED = `#version 300 es
precision highp float;
precision highp sampler2D;
flat in vec4 vColor;
in vec2 vOffset;
flat in vec2 vHome;
uniform sampler2D uTex;
uniform float uSpace;
uniform float uMix;
out vec4 outColor;
void main() {
  vec3 page = texture(uTex, (vHome + vOffset) / uSpace).rgb;
  outColor = vec4(mix(page, vColor.rgb, uMix), 1.0);
}
`;

function buildConeVertices(): Float32Array {
  // The rim polygon is scaled so that it contains the unit circle: a rim pixel is then never cut short of the radius.
  const rim = 1 / Math.cos(Math.PI / CONE_SEGMENTS);
  const v = new Float32Array((CONE_SEGMENTS + 1) * 3);
  for (let i = 0; i < CONE_SEGMENTS; i++) {
    const a = (i / CONE_SEGMENTS) * Math.PI * 2;
    v[(i + 1) * 3] = Math.cos(a) * rim;
    v[(i + 1) * 3 + 1] = Math.sin(a) * rim;
    v[(i + 1) * 3 + 2] = 1;
  }
  return v;
}

function buildConeIndices(): Uint8Array {
  const idx = new Uint8Array(CONE_INDEX_COUNT);
  for (let i = 0; i < CONE_SEGMENTS; i++) {
    idx[i * 3] = 0;
    idx[i * 3 + 1] = 1 + i;
    idx[i * 3 + 2] = 1 + ((i + 1) % CONE_SEGMENTS);
  }
  return idx;
}

function compile(gl: WebGL2RenderingContext, type: number, source: string): WebGLShader | null {
  const shader = gl.createShader(type);
  if (!shader) return null;
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    gl.deleteShader(shader);
    return null;
  }
  return shader;
}

function linkProgram(gl: WebGL2RenderingContext, fragmentSource: string): WebGLProgram | null {
  const vs = compile(gl, gl.VERTEX_SHADER, VERTEX_SOURCE);
  const fs = compile(gl, gl.FRAGMENT_SHADER, fragmentSource);
  const program = vs && fs ? gl.createProgram() : null;
  if (program && vs && fs) {
    gl.attachShader(program, vs);
    gl.attachShader(program, fs);
    gl.linkProgram(program);
  }
  if (vs) gl.deleteShader(vs);
  if (fs) gl.deleteShader(fs);
  if (program && !gl.getProgramParameter(program, gl.LINK_STATUS)) {
    gl.deleteProgram(program);
    return null;
  }
  return program;
}

/** Everything that lives and dies with one GL context's object space. */
interface GlObjects {
  program: WebGLProgram;
  vao: WebGLVertexArrayObject;
  cone: WebGLBuffer;
  indices: WebGLBuffer;
  seeds: WebGLBuffer;
  colors: WebGLBuffer;
  uSpace: WebGLUniformLocation | null;
  uSide: WebGLUniformLocation | null;
  uMix: WebGLUniformLocation | null;
}

export function createVoronoiRenderer(canvas: HTMLCanvasElement, options: RendererOptions): VoronoiRenderer | null {
  const gl = canvas.getContext('webgl2', {
    alpha: options.transparent,
    antialias: false,
    depth: true,
    stencil: false,
    premultipliedAlpha: true,
    preserveDrawingBuffer: false,
  });
  if (!gl) return null;

  const coneVertices = buildConeVertices();
  const coneIndices = buildConeIndices();

  let objects: GlObjects | null = null;
  let texture: WebGLTexture | null = null;
  let hasTexture = false;
  let lost = false;
  let disposed = false;
  let backing = 0;

  // The last setCells arguments: the only thing a restored context is rebuilt from.
  let side = 0;
  let space = 0;
  let cellColors: Uint8Array | null = null;
  let cellCount = 0;

  // Uniform values already on the GPU, so an unchanged one costs no call.
  let sentMix = Number.NaN;

  function applyState(): void {
    gl!.enable(gl!.DEPTH_TEST);
    gl!.depthFunc(gl!.LESS);
    gl!.clearDepth(1);
    gl!.clearColor(0, 0, 0, options.transparent ? 0 : 1);
    gl!.disable(gl!.BLEND);
    gl!.disable(gl!.CULL_FACE);
    if (backing > 0) gl!.viewport(0, 0, backing, backing);
  }

  function build(): GlObjects | null {
    const program = linkProgram(gl!, options.textured ? FRAGMENT_TEXTURED : FRAGMENT_PLAIN);
    const vao = gl!.createVertexArray();
    const cone = gl!.createBuffer();
    const indices = gl!.createBuffer();
    const seeds = gl!.createBuffer();
    const colors = gl!.createBuffer();
    if (!program || !vao || !cone || !indices || !seeds || !colors) {
      if (program) gl!.deleteProgram(program);
      if (vao) gl!.deleteVertexArray(vao);
      for (const b of [cone, indices, seeds, colors]) if (b) gl!.deleteBuffer(b);
      return null;
    }

    gl!.useProgram(program);
    gl!.bindVertexArray(vao);

    gl!.bindBuffer(gl!.ARRAY_BUFFER, cone);
    gl!.bufferData(gl!.ARRAY_BUFFER, coneVertices, gl!.STATIC_DRAW);
    gl!.enableVertexAttribArray(0);
    gl!.vertexAttribPointer(0, 3, gl!.FLOAT, false, 0, 0);

    gl!.bindBuffer(gl!.ELEMENT_ARRAY_BUFFER, indices);
    gl!.bufferData(gl!.ELEMENT_ARRAY_BUFFER, coneIndices, gl!.STATIC_DRAW);

    gl!.bindBuffer(gl!.ARRAY_BUFFER, seeds);
    gl!.enableVertexAttribArray(1);
    gl!.vertexAttribPointer(1, 2, gl!.FLOAT, false, 0, 0);
    gl!.vertexAttribDivisor(1, 1);

    gl!.bindBuffer(gl!.ARRAY_BUFFER, colors);
    gl!.enableVertexAttribArray(2);
    gl!.vertexAttribPointer(2, 4, gl!.UNSIGNED_BYTE, true, 0, 0);
    gl!.vertexAttribDivisor(2, 1);

    // The seed buffer stays bound to ARRAY_BUFFER so `draw` uploads positions without a rebind; color uploads go
    // through COPY_WRITE_BUFFER and leave that binding alone.
    gl!.bindBuffer(gl!.ARRAY_BUFFER, seeds);

    const uSpace = gl!.getUniformLocation(program, 'uSpace');
    gl!.uniform1f(gl!.getUniformLocation(program, 'uRadius'), CONE_RADIUS_CELLS);
    if (options.textured) {
      gl!.uniform1i(gl!.getUniformLocation(program, 'uTex'), 0);
    }
    sentMix = Number.NaN;
    return {
      program,
      vao,
      cone,
      indices,
      seeds,
      colors,
      uSpace,
      uSide: gl!.getUniformLocation(program, 'uSide'),
      uMix: gl!.getUniformLocation(program, 'uMix'),
    };
  }

  function destroyObjects(): void {
    if (!objects) return;
    gl!.deleteProgram(objects.program);
    gl!.deleteVertexArray(objects.vao);
    gl!.deleteBuffer(objects.cone);
    gl!.deleteBuffer(objects.indices);
    gl!.deleteBuffer(objects.seeds);
    gl!.deleteBuffer(objects.colors);
    objects = null;
  }

  function allocateCells(): void {
    if (!objects || !cellColors) return;
    gl!.uniform1f(objects.uSpace, space);
    gl!.uniform1i(objects.uSide, side);
    gl!.bindBuffer(gl!.ARRAY_BUFFER, objects.seeds);
    gl!.bufferData(gl!.ARRAY_BUFFER, cellCount * 8, gl!.DYNAMIC_DRAW);
    gl!.bindBuffer(gl!.COPY_WRITE_BUFFER, objects.colors);
    gl!.bufferData(gl!.COPY_WRITE_BUFFER, cellColors, gl!.DYNAMIC_DRAW);
  }

  function onLost(event: Event): void {
    // Without this the browser never fires webglcontextrestored.
    event.preventDefault();
    lost = true;
  }

  function onRestored(): void {
    if (disposed) return;
    // Every object of the old context is gone, the texture included.
    texture = null;
    hasTexture = false;
    objects = build();
    if (!objects) return;
    applyState();
    allocateCells();
    lost = false;
  }

  objects = build();
  if (!objects) return null;
  applyState();
  canvas.addEventListener('webglcontextlost', onLost);
  canvas.addEventListener('webglcontextrestored', onRestored);

  return {
    setCells(nextSide, nextSpace, colors) {
      if (disposed) return;
      side = nextSide;
      space = nextSpace;
      cellColors = colors;
      cellCount = nextSide * nextSide;
      if (lost) return;
      allocateCells();
    },

    setColors(colors) {
      if (disposed || !cellColors) return;
      cellColors = colors;
      if (lost || !objects) return;
      gl.bindBuffer(gl.COPY_WRITE_BUFFER, objects.colors);
      gl.bufferSubData(gl.COPY_WRITE_BUFFER, 0, colors);
    },

    setTexture(source) {
      if (disposed || lost || !options.textured) return;
      if (!texture) {
        texture = gl.createTexture();
        if (!texture) return;
      }
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      hasTexture = true;
    },

    resize(backingSide) {
      if (disposed) return;
      backing = Math.max(1, Math.floor(backingSide));
      if (canvas.width !== backing) canvas.width = backing;
      if (canvas.height !== backing) canvas.height = backing;
      if (!lost) gl.viewport(0, 0, backing, backing);
    },

    draw(positions, mix = 0) {
      if (lost || disposed || !objects || cellCount === 0) return;
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, positions, 0, cellCount * 2);
      if (options.textured) {
        // Without a texture (never set, or lost with the context) the cells show their colors.
        const m = hasTexture ? mix : 1;
        if (m !== sentMix) {
          gl.uniform1f(objects.uMix, m);
          sentMix = m;
        }
      }
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.drawElementsInstanced(gl.TRIANGLES, CONE_INDEX_COUNT, gl.UNSIGNED_BYTE, 0, cellCount);
    },

    dispose() {
      if (disposed) return;
      disposed = true;
      canvas.removeEventListener('webglcontextlost', onLost);
      canvas.removeEventListener('webglcontextrestored', onRestored);
      if (!lost) {
        destroyObjects();
        if (texture) gl.deleteTexture(texture);
      }
      texture = null;
      objects = null;
      cellColors = null;
      gl.getExtension('WEBGL_lose_context')?.loseContext();
    },
  };
}

/** Every cell at its home position: cell center `((x + 0.5) * space / side, (y + 0.5) * space / side)`. */
export function gridPositions(side: number, space: number): Float32Array {
  const out = new Float32Array(side * side * 2);
  const step = space / side;
  for (let y = 0; y < side; y++) {
    for (let x = 0; x < side; x++) {
      const i = (y * side + x) * 2;
      out[i] = (x + 0.5) * step;
      out[i + 1] = (y + 0.5) * step;
    }
  }
  return out;
}

let webgl2Memo: boolean | null = null;

export function webgl2Available(): boolean {
  if (webgl2Memo !== null) return webgl2Memo;
  if (typeof document === 'undefined') return false;
  const probe = document.createElement('canvas');
  probe.width = 1;
  probe.height = 1;
  const gl = probe.getContext('webgl2');
  webgl2Memo = gl !== null;
  gl?.getExtension('WEBGL_lose_context')?.loseContext();
  return webgl2Memo;
}
