import { POINTS } from './water';

/** The most drops drawn at once: every place, the moon, and the ember with its tail. */
export const DROPS = 28;

/*
 * One picture: the planet, the drops on it and the moon are one body of dark water. Its outline is the distance to each
 * of them blended by a smooth minimum (an idea from Yichen Xie's portfolio and Jamie Wong's metaballs essay; the code is
 * our own), its thickness a quarter circle over the outer 46px, and its light a small studio reflected by that shape.
 * Under the skin are the globe's halftone dots.
 *
 * Positions are CSS px from the window's top left, y down. The last two drops are the ember; the one before is the moon.
 */
export const VERTEX = `#version 300 es
in vec2 a;
void main() { gl_Position = vec4(a, 0., 1.); }`;

export const FRAGMENT = `#version 300 es
precision highp float;
out vec4 o;
uniform vec4 uView;            // the canvas: left, top, height, px per CSS px
uniform vec2 uWindow;
uniform vec3 uPlanet;          // centre, radius
uniform vec3 uDrop[${DROPS}];
uniform int uCount;
uniform vec3 uMoon;
uniform vec3 uEmber[2];
uniform float uSkin[${POINTS}];
uniform float uJoin;           // how far apart two drops still hold together
uniform float uTime, uTurn, uNight, uSide;
uniform float uRoll;           // how far the moon has rolled with the page, radians
uniform vec3 uInk, uSignal;

const float BEVEL = 46.;

float skin(vec2 p) {
  float s = clamp(p.y / uWindow.y, 0., .9999) * ${POINTS - 1}.;
  int i = int(s);
  return mix(uSkin[i], uSkin[i + 1], smoothstep(0., 1., fract(s)));
}
float join(float a, float b, float k) {
  float h = max(k - abs(a - b), 0.) / k;
  return min(a, b) - h * h * h * k / 6.;
}
float hash(vec2 p) { return fract(sin(dot(p, vec2(41.3, 289.1))) * 43758.5453); }
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3. - 2. * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
float land(vec2 p) { return .6 * noise(p) + .3 * noise(p * 2.1 + 3.) + .15 * noise(p * 4.3 + 9.); }
// A dark studio: a soft window high on the start side, a long light over the horizon, a warm floor.
vec3 studio(vec3 r) {
  vec3 c = mix(vec3(.02, .02, .03), vec3(.16, .17, .2), smoothstep(.2, 1., r.y * .5 + .5));
  c += vec3(1., .98, .95) * smoothstep(.93, .985, dot(r, normalize(vec3(.55, .62, .55)))) * 1.5;
  c += vec3(.8, .86, 1.) * smoothstep(.12, 0., abs(r.y - .28 - .1 * r.x)) * smoothstep(-.1, .6, r.x) * .55;
  c += uSignal * smoothstep(-.25, -1., r.y) * .5;
  return c;
}
void main() {
  vec2 p = vec2(gl_FragCoord.x, uView.z * uView.w - gl_FragCoord.y) / uView.w + uView.xy;

  float dPlanet = uPlanet.z > .5 ? length(p - uPlanet.xy) - uPlanet.z - skin(p) : 1e3;
  float d = dPlanet;
  for (int i = 0; i < uCount; i++) {
    float q = length(p - uDrop[i].xy) - uDrop[i].z;
    if (uDrop[i].z > .5) d = join(d, q, uJoin);
  }
  float dMoon = uMoon.z > .5 ? length(p - uMoon.xy) - uMoon.z : 1e3;
  d = join(d, dMoon, 34.);
  float hot = 1e3;
  for (int i = 0; i < 2; i++) if (uEmber[i].z > .5) hot = join(hot, length(p - uEmber[i].xy) - uEmber[i].z, 30.);
  d = join(d, hot, uJoin);

  float ember = smoothstep(16., -10., hot - max(d, -14.) * .35);
  float cover = smoothstep(.6, -.6, d);
  // What it throws on the page: a shade in Day, the ember's own light in both.
  float halo = exp(-max(d, 0.) / 18.) * mix(mix(.1, 0., uNight), .34, ember);
  // It is gone before the canvas ends: the phone's moon, centred in the window, has an edge on every side.
  float x = p.x - uView.x;
  float brink = min(p.y - uView.y, uView.y + uView.z - p.y);
  if (uPlanet.z < .5) brink = min(brink, min(x, uWindow.x - 2. * uView.x - x));
  halo *= smoothstep(0., 28., brink);
  vec3 haloInk = mix(uInk, uSignal, clamp(ember * 1.4, 0., 1.));
  vec2 slope = vec2(dFdx(d), -dFdy(d)) * uView.w;
  if (cover <= 0.) { o = vec4(haloInk * halo, halo); return; }

  float t = clamp(-d / BEVEL, 0., 1.);
  float rise = (1. - t) / max(sqrt(1. - (1. - t) * (1. - t)), .04);
  vec3 n = normalize(vec3(slope.x * rise * uSide, -slope.y * rise, 1.));
  float edge = 1. - n.z;

  // The dots of whichever ball this is.
  bool moon = dMoon < dPlanet;
  vec3 ball = moon ? uMoon : uPlanet;
  bool rolls = !moon && uPlanet.z > 400.;
  vec2 q = (p - ball.xy) / max(ball.z, 1.);
  float far = min(length(q), .9999);
  vec3 s = vec3(q.x, -q.y, sqrt(1. - far * far));
  // The page rolls the moon under it, as a hand on top of a ball does.
  float up = moon ? uRoll : 0., cu = cos(up), su = sin(up);
  s = vec3(s.x, cu * s.y - su * s.z, su * s.y + cu * s.z);
  float turn = moon ? uTurn * 3. + .6 : uTurn, c0 = cos(turn), s0 = sin(turn);
  vec3 g = rolls ? vec3(s.x, c0 * s.y - s0 * s.z, s0 * s.y + c0 * s.z) : vec3(c0 * s.x + s0 * s.z, s.y, c0 * s.z - s0 * s.x);
  float lon = rolls ? atan(g.y, g.z) : atan(g.x, g.z), lat = asin(clamp(rolls ? g.x : g.y, -1., 1.));
  float rows = ball.z / (moon ? 4.6 : 9.);
  vec2 uv = vec2(lon * rows * cos(floor(lat * rows) / rows), lat * rows) + n.xy * 1.1 * edge;
  vec2 id = floor(uv);
  float ground = land(id / rows * (moon ? 1.9 : 3.2) + vec2(0., uTime * .03));
  float current = land(id / rows * 7. + ground * 2. + uTime * .08);
  float size = mix(.05, .4, smoothstep(.42, .78, ground * .75 + current * .4));
  float soft = rows / max(ball.z, 1.) * .9;
  float dot = smoothstep(size + soft, size - soft, length(fract(uv) - .5));
  dot *= smoothstep(6., -14., min(dPlanet, dMoon)) * smoothstep(0., .6, t) * (1. - ember);
  vec3 dots = mix(vec3(.72, .66, .95), mix(vec3(1.), uSignal, .45), smoothstep(.45, .75, current));

  vec3 body = mix(uInk, dots * .62, dot * .62);
  if (moon) {
    float here = length(p - uMoon.xy - vec2(-.34 * uSide, -.36) * uMoon.z) - uMoon.z * .085;
    body = mix(body, uSignal * 1.15, smoothstep(.6, -.6, here));
  }
  body = mix(body, uSignal * mix(.82, 1.12, t), ember);

  vec3 c = body + studio(reflect(vec3(0., 0., -1.), n)) * mix(.1, .95, pow(clamp(edge, 0., 1.), 1.6)) * mix(1., .55, ember);
  // A thin film's colours, only where the skin turns away.
  vec3 film = .5 + .5 * cos(6.2831 * (edge * 1.25 + p.y * .0016 + uTime * .03 + vec3(0., .33, .62)));
  c += film * edge * edge * .34 * (1. - ember * .7);
  c += vec3(.32, .33, .38) * uNight * edge * edge * edge * (1. - ember);
  c = min(c, vec3(1.));
  o = vec4(c * cover + haloInk * halo * (1. - cover), cover + halo * (1. - cover));
}`;
