uniform vec3 uSun;
uniform vec3 uSunTint;
uniform float uSquall;
uniform float uDay;
#define vPos vWorld
float h21(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float vnoise(vec2 p) {
  vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(h21(i), h21(i + vec2(1, 0)), f.x), mix(h21(i + vec2(0, 1)), h21(i + vec2(1, 1)), f.x), f.y);
}
/* Broken coral: three octaves, each turned so no grid shows. */
float grit(vec2 p) {
  mat2 m = mat2(0.74, 0.67, -0.67, 0.74);
  return vnoise(p * 1.9) + 0.5 * vnoise(m * p * 4.7) + 0.25 * vnoise(m * m * p * 11.3);
}
/* Wind ripples: height of a warped sine train. Faded where a pixel covers a whole ripple. */
float ripple(vec2 p, float len, float warp) {
  float w = vnoise(p / (len * 9.0)) * warp;
  float s = sin(dot(p, vec2(0.86, 0.51)) * 6.2832 / len + w);
  return s * 0.5 + 0.5 * (1.0 - abs(s));
}
