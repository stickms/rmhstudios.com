/**
 * The globe as a BODY (Orbit, 2026-12-14): a halftone point planet. It replaced the chrome mirror ball; nothing here
 * reflects the page any more, so the renderer paints no environment for it.
 *
 * What one frame draws, back to front, all in this one fragment program on the renderer's single quad:
 *
 *   - a soft halo just outside the limb (the atmosphere), and the far half of one thin tilted orbit ring, with any
 *     satellite that is behind the planet
 *   - the planet: a MATTE sphere lit from the upper left (Day: a pale body; Night: a dark one), with light gathered at
 *     the limb
 *   - the halftone: a dot grid fixed to the BODY (equal-area rows of latitude), each dot sized and inked by whether its
 *     centre is land or sea, in PASTELS (owner, 2026-12-14: "make the globe more of like dots and pastel"): three
 *     pastels blended across the body by latitude and longitude, so the planet is a lilac, rose and peach halftone. Land is a deterministic 3D value-noise fbm read at the dot's centre, so it is the same
 *     planet on every machine and a dot never flickers between land and sea. Docked the rows are as
 *     many as keep a dot crisp on the ball (about a 4.6 device px pitch); open the grid is finer (about 8 CSS px);
 *     the two crossfade with the open move (lib/globe/view.ts picks the rows, `u_pal[8]`)
 *   - a thin graticule every 30 degrees
 *   - the DESTINATIONS (`u_pin`, body space) as accent dots in a collar of the body's own colour: docked, the globe
 *     shows where its pages are and they orbit with it; open, the real icon pins (DOM links, lib/globe/view.ts) sit
 *     over them and the dots fade
 *   - the near half of the orbit ring and its satellites. The satellites ride the ring by the BODY's turn (its yaw),
 *     not by a clock, so they move when the globe moves and stand still when it rests: no loop of their own, and a
 *     still frame under Still
 *
 * The liquid physics stays: the dough field (lib/dough.ts) displaces the material (the silhouette bulges, and the dot
 * grid follows it a third of the way, so the dots slide without smearing into streaks), and its height and the
 * ripples (lib/fluid rippleWave) tilt the normal, so the light moves over a dent and a crest. The dots are read on the
 * untilted sphere: read through the tilted normal, a steep crest under a held finger moved the grid many dot pitches
 * across a few pixels and aliased into streaks. The tilt itself is clamped for the same reason.
 *
 * COST (design.md section 1). One full-canvas quad per drawn frame, through the shared renderer's one WebGL context
 * (lib/chrome), and a frame is drawn only when the globe changes (lib/globe/view.ts): while it is turned, coasting or
 * rippling, on the docked globe's 15 Hz idle drift tick (none under Still, off screen, in a hidden tab, or
 * while it is held), and never on a pointer move or a scroll by itself. Open and at rest it draws nothing. Per pixel inside the
 * disc: one grid lookup (asin, atan, two sin/cos) with a 3-octave value noise (24 hashes), a second lookup only during
 * the 360 ms open/close crossfade, the graticule (asin, atan, asin), up to 24 pin distances and 3 ripple terms;
 * outside it, the ring and the halo (a few multiplies). Backing sizes: docked 64 to 124 CSS px times min(dpr, 2) times
 * 1.22 (0.02 to 0.09 Mpx), open 440 px (0.29 Mpx at dpr 1, 1.15 Mpx at dpr 2). Measured 2026-12-14 in headless
 * Chromium on its CPU rasterizer (SwiftShader, so an upper bound: a GPU is many times faster), quad plus the copy to
 * the element's canvas: docked 2.2 ms at dpr 1 and 5.3 ms at dpr 2 (median), open 2.1 ms and 4.8 ms. The only texture
 * is the dough field, uploaded only when it changes; the renderer no longer paints the page as an environment for it.
 *
 * The canvas hangs outside the disc by BLEED of its diameter on every side so the silhouette, the halo and the ring
 * have somewhere to go.
 */
import { DOUGH_EXTENT, DOUGH_N } from '@/lib/dough';
import { RIPPLE } from '@/lib/fluid';
import { MAX_RIPPLES } from './engine';

