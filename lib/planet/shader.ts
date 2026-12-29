import { POINTS } from './water';

/** The most drops drawn at once: every place, the moon, and the ember with its tail. */
export const DROPS = 28;

/** The most steps a ray takes inside the glass. A machine that falls behind takes fewer (planet.ts). */
export const STEPS = 26;

/** The most places the open planet holds by a thread. Past the twelfth two of them share a colour. */
export const ARMS = 18;

/** How far from a shape its light still falls on the page, px: past it nothing is drawn (`cells` in painter.ts). */
export const REACH = 68;

/**
 * The twelve threads' places on the sphere below them: the corners of an icosahedron, in the order the site's places take
 * them. The shader finds the nearest by folding, so it knows them by their signs and not by this list.
 */
const [A, B] = [0.5257311, 0.8506508];
export const THREADS: readonly (readonly [number, number, number])[] = [
  [0, A, B],
  [B, 0, A],
  [A, B, 0],
  [0, -A, B],
  [B, 0, -A],
  [-A, B, 0],
  [0, A, -B],
  [-B, 0, A],
  [A, -B, 0],
  [0, -A, -B],
  [-B, 0, -A],
  [-A, -B, 0],
];

/*
 * ONE PICTURE: a ball of smoked glass with a sphere of four dimensions turning in it, and drops of the same glass.
 *
 * OUTLINE (`main`). The planet, the moon, every drop and the ember are one liquid: the distance to each of them with its
 * slope, blended by a smooth minimum (`join`). The slopes are worked out, not read from neighbouring pixels, so a drop of
 * ten pixels is as round as the planet. `deep` is how thick the glass is there. Positions are CSS px from the window's top
 * left, y down.
 *
 * GLASS (`ball`, `studio`). A canvas cannot read the page in any browser, and only one of them can bend what is behind an
 * element, so this is not a filter over the page: the glass is worked out, alike everywhere. A ray meets the ball, bends by
 * glass's index, runs the chord inside and leaves. What it brings back is the page's own colour (`uGround`), dimmed by the
 * length of glass it came through (Beer and Lambert's law). The edge turns to a mirror as Schlick's formula says and shows a
 * small studio: a window over the start side, a lamp behind, the page below. The light a ball gathers falls on the page on
 * the far side of it (`caustic`). A drop too small for a window has a glint at its shoulder.
 *
 * THE HYPERSPHERE (`threads`). All of 3-space is one sphere of four dimensions seen from its pole (stereographic
 * projection). Hopf's map sends each point of that sphere to a point on an ordinary one, and everything sent to the same
 * point is a circle: so twelve points give twelve circles, every two of them linked. `threads` runs both maps from a point in
 * the ball. The projection keeps angles and Hopf's map doubles them, so how far the nearest thread is comes out exactly and a
 * ray gets to it in a few long steps. `h` is where Hopf's map sends the point; its colour comes from there (`dye`: four
 * stained glasses at the corners of a tetrahedron). Turning the sphere in its fourth dimension (`uHyper`, in two planes at
 * once) carries threads out through the skin and back in on the other side: a turn no ball of glass can make.
 *
 * THE LIMB. At the window's edge the planet is so large that a ray along its skin seldom meets a thread. There (`limb`) the
 * ray crosses the tori the threads lie on, one inside the other, in three layers and with no search.
 *
 * THE TENDRILS (`ARM_VERTEX`, `ARM_FRAGMENT`). While the planet is out each thread reaches through the skin to its own place:
 * a ribbon along a curve of three points, whose middle one is on a spring (planet.ts), shaded as the round thread it is.
 * They are drawn twice, under the glass and over it: over it only what is inside a ball, fainter at the skin (the glass
 * is a mirror there) and gone toward the middle, so a thread is seen to come out of the ball and into the drop. The same
 * program lays the night behind it all (`uPass` 0), darkest where the names are.
 *
 * Uniforms: `uView` is the canvas (left, top, height, px per CSS px); `uJoin` how far apart two drops still hold together;
 * `uTurn` and `uHyper` cosines and sines; `uHere` the lit thread, a little short while its light comes and goes; `uCalm` 1
 * where words are read off the planet. The comments are here and not in the source, which goes to every visitor as it is.
 */
