uniform vec3 uLight;
in vec4 vL;
in float vGlow, vSeed;
void main() {
  vec2 p = gl_PointCoord - 0.5;
  float r = length(p) * 2.0;
  // Dust is ragged and lit from above; glowing motes stay round.
  float lump = sin(p.x * 9.0 + vSeed * 5.0) * sin(p.y * 8.0 + vSeed * 9.0) + 0.5 * sin(p.x * 21.0 - vSeed * 3.0 + p.y * 17.0);
  float dust = 1.0 - step(0.01, vGlow);
  float a = (1.0 - smoothstep(0.1, 1.0, r + lump * 0.22 * dust * smoothstep(0.0, 0.5, r))) * vL.a * (1.0 - smoothstep(0.85, 1.0, r));
  if (a < 0.004) discard;
  outColor = vec4(encode(vL.rgb * mix(uLight * (1.0 - p.y * 0.55 + lump * 0.06), vec3(vGlow), 1.0 - dust)), a);
}
