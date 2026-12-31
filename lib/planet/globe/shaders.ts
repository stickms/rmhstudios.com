/** The two programs that draw the ball (light.ts): the glass with the fire in it, and every line and light of the tree. */
import { MOST, TRUNK, WILD } from './tree';

/** The one that reaches for the hand comes after the places' limbs and the wild ones. */
export const HAND = MOST + WILD;
export const LIMBS = HAND + 1;

/** What both know of the ball. Places are shares of its half width and half height; `uR` turns them into the canvas's px. */
const BALL = `
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform vec4 uO;  // the core: x y, its radius; the time
uniform vec4 uB;  // the ball's middle in the canvas, its half width and half height, px
uniform vec4 uV;  // the canvas: w h; one pixel of it; one px of the screen
uniform vec4 uH;  // the hand: x y, how much of it; how much of the menu's disc
`;

export const LIGHT_V = `${BALL}
attribute vec4 a; // way along (or a corner), side, limb, kind
attribute vec4 b; // strand: phase, freq, amp, wild. twig: from, turn, long, curl. spark: phase, speed
attribute float f;  // how fat
// A bough (6 its thread, 7 its glow, 8 its light): b is where it leaves its limb, where it ends (x y) and which it is.
uniform vec3 uW;  // how far the boughs have grown; the one a hand is on, how much
uniform vec4 uK[${LIMBS}]; // end x y, fork, lean
uniform vec4 uG[${LIMBS}]; // grown, heat, age of its strike, presence
uniform vec3 uC[${LIMBS}];
uniform vec4 uN[${2 * MOST}]; // the names, and the lines of small ones: middle, half width, half height
uniform vec4 uQ;  // thread in px, weave, twigs, whether twigs keep off what is under them
varying vec4 v; varying vec4 vc; varying float vs;
const float TF = ${TRUNK.toFixed(2)};
float hash(float n){ return fract(sin(n * 127.1) * 43758.5453); }
float noise(float x){ float i = floor(x); return mix(hash(i), hash(i + 1.), x - i); }
void limb(vec4 K, float t, out vec2 p, out vec2 T, out float q){
  vec2 O = uO.xy, F = O + vec2(K.w, K.z);
  float far = abs(K.x - F.x) + abs(K.y - F.y);
  if (t < TF) {
    float u = t / TF;
    p = mix(O, F, u); T = vec2(K.w + (K.x - O.x) * .02, K.z); q = abs(K.z) * u;
  } else {
    float u = (t - TF) / (1. - TF), w = 1. - u;
    vec2 A = F + vec2((K.x - F.x) * .1, (K.y - F.y) * .72), B = vec2(mix(K.x, F.x, .55), K.y);
    p = w*w*w*F + 3.*w*w*u*A + 3.*w*u*u*B + u*u*u*K.xy;
    T = w*w*(A - F) + 2.*w*u*(B - A) + u*u*(K.xy - B);
    q = abs(K.z) + far * u;
  }
}
// Light does not leave the glass: it runs along it.
vec2 hold(vec2 p){ return p * min(1., .982 / (length(p) + 1e-4)); }
vec2 off(vec2 T, float an){
  vec2 d = vec2(T.x*cos(an) - T.y*sin(an), T.x*sin(an) + T.y*cos(an));
  return vec2(d.x, mix(d.y, -abs(d.y), uQ.w));
}
vec2 reach(vec2 p, float t){
  vec2 d = uH.xy - p;
  return p + d * uH.z * .5 * exp(-dot(d, d) * 16.) * smoothstep(0., .3, t) * smoothstep(1., .8, t);
}
vec2 strand(vec4 K, float i, float t, out float q){
  vec2 p, T; limb(K, t, p, T, q);
  T = normalize(T + 1e-5);
  float held = smoothstep(0., .1, t) * (1. - smoothstep(.86, 1., t));
  float m = b.z * uQ.y * held * mix(1.25, .62, smoothstep(.1, .7, t));
  float o = m * (sin(q*b.y + b.x + uO.w*.9) + .42*sin(q*b.y*2.3 + b.x*3.1 - uO.w*1.4));
  if (b.w > 0.) o += b.w * uQ.y * held * (noise(q*15. + floor(uO.w*8. + b.x)*7.3 + i*31.) - .5);
  float sway = .024 * uQ.y * smoothstep(TF, .6, t) * (1. - smoothstep(.7, 1., t));
  p += vec2(-T.y, T.x) * o + sway * vec2(sin(q*7. + i*2.4 + uO.w*.5), cos(q*6. + i*1.7 - uO.w*.4));
  return hold(reach(p, t));
}
// A name wins over lightning: what runs behind one is dimmed.
float clear(vec2 p){
  float near = 1.;
  for (int j = 0; j < ${2 * MOST}; j++) {
    vec2 d = max(abs(p - uN[j].xy) - uN[j].zw, 0.) * vec2(1., uB.w / uB.z);
    near = min(near, dot(d, d) * (j < ${MOST} ? 260. : 2600.));
  }
  return mix(.09, 1., near);
}
vec2 bough(vec4 K, float t){
  vec2 p, T; float q; limb(K, b.x, p, T, q);
  vec2 d = b.yz - p, A = vec2(p.x + d.x*.1, b.z + .042), B = vec2(b.y - d.x*.16, b.z + .042);
  float w = 1. - t, held = smoothstep(0., .12, t) * (1. - smoothstep(.8, 1., t));
  vec2 r = w*w*w*p + 3.*w*w*t*A + 3.*w*t*t*B + t*t*t*b.yz;
  float o = .5*sin(t*9. + b.w*2.1 + uO.w*1.1) + .3*sin(t*23. + b.w*5.3 - uO.w*1.7) + .9*(noise(t*13. + b.w*17. + floor(uO.w*5. + b.w)*3.1) - .5);
  return hold(r + vec2(-d.y, d.x) / (length(d) + 1e-4) * o * held * .013);
}
void main(){
  int id = int(a.z + .5);
  vec4 K = uK[id], G = uG[id];
  float i = a.z, kind = a.w, px = uV.z, s1 = uV.w, q, bright = G.w, fat = uQ.x * s1;
  // A strike runs out along the limb and leaves it glowing.
  float age = G.z, front = age * 4.5;
  float struck = exp(-age * 3.2);
  vec2 p, n = vec2(0.), R = uB.zw;
  vec3 colour = uC[id];
  v = vec4(0.); vs = 0.;
  if (kind < 1.5) {
    float t = a.x * G.x;
    p = strand(K, i, t, q);
    vec2 e = (strand(K, i, t + .012, q) - p) * R;
    n = normalize(vec2(-e.y, e.x) + 1e-6);
    float bead = sin((q*.85 - uO.w*.42 + i*.37 + b.x*.13) * 3.14159265);
    bead *= bead; bead *= bead * bead;
    float run = exp(-pow((a.x - front) * 5., 2.)) * step(age, 1.) + struck * step(a.x, front) * .8;
    float w, e2;
    if (kind < .5) { // a thread
      float flick = b.w > 0. ? step(.3, hash(floor(uO.w*8. + b.x) + i*3.7)) * (.55 + .5*G.y) : 1.;
      w = fat * f * mix(1.55, .8, smoothstep(0., .75, t)) * (1. + .5*bead + .5*G.y + 1.1*run) * .5;
      e2 = w + fat * (3.2 + 2.5*G.y + 4.*run) * (.5 + .5*min(f, 1.));
      bright *= flick * (.5 + .55*bead + .5*G.y + 1.4*run);
      // Thinner than a pixel is dimmer, not thinner.
      float thin = min(1., w / (.55*px)); w = max(w, .55*px); bright *= mix(thin, 1., .35);
      vs = .16 + .62*bead + .3*G.y + run; // white where it is hottest, the place's own colour elsewhere
    } else { // the glow round a limb
      w = 0.; e2 = min(R.x*.085, 30.*s1) * (.75 + .5*bead + .45*G.y + .8*run) * mix(1.2, .75, a.x);
      bright *= .3 + .16*bead + .26*G.y + .5*run;
    }
    bright *= smoothstep(0., .03, G.x) * clear(p);
    v = vec4(a.y * e2, w, e2, bright);
    p = p * R + n * a.y * e2;
    vc = vec4(colour, 0.);
  } else if (kind < 2.5) { // a twig
    vec2 T; limb(K, b.x, p, T, q); T = normalize(T + 1e-5);
    float s = a.x, an = b.y + b.w*s + .12*sin(uO.w*.8 + i + b.x*20.);
    vec2 d = off(T, an);
    p = hold(reach(p + d * b.z * s * uQ.y, b.x));
    d = normalize(d * R + 1e-6);
    n = vec2(-d.y, d.x);
    float w = max(fat * .3 * (1.1 - .7*s), .5*px), e2 = w + fat * 2.;
    bright *= uQ.z * smoothstep(b.x, 1., G.x) * (.34 + .5*G.y + struck) * clear(p);
    v = vec4(a.y * e2, w, e2, bright); vs = .3;
    p = p * R + n * a.y * e2;
    vc = vec4(colour, 0.);
  } else if (kind > 5.5 && kind < 7.5) { // a bough
    float mine = uW.z * (1. - step(.5, abs(b.w - uW.y))), heat = max(mine, G.y * .55);
    float t = a.x * uW.x;
    p = bough(K, t);
    vec2 e = (bough(K, t + .02) - p) * R;
    n = normalize(vec2(-e.y, e.x) + 1e-6);
    float run = struck * step(a.x, front - .8);
    float w = kind > 6.5 ? 0. : max(fat * f * mix(.85, .4, a.x) * (.7 + .6*heat + run), .55*px);
    float e2 = kind > 6.5 ? min(R.x*.03, 15.*s1) * (1. + .6*heat) : w + fat * (2.4 + 2.*heat);
    bright *= (kind > 6.5 ? .16 + .3*heat + .3*run : .55 + .6*heat + run) * smoothstep(.0, .3, uW.x) * mix(clear(p), 1., smoothstep(.95, 1., a.x));
    v = vec4(a.y * e2, w, e2, bright); vs = kind > 6.5 ? 0. : .25 + .5*heat + run;
    p = p * R + n * a.y * e2;
    vc = vec4(colour, 0.);
  } else { // a light: 3 the knot of a place, 4 the tip of a twig, 5 a spark on its way out
    float size;
    vec2 T, c = a.xy;
    if (kind < 3.5) {
      p = strand(K, i, G.x, q);
      float hit = struck * step(.2, age);
      // With its name right under it, it flares and does not swell.
      size = fat * (12.5 + (7.*G.y + 8.*hit) * (1. - .85*uQ.w)) * f * (1. + .06*sin(uO.w*1.7 + i*2.));
      bright *= (.8 + .3*G.y + .8*hit) * smoothstep(.0, .5, G.x);
      vs = i + uO.w * (.25 + .5*G.y);
    } else if (kind < 4.5) {
      limb(K, b.x, p, T, q); T = normalize(T + 1e-5);
      float an = b.y + b.w + .12*sin(uO.w*.8 + i + b.x*20.);
      p = hold(reach(p + off(T, an) * b.z * uQ.y, b.x));
      size = fat * (3.4 + 2.*G.y) * f;
      bright *= uQ.z * smoothstep(b.x, 1., G.x) * (.55 + .35*sin(uO.w*2.3 + b.z*90. + i) + .5*G.y);
    } else if (kind > 7.5) {
      float mine = uW.z * (1. - step(.5, abs(b.w - uW.y))), heat = max(mine, G.y * .5);
      p = bough(K, uW.x);
      size = fat * (4.4 + 1.2*heat + 1.2*struck) * f;
      bright *= smoothstep(.5, 1., uW.x) * (.8 + .4*heat);
    } else {
      float t = fract(b.x + uO.w * b.y * (1. + G.y)) * G.x;
      p = strand(K, i, t, q);
      size = fat * 4.6 * f * (1. + .5*G.y);
      bright *= smoothstep(0., .12, t) * (1. - smoothstep(.88, 1., t)) * (.75 + .5*G.y);
    }
    if (kind > 3.5 && kind < 7.5) bright *= clear(p);
    v = vec4(c, size / s1, bright);
    p = p * R + c * size;
    vc = vec4(colour, kind);
  }
  vec2 z = (uB.xy + p) / uV.xy * 2. - 1.;
  gl_Position = bright < .004 ? vec4(2., 2., 2., 1.) : vec4(z.x, -z.y, 0., 1.);
}`;

