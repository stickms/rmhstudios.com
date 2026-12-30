precision highp float;
out vec4 oColor;
in vec2 vUv;
in float vKind;
in float vFade;
in float vSeed;
float h(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233)) + vSeed) * 43758.5453); }
float n2(vec2 p) {
  vec2 i = floor(p); vec2 f = fract(p); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(h(i), h(i + vec2(1, 0)), f.x), mix(h(i + vec2(0, 1)), h(i + vec2(1, 1)), f.x), f.y);
}
void main() {
  vec2 p = vUv * 2.0 - 1.0;
  float r = length(p);
  float a = atan(p.y, p.x);
  float rough = n2(vec2(a * 3.0, vSeed)) * 0.35 + n2(p * 6.0) * 0.25;
  float shape = 1.0 - smoothstep(0.45 + rough * 0.5, 0.95, r);
  vec3 col;
  if (vKind < 0.5) {         // scorch
    col = mix(vec3(0.06, 0.05, 0.045), vec3(0.35, 0.3, 0.27), smoothstep(0.0, 0.9, r + n2(p * 9.0) * 0.3));
  } else if (vKind < 1.5) {  // bullet hole
    shape = 1.0 - smoothstep(0.3, 0.7, r + n2(p * 5.0) * 0.2);
    col = mix(vec3(0.05), vec3(0.45), smoothstep(0.1, 0.6, r));
  } else {                   // blood
    shape *= smoothstep(0.2, 0.8, n2(p * 4.0 + vSeed));
    col = vec3(0.35, 0.03, 0.02);
  }
  float k = shape * vFade;
  oColor = vec4(mix(vec3(1.0), col, k), 1.0);
}