/** The most destinations the shader marks as dots on the sphere. */
export const MAX_PINS = 24;

/** How far the canvas hangs outside the disc, as a fraction of its diameter (the liquid globe's 11%). */
export const BALL_BLEED = 0.11;
/** Half the canvas, in radii. */
export const BALL_EXTENT = 1 + 2 * BALL_BLEED;

/** The orbit ring: radius (in radii), the screen angle of its long axis, and its inclination toward the viewer. */
export const RING = { radius: 1.12, angle: -0.36, tilt: 1.2 } as const;
/**
 * Halftone rows from pole to pole. The view picks them from the ball's size in device pixels so a dot is never smaller
 * than about 2 device px (docked) and the open globe reads as a fine halftone of about 8 CSS px (lib/globe/view.ts).
 */
export const GRID_ROWS = { min: 28, docked: 48, open: 90 } as const;
/** The docked dot pitch, device px, and the open one, CSS px. */
export const GRID_PITCH = { docked: 4.6, open: 8 } as const;
/** How many vec3 the palette holds (lib/globe/palette.ts): eight colours and tones, the halftone rows, then the three
 * pastels the dots are inked in. */
export const PALETTE_SIZE = 12;

const f = (n: number) => n.toFixed(4);

export const BALL_UNIFORMS = ['u_field', 'u_soft', 'u_rot', 'u_rip', 'u_dots', 'u_pin', 'u_pins', 'u_pal'] as const;

/*
 * Notes (kept out of the shipped string):
 *   uniform sampler2D u_field; // DOUGH_N^2 RGBA float: R,G = displacement of the material that lands here, B = height
 *   uniform float u_soft;      // 1.0 while the field is deformed (skips three texture reads at rest)
 *   uniform mat3 u_rot;        // body -> view is the engine's drawM; uploaded row-major, so here it is view -> body
 *   uniform vec4 u_rip[n];     // view-space impact direction, age in seconds (negative: empty)
 *   uniform vec3 u_dots;       // grid (0 docked .. 1 open), destination-dot strength, graticule strength
 *   uniform vec3 u_pin[n]; uniform float u_pins; // the destinations, body space, and how many
 *   uniform vec3 u_pal[9];     // ink, lit, shade, rim, accent, halo, (land, sea, grid alpha), (ring, halo alpha, sheen),
 *                              // (halftone rows docked, open, unused), then the three dot pastels
 * u_hs is the half-size of the DISC in CSS px; the canvas is BALL_EXTENT times that. Screen y points DOWN.
 */