export const VERTEX = `#version 300 es
in vec2 a;
void main() { gl_Position = vec4(a, 0., 1.); }`;

export const FRAGMENT = `#version 300 es
precision highp float;
out vec4 o;
uniform vec4 uView;
uniform vec2 uWindow;
uniform vec3 uPlanet;
uniform vec3 uDrop[${DROPS}];
uniform int uCount;
uniform vec3 uMoon;
uniform vec3 uEmber[2];
uniform float uSkin[${POINTS}];
uniform float uJoin;
uniform float uTime, uNight, uSide;
uniform vec4 uTurn;
uniform vec4 uHyper;
uniform vec3 uHere;
uniform float uSteps;
uniform float uCalm;
uniform vec3 uInk, uSignal, uGround;

const float WIDE = 1.75;
const vec3 LIGHT = vec3(-.46, .62, .63);

float skin(vec2 p) {
  float s = clamp(p.y / uWindow.y, 0., .9999) * ${POINTS - 1}.;
  int i = int(s);
  return mix(uSkin[i], uSkin[i + 1], smoothstep(0., 1., fract(s)));
}
float join(float a, float b, float k) {
  float h = max(k - abs(a - b), 0.) / k;
  return min(a, b) - h * h * h * k / 6.;
}
vec3 join(vec3 a, vec3 b, float k) {
  if (b.x < a.x) { vec3 c = a; a = b; b = c; }
  float h = max(k - b.x + a.x, 0.) / k;
  return vec3(a.x - h * h * h * k / 6., mix(a.yz, b.yz, h * h * .5));
}
vec3 round_(vec2 p, vec3 c) {
  vec2 q = p - c.xy;
  float l = length(q);
  return c.z > .5 ? vec3(l - c.z, q / max(l, .001)) : vec3(1e3, 0., 0.);
}
vec3 studio(vec3 r, float window) {
  vec3 c = mix(vec3(.03, .03, .045), vec3(.2, .22, .27), smoothstep(-.2, 1., r.y));
  vec3 w = vec3(r.x * uSide + .4, r.y - .72, r.z);
  float pane = smoothstep(.22, .17, abs(w.x)) * smoothstep(.19, .14, abs(w.y)) * step(0., r.z);
  c += vec3(1., .985, .95) * pane * (1. - .75 * smoothstep(.028, .012, min(abs(w.x), abs(w.y + .02)))) * 1.9 * window;
  c += vec3(.75, .85, 1.) * smoothstep(.1, 0., abs(r.x * uSide - .74 - .12 * r.y)) * smoothstep(-.75, .1, r.y) * smoothstep(.95, .3, r.y) * .8;
  return mix(c, uGround * mix(1.05, 1.5, uNight), smoothstep(.12, -.55, r.z) * .82);
}
float limb;
float threads(vec3 y, out vec3 h) {
  float s = dot(y, y);
  vec4 q = vec4(2. * y, s - 1.) / (s + 1.);
  q = vec4(uHyper.x * q.x - uHyper.y * q.w, uHyper.z * q.y - uHyper.w * q.z, uHyper.w * q.y + uHyper.z * q.z, uHyper.y * q.x + uHyper.x * q.w);
  h = vec3(2. * (q.x * q.z + q.y * q.w), 2. * (q.y * q.z - q.x * q.w), dot(q.xy, q.xy) - dot(q.zw, q.zw));
  vec3 a = abs(h);
  vec3 m = vec3(dot(a.yz, vec2(${A}, ${B})), dot(a.xz, vec2(${B}, ${A})), dot(a.xy, vec2(${A}, ${B})));
  float near = -join(join(-m.x, -m.y, .14), -m.z, .14);
  float thick = .17 + .05 * sin(dot(y, vec3(2.6, 1.9, -2.3)) + uTime * .9);
  thick *= smoothstep(1., mix(.62, .97, limb), s / (WIDE * WIDE));
  return (sqrt(max(2. - 2. * near, 0.)) - thick) * (1. + s) * .25;
}
vec3 dye(vec3 h) {
  vec4 w = exp(1.5 * vec4(h.x + h.y + h.z, h.x - h.y - h.z, h.y - h.x - h.z, h.z - h.x - h.y));
  return (w.x * vec3(1., .8, .42) + w.y * vec3(.93, .24, .4) + w.z * vec3(.08, .62, .62) + w.w * vec3(.18, .3, .92)) / dot(w, vec4(1.));
}
vec3 ball(vec3 g, vec3 n, float px, float calm) {
  float bend = mix(1. / 1.45, .97, limb);
  vec3 r = refract(vec3(0., 0., -1.), n, bend);
  float chord = -2. * dot(g, r);
  vec3 out1 = g + r * chord;
  vec3 leave = refract(r, -out1, 1. / bend);
  vec3 tint = mix(vec3(.86, .8, .66), vec3(.7, .62, .45), uNight);
  vec3 lit = uGround * (.8 - .5 * leave.y) + vec3(1., .96, .9) * pow(max(dot(normalize(vec3(-LIGHT.x * uSide, -LIGHT.y, .3)), g), 0.), 5.) * mix(.55, .3, uNight);
  vec3 c = lit * exp(-tint * chord) + uInk * .4;

  mat3 turn = mat3(uTurn.x, 0., -uTurn.y, 0., 1., 0., uTurn.y, 0., uTurn.x) * mat3(1., 0., 0., 0., uTurn.z, uTurn.w, 0., -uTurn.w, uTurn.z);
  vec3 from = turn * g * WIDE, way = turn * r, h, hit;
  float far = chord * WIDE, t = .02, near = 9., at = 0.;
  if (limb > .0) {
    float width = clamp(px * 8. / max(g.z, .06), .015, .4), shine = .12 + .5 * pow(max(dot(g, normalize(vec3(LIGHT.x * uSide, LIGHT.yz))), 0.), 3.);
    for (int i = 2; i >= 0; i--) {
      threads(from + way * far * float(i) * .42, h);
      float v = dot(h, vec3(.36, .48, .8)) * 9. + dot(h, vec3(.8, -.6, 0.)) * 2.5;
      float q = 2. * abs(fract(v) - .5);
            vec3 hue = dye(h);
      vec3 rod = hue * (.3 + .7 * q) * (lit * .55 + mix(.4, .5, uNight)) + vec3(1., .98, .94) * pow(q, 16.) * shine;
      c = mix(c, rod, limb * smoothstep(.34, .34 + width + .05, q) * exp(-float(i) * .55));
    }
    if (limb > .99) return c;
  }
  for (int i = 0; i < ${STEPS}; i++) {
    if (float(i) >= uSteps || t > far) break;
    float d = threads(from + way * t, h);
    if (d < near) { near = d; at = t; hit = h; }
    if (d < px * .4) break;
    t += max(d * .86, .006);
  }
  float seen = smoothstep(px * 1.8, 0., near);
  vec3 which = sign(hit);
  vec3 b = abs(hit), m = vec3(dot(b.yz, vec2(${A}, ${B})), dot(b.xz, vec2(${B}, ${A})), dot(b.xy, vec2(${A}, ${B})));
  vec3 own = m.x > max(m.y, m.z) ? vec3(0., ${A}, ${B}) : m.y > m.z ? vec3(${B}, 0., ${A}) : vec3(${A}, ${B}, 0.);
  float here = smoothstep(.97, .995, dot(own * which, uHere));
  vec3 tone = dye(hit);
  tone = mix(tone, uSignal * 1.25, here);
  float depth = exp(-at / WIDE * mix(.95, .7, uNight));
  if (seen > 0.) {
    vec3 y = from + way * at, k;
    float d = threads(y, k);
    vec2 e = vec2(.012, 0.);
    vec3 m1 = normalize(vec3(threads(y + e.xyy, k), threads(y + e.yxy, k), threads(y + e.yyx, k)) - d);
    m1 = m1 * turn;
    float face = max(dot(m1, -r), 0.);
    float light = max(dot(m1, normalize(vec3(LIGHT.x * uSide, LIGHT.yz))), 0.);
    vec3 behind = lit * .62 + mix(.12, .3, uNight);
    vec3 thread = behind * pow(max(tone, .02), vec3(.35 + 1.25 * face)) + tone * (.12 + .4 * light + .35 * here);
    vec3 off = reflect(r, m1);
    float lamp = max(dot(off, normalize(vec3(LIGHT.x * uSide, LIGHT.yz))), 0.);
    thread += vec3(1., .98, .94) * (pow(lamp, 60.) * .9 + pow(lamp, 8.) * .12) + mix(uGround, vec3(.7, .78, 1.), .4) * pow(1. - face, 4.) * .4;
    c = mix(c, thread * depth, seen);
  }
  c += tone * depth * exp(-max(near, 0.) * 9.) * mix(.1, .3, here) * (1. - seen);
  return c * calm;
}
void main() {
  vec2 p = vec2(gl_FragCoord.x, uView.z * uView.w - gl_FragCoord.y) / uView.w + uView.xy;

  vec3 all = round_(p, uPlanet), lune = round_(p, uMoon);
  float swell = 0.;
  if (uPlanet.z > .5) {
    swell = skin(p);
    all.x -= swell;
    all.z -= skin(p + vec2(0., 1.)) - swell;
  }
  float dPlanet = all.x, dMoon = lune.x, dBall = min(dPlanet, dMoon);
  vec2 deep = vec2(46., 1.) * exp(-max(dBall, -30.) * .16);
  for (int i = 0; i < uCount; i++) {
    vec3 q = round_(p, uDrop[i]);
    all = join(all, q, uJoin);
    deep += vec2(uDrop[i].z, 1.) * exp(-max(q.x, -30.) * .16);
  }
  all = join(all, lune, 34.);
  vec3 fire = join(round_(p, uEmber[0]), round_(p, uEmber[1]), 30.);
  all = join(all, fire, uJoin);
  deep += vec2(max(uEmber[0].z, uEmber[1].z), 1.) * exp(-max(fire.x, -30.) * .16);
  float d = all.x, hot = fire.x;
  limb = dPlanet < dMoon ? smoothstep(260., 460., uPlanet.z) : 0.;
  float window = max(smoothstep(30., 60., deep.x / max(deep.y, .001)), smoothstep(0., -4., dBall));

  float ember = smoothstep(16., -10., hot - max(d, -14.) * .35);
  float cover = smoothstep(.6, -.6, d);
  vec2 slope = all.yz;

  bool moon = dMoon < dPlanet;
  vec3 round = moon ? uMoon : uPlanet;
  vec2 away = (p - round.xy) / max(round.z, 1.);
  float under = max(dot(normalize(away + 1e-4), normalize(vec2(-LIGHT.x * uSide, LIGHT.y))), 0.);
  float halo = exp(-max(d, 0.) / 18.) * mix(mix(.16, 0., uNight), .34, ember);
  float caustic = pow(under, 6.) * exp(-max(dBall, 0.) / 11.) * (1. - ember) * mix(.5, .2, uNight);
  float x = p.x - uView.x;
  float brink = min(p.y - uView.y, uView.y + uView.z - p.y);
  if (uPlanet.z < .5) brink = min(brink, min(x, uWindow.x - 2. * uView.x - x));
  brink = smoothstep(0., 28., brink);
  halo *= brink * smoothstep(${REACH}., 40., d);
  caustic *= brink;
  vec3 haloInk = mix(uInk, uSignal, clamp(ember * 1.4, 0., 1.));
  vec4 page = vec4(haloInk * halo * (1. - caustic) + mix(vec3(1., .95, .86), uSignal, .25) * caustic, halo * (1. - caustic) + caustic);
  if (cover <= 0.) { o = page; return; }

  float t = clamp(-d * deep.y / max(deep.x, 1.), 0., 1.);
  float rise = (1. - t) / max(sqrt(1. - (1. - t) * (1. - t)), .04);
  vec3 n = normalize(vec3(slope.x * rise, -slope.y * rise, 1.));
  float edge = 1. - n.z;
  vec3 smoke = mix(vec3(2.6, 2.5, 2.3), vec3(2.2, 2., 1.7), uNight);
  vec3 body = uGround * (.85 + .5 * -n.y) * exp(-smoke * (.35 + 2.4 * t)) + uInk;
  body += mix(vec3(.62, .66, 1.), uGround, .4) * pow(max(dot(n, normalize(vec3(-LIGHT.x * uSide, -LIGHT.y, .5))), 0.), 9.) * .4;
  body = mix(body, uSignal * mix(.8, 1.1, t), ember);

  if (dBall < 0.) {
    vec2 q = away / (moon ? 1. : 1. + swell / uPlanet.z);
    float r2 = min(dot(q, q), .9995);
    vec3 g = vec3(q.x, -q.y, sqrt(1. - r2));
    vec3 ripple = vec3(sin(g.y * 9. + uTime * 1.3) + sin(g.x * 7. - uTime), cos(g.x * 8. + uTime * 1.1) + cos(g.y * 6. - uTime * .8), 0.) * .007;
    float neck = smoothstep(9., 1., dBall - d + 0.) * smoothstep(0., 3., dBall - d);
    vec3 m = normalize(mix(g, n, neck * (1. - g.z) * .6) + ripple);
    float word = uCalm * (moon ? 0. : 1.) * smoothstep(.46, .32, abs(q.y)) * smoothstep(1.02, .86, abs(q.x));
    window *= 1. - word;
    float own = smoothstep(0., -5., dBall) * (1. - ember);
    body = mix(body, ball(g, m, 1.75 / (round.z * uView.w), 1. - .8 * word), own);
    n = normalize(mix(n, m, own));
    edge = 1. - n.z;
  }

  float mirror = .04 + .96 * pow(clamp(edge, 0., 1.), 4.);
  vec3 c = body * (1. - mirror * .8) + studio(reflect(vec3(0., 0., -1.), n), window) * mirror * mix(1., .6, ember);
  vec3 shine = reflect(vec3(0., 0., -1.), n);
  c += max(studio(shine, window) - 1., 0.) * .55 * (1. - .4 * ember);
  c += vec3(1., .98, .94) * pow(max(dot(n, normalize(vec3(-.5 * uSide, .72, .42))), 0.), 40.) * .8 * (1. - window);
  vec3 film = .5 + .5 * cos(6.2831 * (edge * 1.25 + p.y * .0016 + uTime * .03 + vec3(0., .33, .62)));
  c += film * edge * edge * .3 * (1. - ember * .7) * smoothstep(1., .7, edge);
  c += vec3(.4, .42, .5) * uNight * smoothstep(.55, 1., edge) * .4 * (1. - ember);
  c = min(c, vec3(1.));
  o = vec4(c * cover + page.rgb * (1. - cover), cover + page.a * (1. - cover));
}`;

