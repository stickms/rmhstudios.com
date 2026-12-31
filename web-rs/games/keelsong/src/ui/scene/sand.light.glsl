float lit = 1.0;
#ifdef DUNE_SHADOWS
if (reach < 900.0) {
  float tt = 3.0;
  for (int i = 0; i < 12; i++) {
    vec3 q = vPos + uSun * tt;
    lit = min(lit, 0.5 + 9.0 * (q.y - floorAt(q.xz).x) / tt);
    tt *= 1.42;
  }
  lit = mix(smoothstep(0.0, 1.0, lit), 1.0, smoothstep(600.0, 900.0, reach));
}
#endif
direct *= lit;
shine *= lit;
// Salt grains flash as the eye passes them.
if (reach < 70.0 && coral < 0.5) {
  vec2 grain = vPos.xz * 34.0;
  vec2 cell = floor(grain);
  float g = h21(cell);
  float flash = pow(max(0.0, sin(g * 60.0 + dot(uEye.xz, vec2(0.9, 1.3)) + g * uTime)), 40.0);
  shine += step(0.985, h21(cell + 3.7)) * smoothstep(0.42, 0.1, length(fract(grain) - 0.5)) * flash * lit * uSunTint * uDay * 3.0 * (1.0 - smoothstep(10.0, 40.0, reach));
}