const RU = [Math.cos(RING.angle), Math.sin(RING.angle)] as const;
export const BALL_FRAGMENT_SHADER = `
precision highp float;
uniform vec2 u_viewport;
uniform float u_dpr;
uniform vec2 u_hs;
uniform sampler2D u_field;
uniform float u_soft;
uniform mat3 u_rot;
uniform vec4 u_rip[${MAX_RIPPLES}];
uniform vec3 u_dots;
uniform vec3 u_pin[${MAX_PINS}];
uniform float u_pins;
uniform vec3 u_pal[${PALETTE_SIZE}];
const vec2 RU = vec2(${f(RU[0])}, ${f(RU[1])});
const vec2 RV = vec2(${f(-RU[1])}, ${f(RU[0])});
const float RC = ${f(Math.cos(RING.tilt))};
const float RR = ${f(RING.radius)};
vec3 field(vec2 p) {
return texture2D(u_field, p / ${f(2 * DOUGH_EXTENT)} + 0.5).xyz;
}
float wave(float age, float dist) {
float q = (dist - ${f(RIPPLE.speed)} * age) / ${f(RIPPLE.width)};
if (abs(q) > 4.0) return 0.0;
float d = 1.0 - age / ${f(RIPPLE.life)};
return ${f(RIPPLE.amplitude)} * (1.0 - q * q) * exp(-0.5 * q * q) * d * d;
}
float hash(vec3 p) {
p = fract(p * 0.1031);
p += dot(p, p.zyx + 31.32);
return fract((p.x + p.y) * p.z);
}
float noise(vec3 x) {
vec3 i = floor(x);
vec3 u = fract(x);
u = u * u * (3.0 - 2.0 * u);
return mix(
mix(mix(hash(i), hash(i + vec3(1.0, 0.0, 0.0)), u.x), mix(hash(i + vec3(0.0, 1.0, 0.0)), hash(i + vec3(1.0, 1.0, 0.0)), u.x), u.y),
mix(mix(hash(i + vec3(0.0, 0.0, 1.0)), hash(i + vec3(1.0, 0.0, 1.0)), u.x), mix(hash(i + vec3(0.0, 1.0, 1.0)), hash(i + vec3(1.0, 1.0, 1.0)), u.x), u.y),
u.z);
}
float land(vec3 c) {
vec3 q = c * 1.8 + vec3(11.3, 7.1, 3.7);
float s = (0.5 * noise(q) + 0.25 * noise(q * 2.03) + 0.125 * noise(q * 4.07)) / 0.875;
return smoothstep(0.5, 0.53, s + 0.05 * c.y * c.y);
}
vec2 grid(float lat, float lon, vec3 b, float rows, float aa) {
float dl = 3.14159265 / rows;
float i = min(floor((lat + 1.5707963) / dl), rows - 1.0);
float la = -1.5707963 + (i + 0.5) * dl;
float cl = cos(la);
float st = 6.2831853 / max(1.0, floor(6.2831853 * cl / dl + 0.5));
float lo = floor(lon / st + 0.5) * st;
vec3 c = vec3(cl * sin(lo), -sin(la), cl * cos(lo));
float k = land(c);
float rad = dl * mix(0.2, 0.36, k);
return vec2(smoothstep(rad + aa, rad - aa, length(b - c)), k);
}
vec4 over(vec4 o, vec3 c, float a) {
return vec4(c * a, a) + o * (1.0 - a);
}
float ringLine(vec2 p, float w, float px) {
float a = dot(p, RU);
float c = dot(p, RV) / RC;
float q = length(vec2(a, c));
float g = length(vec2(a, c / RC)) / max(q, 1e-4);
return smoothstep(w + px, w, abs(q - RR) / g);
}
void main() {
vec2 fc = vec2(gl_FragCoord.x, u_viewport.y - gl_FragCoord.y);
float r = u_hs.x;
vec2 pp = fc / u_dpr - u_hs * ${f(BALL_EXTENT)};
vec2 p = pp / r;
float px = 1.0 / (r * u_dpr);
vec3 ink = u_pal[0];
vec3 alphas = u_pal[6];
vec3 extra = u_pal[7];
float pr = length(p);
vec4 o = vec4(0.0);
float halo = 1.0 - smoothstep(1.0, 1.16, pr);
o = over(o, u_pal[5], extra.y * halo * halo);
float lw = 0.4 / r;
float ring = ringLine(p, lw, px) * extra.x;
float front = step(0.0, dot(p, RV));
o = over(o, ink, ring * (1.0 - front));
vec3 bz = vec3(u_rot[0][2], u_rot[1][2], u_rot[2][2]);
float yaw = atan(bz.x, bz.z);
float sr = max(2.0 / r, 0.018);
vec2 sat[2];
float sz[2];
float t0 = yaw + 0.8;
float t1 = 2.0 * yaw + 2.9;
sat[0] = RR * (cos(t0) * RU + sin(t0) * RC * RV);
sat[1] = RR * (cos(t1) * RU + sin(t1) * RC * RV);
sz[0] = sin(t0);
sz[1] = sin(t1);
float s0 = smoothstep(sr + px, sr - px, length(p - sat[0]));
float s1 = smoothstep(sr * 0.75 + px, sr * 0.75 - px, length(p - sat[1]));
o = over(o, ink, s0 * step(sz[0], 0.0));
o = over(o, ink, s1 * step(sz[1], 0.0));
vec3 fd = u_soft > 0.5 ? field(p) : vec3(0.0);
vec2 X = p - fd.xy;
float r2 = dot(X, X);
float rr = sqrt(r2);
float body = smoothstep(1.0, 1.0 - 1.5 * px, rr);
if (body > 0.0) {
vec3 n0 = vec3(X, sqrt(max(0.0, 1.0 - r2)));
vec3 n = n0;
for (int i = 0; i < ${MAX_RIPPLES}; i++) {
vec4 rip = u_rip[i];
if (rip.w < 0.0) continue;
float c = clamp(dot(n0, rip.xyz), -1.0, 1.0);
float dist = acos(c);
float slope = (wave(rip.w, dist + 0.03) - wave(rip.w, dist - 0.03)) / 0.06;
vec3 t = rip.xyz - n0 * c;
float tl = length(t);
if (tl > 1e-4) n = normalize(n + (t / tl) * clamp(slope * 2.2, -0.7, 0.7));
}
if (u_soft > 0.5) {
float e = ${f(((2 * DOUGH_EXTENT) / (DOUGH_N - 1)) * 1.25)};
vec2 gh = vec2(
field(p + vec2(e, 0.0)).z - field(p - vec2(e, 0.0)).z,
field(p + vec2(0.0, e)).z - field(p - vec2(0.0, e)).z
) / (2.0 * e);
n = normalize(vec3(n.xy - gh * 1.7, max(n.z, 0.0)));
}
vec3 L = normalize(vec3(-0.5, -0.62, 0.6));
float l = clamp(dot(n, L) * 0.5 + 0.5, 0.0, 1.0);
vec3 col = mix(u_pal[2], u_pal[1], smoothstep(0.08, 0.95, l));
col = mix(col, u_pal[3], pow(1.0 - n.z, 3.0) * 0.6);
col += pow(max(dot(n, normalize(L + vec3(0.0, 0.0, 1.0))), 0.0), 24.0) * extra.z;
vec2 XL = p - fd.xy * 0.3;
vec3 nl = vec3(XL, sqrt(max(0.0, 1.0 - dot(XL, XL))));
vec3 b = u_rot * nl;
float lat = asin(clamp(-b.y, -1.0, 1.0));
float lon = atan(b.x, b.z);
float face = smoothstep(0.0, 0.24, n0.z);
float aa = px * 0.9 / max(n0.z, 0.2);
float dots = 0.0;
if (u_dots.x < 0.999) {
vec2 g = grid(lat, lon, b, u_pal[8].x, aa);
dots += (1.0 - u_dots.x) * g.x * mix(alphas.y, alphas.x, g.y);
}
if (u_dots.x > 0.001) {
vec2 g = grid(lat, lon, b, u_pal[8].y, aa);
dots += u_dots.x * g.x * mix(alphas.y, alphas.x, g.y);
}
float hp = 0.5 + 0.5 * sin(lon + b.y * 2.4);
float hq = 0.5 + 0.5 * b.y;
vec3 pc = mix(mix(u_pal[9], u_pal[10], hp), u_pal[11], hq * hq);
col = mix(col, pc, dots * face * mix(0.7, 1.0, l));
float la = clamp(floor(lat / 0.5235988 + 0.5), -2.0, 2.0) * 0.5235988;
float lo = floor(lon / 0.5235988 + 0.5) * 0.5235988;
float mer = abs(asin(clamp(cos(lat) * sin(lon - lo), -1.0, 1.0)));
float line = smoothstep(1.5 * px, 0.5 * px, min(abs(lat - la), mer));
col = mix(col, ink, alphas.z * u_dots.z * face * line);
vec3 b0 = u_rot * n0;
float dd = 9.0;
for (int i = 0; i < ${MAX_PINS}; i++) {
if (float(i) >= u_pins) break;
dd = min(dd, length(b0 - u_pin[i]));
}
float pin = smoothstep(0.05, 0.3, n0.z) * u_dots.y;
float pa = max(px * 2.6, 0.062);
col = mix(col, u_pal[1], pin * smoothstep(pa * 1.5 + aa, pa * 1.5 - aa, dd));
col = mix(col, u_pal[4], pin * smoothstep(pa + aa, pa - aa, dd));
o = over(o, min(col, vec3(1.0)), body);
}
o = over(o, ink, ring * front);
o = over(o, ink, s0 * step(0.0, sz[0]));
o = over(o, ink, s1 * step(0.0, sz[1]));
gl_FragColor = o;
}
`;