/** The colour of a thread, as `dye` has it. */
export function dye([x, y, z]: readonly [number, number, number]): [number, number, number] {
  const w = [x + y + z, x - y - z, y - x - z, z - x - y].map((n) => Math.exp(1.5 * n)) as [
    number,
    number,
    number,
    number,
  ];
  const all = w[0] + w[1] + w[2] + w[3];
  const mix = (a: number, b: number, c: number, d: number) => (w[0] * a + w[1] * b + w[2] * c + w[3] * d) / all;
  return [mix(1, 0.93, 0.08, 0.18), mix(0.8, 0.24, 0.62, 0.3), mix(0.42, 0.4, 0.62, 0.92)];
}

export const ARM_VERTEX = `#version 300 es
in vec2 a;
uniform vec4 uView;
uniform vec2 uSize;
uniform vec3 uPlanet;
uniform vec4 uFrom[${ARMS}], uTo[${ARMS}];
uniform vec3 uHue[${ARMS}];
uniform float uTime;
uniform int uPass;
out vec2 across;
out vec2 side;
out vec3 hue;
out float along;
flat out vec4 to;
vec2 curve(float t, vec4 f, vec2 e, float k) {
  vec2 p = mix(mix(f.xy, f.zw, t), mix(f.zw, e, t), t), d = e - f.xy;
  float l = max(length(d), 1.);
  float wave = sin(t * 7. - uTime * 1.9 + k * 2.4) + .45 * sin(t * 12. + uTime * 1.3 + k);
  return p + vec2(-d.y, d.x) / l * wave * t * (1. - t) * min(l * .11, 15.);
}
void main() {
  vec2 p = uView.xy + a * uSize;
  if (uPass > 0) {
    float k = float(gl_InstanceID), t = a.x;
    vec4 f = uFrom[gl_InstanceID];
    to = uTo[gl_InstanceID];
    hue = uHue[gl_InstanceID];
    p = curve(t, f, to.xy, k);
    vec2 d = normalize(curve(t + .01, f, to.xy, k) - curve(t - .01, f, to.xy, k) + 1e-5);
    float drop = distance(p, to.xy) - to.z, ball = distance(p, uPlanet.xy) - uPlanet.z;
    float w = to.z * (.12 + .05 * to.w + .36 * exp(-max(drop, 0.) / 7.) + .13 * exp(-abs(ball) / 16.));
    w *= 1. + .14 * sin(t * 16. - uTime * 2.6 + k);
    side = vec2(-d.y, d.x);
    across = vec2(a.y * (w + 1.), w);
    along = t;
    p += side * across.x;
  }
  vec2 c = (p - uView.xy) / uSize;
  gl_Position = vec4(c.x * 2. - 1., 1. - c.y * 2., 0., 1.);
}`;