export const LIGHT_F = `${BALL}
varying vec4 v; varying vec4 vc; varying float vs;
uniform vec3 uHot;
void main(){
  vec3 c;
  if (vc.a < .5) {
    float d = abs(v.x), g = max(0., 1. - d / v.z);
    g *= g;
    float thread = clamp((v.y - d) / uV.z + .6, 0., 1.) * step(.01, vs);
    c = vc.rgb * g * (vs > .01 ? .66 : 1.) + mix(vc.rgb, uHot, min(vs, .9)) * thread;
  } else {
    float r = length(v.xy); if (r >= 1.) discard;
    float g = 1. - r; g *= g;
    if (vc.a < 3.5) {
      float th = atan(v.y, v.x);
      float skin = .47 + .035*sin(th*3. + vs*2.) + .025*sin(th*5. - vs*3.);
      float line = 1.8 / v.z;
      float ring = 1. - smoothstep(line*.4, line*1.5, abs(r - skin));
      float hot = 1. - smoothstep(.12, .3, r);
      // Six small moons on stalks.
      float k = th * .95493 + vs * .35, cell = fract(k) - .5;
      float moon = 1. - smoothstep(.02, .085, length(vec2(cell * 1.0472 * r, r - .74)));
      float stalk = (1. - smoothstep(.0, line*1.1, abs(cell) * 1.0472 * r)) * step(skin, r) * step(r, .72);
      c = vc.rgb * (g * 1.1 + ring * .75 + stalk * .4 + step(r, skin) * .16) + uHot * hot + mix(vc.rgb, uHot, .6) * moon * .9;
    } else c = vc.rgb * g * 1.1 + uHot * (1. - smoothstep(.12, .42, r));
  }
  c = min(c * v.w, 1.);
  gl_FragColor = vec4(c, max(c.r, max(c.g, c.b)));
}`;

