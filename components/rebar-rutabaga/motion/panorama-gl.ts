/**
 * The hall panorama's renderer, shared by the page (Panorama.tsx, the fallback where a worker cannot draw) and the worker
 * that draws it off the main thread (panorama.worker.ts): the shaders, the view constants, the program and the messages.
 */
export const TEX_4K = '/images/rebar-rutabaga/hall-4096.webp';
export const TEX_2K = '/images/rebar-rutabaga/hall-2048.webp';

/** Base exposure of the hall: the nine per cent of the copy, lifted by the grade baked into the texture. */
export const EXPOSURE = 0.62;
/** How long a burst of movement lasts before the loop rests, in ms. */
export const ACTIVE_MS = 20_000;
export const DRIFT_RAD_PER_S = (0.6 * Math.PI) / 180;
export const PITCH_LIMIT = (35 * Math.PI) / 180;
export const FOV = (78 * Math.PI) / 180;
/** Start looking toward the crane. */
export const START_YAW = -0.4;
export const START_PITCH = 0.26;
/** Where the candle sits before any input, in clip space. */
export const CANDLE_REST: [number, number] = [0.34, -0.08];

export const VERT = `#version 300 es
void main(){ vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2); gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0); }`;

export const FRAG = `#version 300 es
precision highp float;
uniform sampler2D uTex;
uniform vec2 uRes;
uniform vec2 uCandle;
uniform float uYaw, uPitch, uFov, uTime, uExposure;
out vec4 o;
float hash(vec2 p){ return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
float noise(float x){ float i = floor(x); float f = fract(x); return mix(hash(vec2(i, 1.0)), hash(vec2(i + 1.0, 1.0)), f * f * (3.0 - 2.0 * f)); }
vec3 rayAt(vec2 ndc){
  float t = tan(uFov * 0.5);
  vec3 d = normalize(vec3(ndc.x * t * uRes.x / uRes.y, ndc.y * t, -1.0));
  float cp = cos(uPitch), sp = sin(uPitch);
  d = vec3(d.x, d.y * cp - d.z * sp, d.y * sp + d.z * cp);
  float cy = cos(uYaw), sy = sin(uYaw);
  return vec3(d.x * cy + d.z * sy, d.y, -d.x * sy + d.z * cy);
}
void main(){
  vec2 ndc = gl_FragCoord.xy / uRes * 2.0 - 1.0;
  vec3 ray = rayAt(ndc);
  vec2 uv = vec2(atan(ray.x, -ray.z) / 6.2831853 + 0.5, 0.5 - asin(clamp(ray.y, -1.0, 1.0)) / 3.14159265);
  vec3 tex = texture(uTex, uv).rgb;
  float flick = 1.0 + 0.04 * (noise(uTime * 8.0) - 0.5) * 2.0;
  // a portrait frame sees a narrow slice of the hall, so the same pool would fill it: tighten it by 1/aspect so the candle stays a point of light
  float tight = 18.0 * max(1.0, 2.2 * uRes.y / uRes.x);
  float pool = pow(max(dot(ray, rayAt(uCandle)), 0.0), tight) * 0.9 * flick;
  vec3 light = vec3(uExposure) + pool * vec3(1.0, 0.66, 0.35) * 1.5;
  vec3 col = tex * light;
  col = col / (1.0 + col * 0.35);
  vec2 v = ndc * vec2(0.8, 1.0);
  col *= 1.0 - 0.38 * dot(v, v);
  col += (hash(gl_FragCoord.xy + fract(uTime) * 91.0) - 0.5) * 0.03;
  o = vec4(col, 1.0);
}`;

export function compile(gl: WebGL2RenderingContext, type: number, src: string) {
  const s = gl.createShader(type)!;
  gl.shaderSource(s, src);
  gl.compileShader(s);
  if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s) ?? 'shader');
  return s;
}

/** The program and its uniforms, on a context that has the hall's texture bound. */
export interface Hall {
  draw(w: number, h: number, yaw: number, pitch: number, candle: readonly [number, number], seconds: number): void;
  tex: WebGLTexture;
}

export function makeHall(gl: WebGL2RenderingContext): Hall | null {
  let program: WebGLProgram;
  try {
    program = gl.createProgram()!;
    gl.attachShader(program, compile(gl, gl.VERTEX_SHADER, VERT));
    gl.attachShader(program, compile(gl, gl.FRAGMENT_SHADER, FRAG));
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
  } catch {
    return null;
  }
  gl.useProgram(program);
  const u = (n: string) => gl.getUniformLocation(program, n);
  const uRes = u('uRes'),
    uCandle = u('uCandle'),
    uYaw = u('uYaw'),
    uPitch = u('uPitch'),
    uFov = u('uFov'),
    uTime = u('uTime'),
    uExp = u('uExposure');
  gl.bindVertexArray(gl.createVertexArray());
  const tex = gl.createTexture()!;
  gl.bindTexture(gl.TEXTURE_2D, tex);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  return {
    tex,
    draw(w, h, yaw, pitch, candle, seconds) {
      gl.viewport(0, 0, w, h);
      gl.uniform2f(uRes, w, h);
      gl.uniform2f(uCandle, candle[0], candle[1]);
      gl.uniform1f(uYaw, yaw);
      gl.uniform1f(uPitch, pitch);
      gl.uniform1f(uFov, FOV);
      gl.uniform1f(uTime, seconds);
      gl.uniform1f(uExp, EXPOSURE);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
  };
}

/** Messages to the panorama worker. Look changes are deltas, so the drift the worker adds is never lost. */
export type ToHall =
  | { type: 'init'; canvas: OffscreenCanvas; src: string; w: number; h: number }
  | { type: 'size'; w: number; h: number }
  | { type: 'look'; dyaw: number; dpitch: number; candle?: [number, number]; touched?: boolean; reset?: boolean }
  | { type: 'wake' }
  | { type: 'run'; on: boolean };
export type FromHall = { type: 'ready' } | { type: 'lost' } | { type: 'failed' };
