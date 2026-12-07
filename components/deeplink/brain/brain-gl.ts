/**
 * The engraved brain, drawn with plain WebGL 1 (no three.js): 40,000 stipple points with their surface normals,
 * shaded like a copperplate engraving (dense, bright dots where the light falls; sparse, dim ones on the far side),
 * with the plate's region picked out in carmine and gilt.
 *
 * There is no frame loop. `draw()` paints one frame and is called by whoever owns the scroll (the tour's
 * ScrollTrigger) and on resize, so a brain nobody is scrolling past costs nothing. Loaded with a dynamic `import()`
 * when the tour nears the viewport.
 */
import { viewProjection } from './brain-math';
import type { CameraPose } from './brain-math';

const VERT = `
attribute vec3 a_pos;
attribute vec3 a_nrm;
attribute float a_region;
uniform mat4 u_vp;
uniform vec3 u_eye;
uniform float u_from;
uniform float u_to;
uniform float u_mix;
uniform float u_size;
uniform float u_xray;
varying vec4 v_color;
void main() {
  vec4 clip = u_vp * vec4(a_pos, 1.0);
  gl_Position = clip;
  vec3 n = normalize(a_nrm);
  vec3 toEye = normalize(u_eye - a_pos);
  float facing = dot(n, toEye);
  vec3 light = normalize(vec3(-0.5, 0.8, 0.4) + toEye * 0.6);
  float lit = clamp(dot(n, light), 0.0, 1.0);
  float w = (abs(a_region - u_from) < 0.5 ? 1.0 - u_mix : 0.0) + (abs(a_region - u_to) < 0.5 ? u_mix : 0.0);
  vec3 vellum = vec3(0.93, 0.86, 0.68);
  vec3 shadow = vec3(0.29, 0.36, 0.62);
  vec3 base = mix(shadow, vellum, 0.25 + 0.75 * lit);
  vec3 carmine = vec3(0.92, 0.33, 0.38);
  vec3 gilt = vec3(0.98, 0.84, 0.48);
  vec3 hi = mix(carmine, gilt, 0.35 + 0.4 * lit);
  float front = smoothstep(-0.15, 0.25, facing);
  float alpha = mix(0.14, 0.78, front) * mix(1.0, 0.35, u_xray * (1.0 - w));
  alpha = mix(alpha, 0.95, w * mix(0.85, 1.0, front));
  v_color = vec4(mix(base, hi, w), alpha);
  gl_PointSize = u_size * (0.75 + 0.5 * lit + 0.7 * w) / clip.w * 3.0;
}`;

const FRAG = `
precision mediump float;
varying vec4 v_color;
void main() {
  vec2 d = gl_PointCoord - 0.5;
  float r = dot(d, d);
  if (r > 0.25) discard;
  float edge = smoothstep(0.25, 0.12, r);
  gl_FragColor = vec4(v_color.rgb * v_color.a * edge, v_color.a * edge);
}`;

export interface BrainRenderer {
  draw(pose: CameraPose, from: number, to: number, mix: number, xray: number): void;
  resize(width: number, height: number, pixelRatio: number): void;
  dispose(): void;
}

function compile(gl: WebGLRenderingContext, type: number, src: string): WebGLShader {
  const s = gl.createShader(type)!;
  gl.shaderSource(s, src);
  gl.compileShader(s);
  if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s) ?? 'shader');
  return s;
}

/** Parse the stipple file into interleaved floats [x, y, z, nx, ny, nz, region] per point. */
export function parseStipple(buf: ArrayBuffer): { data: Float32Array; count: number } {
  const view = new DataView(buf);
  const count = view.getUint32(0, true);
  if (buf.byteLength < 4 + count * 10) throw new Error('brain-stipple: truncated');
  const normals = 4 + count * 6;
  const regions = 4 + count * 9;
  const data = new Float32Array(count * 7);
  for (let i = 0; i < count; i++) {
    for (let k = 0; k < 3; k++) {
      data[i * 7 + k] = view.getInt16(4 + i * 6 + k * 2, true) / 32767;
      data[i * 7 + 3 + k] = view.getInt8(normals + i * 3 + k) / 127;
    }
    data[i * 7 + 6] = view.getUint8(regions + i);
  }
  return { data, count };
}

export function createBrainRenderer(canvas: HTMLCanvasElement, stipple: ArrayBuffer): BrainRenderer {
  const gl = canvas.getContext('webgl', { alpha: true, premultipliedAlpha: true, antialias: false, depth: false });
  if (!gl) throw new Error('webgl unavailable');
  const { data, count } = parseStipple(stipple);
  const prog = gl.createProgram()!;
  const vs = compile(gl, gl.VERTEX_SHADER, VERT);
  const fs = compile(gl, gl.FRAGMENT_SHADER, FRAG);
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(prog) ?? 'link');
  gl.useProgram(prog);
  const buffer = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
  gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
  const stride = 7 * 4;
  const attr = (name: string, size: number, offset: number) => {
    const loc = gl.getAttribLocation(prog, name);
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, size, gl.FLOAT, false, stride, offset);
  };
  attr('a_pos', 3, 0);
  attr('a_nrm', 3, 12);
  attr('a_region', 1, 24);
  const u = (name: string) => gl.getUniformLocation(prog, name);
  const uVp = u('u_vp');
  const uEye = u('u_eye');
  const uFrom = u('u_from');
  const uTo = u('u_to');
  const uMix = u('u_mix');
  const uSize = u('u_size');
  const uXray = u('u_xray');
  gl.disable(gl.DEPTH_TEST);
  gl.enable(gl.BLEND);
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  let aspect = 1;

  return {
    resize(width, height, pixelRatio) {
      canvas.width = Math.max(1, Math.round(width * pixelRatio));
      canvas.height = Math.max(1, Math.round(height * pixelRatio));
      aspect = width / Math.max(1, height);
      gl.viewport(0, 0, canvas.width, canvas.height);
    },
    draw(pose, from, to, mix, xray) {
      const s = Math.sin(pose.polar);
      gl.uniformMatrix4fv(uVp, false, viewProjection(pose, aspect));
      gl.uniform3f(uEye, pose.distance * s * Math.sin(pose.azimuth), pose.distance * Math.cos(pose.polar), pose.distance * s * Math.cos(pose.azimuth));
      gl.uniform1f(uFrom, from);
      gl.uniform1f(uTo, to);
      gl.uniform1f(uMix, mix);
      gl.uniform1f(uXray, xray);
      // Dot size follows the canvas's device-pixel height, so the stipple reads the same at every size.
      gl.uniform1f(uSize, Math.max(1.2, Math.min(canvas.height / 300, 4)));
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.drawArrays(gl.POINTS, 0, count);
    },
    dispose() {
      gl.deleteBuffer(buffer);
      gl.deleteProgram(prog);
      gl.deleteShader(vs);
      gl.deleteShader(fs);
      gl.getExtension('WEBGL_lose_context')?.loseContext();
    },
  };
}