export const GLASS_V = `${BALL}
attribute vec4 a;
varying vec2 p;
void main(){
  p = (vec2(a.x * .5 + .5, .5 - a.y * .5) * uV.xy - uB.xy) / uB.zw;
  gl_Position = vec4(a.xy, 0., 1.);
}`;

/** The ball: one night in the page's own colour under every theme, lit by its core, in a skin that catches the light. */
export const GLASS_F = `${BALL}
varying vec2 p;
uniform vec4 uE; // a strike's light, the halo and how far it may reach in px, whether it is the small one
uniform vec3 uDeep, uEdge, uLight, uHot, uDyeA, uDyeB;
float hash(vec2 q){ return fract(sin(dot(q, vec2(12.9898, 78.233))) * 43758.5453); }
void main(){
  vec2 wide = vec2(1., uB.w / uB.z);
  float r = length(p) + 1e-4, S = uB.z / uV.w, t = uO.w;
  float far = length(p * wide) * (1. - 1. / r) * S; // px of the screen outside the skin
  float one = uV.z / uV.w;
  vec3 h = vec3((p - uH.xy) * wide, uH.z);
  float burn = h.z * exp(-dot(h.xy, h.xy) * 60.);
  // Its light on the page around it, gone before the canvas ends.
  vec4 c = vec4(0.);
  if (far > -1.) {
    float halo = exp(-max(far, 0.) / uE.y) * smoothstep(uE.z, 0., far);
    halo *= halo * (.5 + .4*burn);
    c = vec4(mix(uEdge, uLight, .4) * halo, halo);
  }
  float in_ = clamp(.5 - far / one, 0., 1.);
  if (in_ > 0.) {
    vec2 d = (p - uO.xy) * wide;
    float D = length(d), k = D / uO.z;
    vec2 u = d / (D + 1e-4);
    float fog = .5 + .5 * sin(p.x*3.1 + 1.7*sin(p.y*2.3 + t*.13) + t*.09) * sin(p.y*2.7 - 1.3*sin(p.x*2.9 - t*.11));
    vec3 g = mix(uDeep, uEdge, .06 + .22*fog*r + .60*r*r*r*r);
    // What the core lights.
    float lit = 1. / (1. + D*D*9.);
    g += (1. - g) * uLight * (lit*lit*.42 + uE.x * .2 * lit);
    // Waves of it, on a floor seen from above.
    vec2 fl = vec2(d.x, (d.y - .02) * 3.1);
    float fd = length(fl);
    float line = 3.6 / S;
    float ring = smoothstep(line*1.6, 0., abs(fract(fd * 1.9 - t * .11) - .5)) * exp(-fd * 2.2) * smoothstep(uO.z*1.6, uO.z*3., fd) * (1. - uE.w);
    g += uLight * ring * .5;
    // The core: a burning heart, its skin, its breath.
    float wob = .55*sin(u.x*2.6 + t*1.1) * sin(u.y*2.9 - t*.9) + .22*sin(u.y*4.3 + u.x*2. + t*1.7);
    float heart = 1. - smoothstep(.3, .92, k * (1. + .1*wob));
    float breath = 1. / (1. + k*k*1.35);
    float skin = 1. - smoothstep(0., (1.1 + one) / S / uO.z, abs(k * (1. - .16*wob) - 1.5));
    vec3 core = uLight * breath * (1.05 + .5*uE.x) + uHot * heart + mix(uLight, uHot, .5) * skin * .6 * (1. - uE.w);
    core = min(core, 1.);
    g = core + g * (1. - core);
    // Where a hand is on the glass it burns.
    g += (1. - g) * mix(uLight, uHot, burn) * min(1., burn * .9 + h.z * .25 * exp(-dot(h.xy, h.xy) * 9.));
    // The glass itself: an edge that catches light, and the window's own light on its brow: a little, a name is under it.
    float rim = exp(far / (3. + S*.014)), rim2 = exp(far / (1.1 + S*.0024));
    vec3 dye = mix(uDyeA, uDyeB, smoothstep(-.7, .8, p.y + p.x*.35));
    vec3 edge = min(mix(uLight, dye, .45) * rim * .6 + mix(dye, uHot, .55) * rim2 * .8, 1.);
    g = edge + g * (1. - edge);
    vec2 bw = (p - vec2(-.3, -.74)) * vec2(1., 2.5);
    g += (1. - g) * mix(uLight, uHot, .6) * smoothstep(.52, .0, length(bw)) * smoothstep(-2., -10. - S*.03, far) * .09;
    // What the menu's two strokes are written on.
    g = mix(g, uHot, uH.w * (1. - smoothstep(.31, .37, D * (1. + .05*wob))));
    g += (hash(gl_FragCoord.xy) - .5) / 170.;
    c = mix(c, vec4(clamp(g, 0., 1.), 1.), in_);
  }
  gl_FragColor = c;
}`;

/**
 * When frames come late the picture is drawn small and laid over the canvas. The canvas keeps its size: Firefox shows a
 * worker's canvas that has changed its size unstretched until the page paints again.
 */
export const LAY_V = `
attribute vec4 a; uniform vec2 uPart; varying vec2 t;
void main(){ t = (a.xy * .5 + .5) * uPart; gl_Position = vec4(a.xy, 0., 1.); }`;
export const LAY_F = `
precision mediump float;
varying vec2 t; uniform sampler2D uSmall;
void main(){ gl_FragColor = texture2D(uSmall, t); }`;