export const ARM_FRAGMENT = `#version 300 es
precision highp float;
precision highp int;
in vec2 across;
in vec2 side;
in vec3 hue;
in float along;
flat in vec4 to;
out vec4 o;
uniform vec4 uView;
uniform vec3 uPlanet;
uniform vec3 uNightInk, uSignal;
uniform float uTime, uSide, uDusk, uCalm;
uniform int uPass;
void main() {
  vec2 p = vec2(gl_FragCoord.x, uView.z * uView.w - gl_FragCoord.y) / uView.w + uView.xy;
  float ball = distance(p, uPlanet.xy) - uPlanet.z;
  if (uPass == 0) {
    float brink = uView.y > 1. ? smoothstep(0., 56., min(p.y - uView.y, uView.y + uView.z - p.y)) : 1.;
    vec3 c = uNightInk * (1. + 1.6 * exp(-max(ball, 0.) / 90.));
    c += (fract(sin(dot(gl_FragCoord.xy, vec2(12.99, 78.23))) * 43758.5) - .5) / 255.;
    float a = .95 * uDusk * brink;
    o = vec4(c * a, a);
    return;
  }
  float w = max(across.y, .01), drop = distance(p, to.xy) - to.z;
  float a = clamp((w - abs(across.x)) * uView.w + .5, 0., 1.) * smoothstep(2., 10., to.z);
  if (uPass == 2) {
    float k = -ball / max(uPlanet.z, 1.);
    vec2 q = (p - uPlanet.xy) / max(uPlanet.z, 1.);
    float word = uCalm * smoothstep(.46, .32, abs(q.y));
    float inside = smoothstep(0., .1, k) * smoothstep(.62, .26, k) * (1. - .85 * word);
    float y = across.x / max(across.y, .01);
    float plug = step(drop, 1.) * step(0., ball) * smoothstep(-8., 1., drop) * (1. - y * y);
    a *= max(inside, plug * .9);
  }
  if (a < .004) discard;
  float x = clamp(across.x / w, -1., 1.);
  vec3 n = vec3(side.x * x, -side.y * x, sqrt(max(1. - x * x, 0.)));
  vec3 lamp = normalize(vec3(-.46 * uSide, .62, .63));
  float beat = fract(along * 1.2 - uTime * .55);
  vec3 tone = mix(hue, uSignal * 1.15, to.w);
  vec3 c = tone * (.34 + .72 * max(dot(n, lamp), 0.)) * mix(.62, 1.08, n.z);
  float shine = max(dot(reflect(vec3(0., 0., -1.), n), lamp), 0.);
  c += vec3(1., .98, .94) * (pow(shine, 46.) * .85 + pow(shine, 7.) * .1) + vec3(.7, .78, 1.) * pow(1. - n.z, 3.) * .22;
  c += (tone * .5 + .25) * smoothstep(.16, 0., abs(beat - .5)) * to.w;
  o = vec4(min(c, vec3(1.)) * a, a);
}`;
