#ifndef TONE
#define TONE 0
#endif
vec3 encode(vec3 c) {
#ifdef DIRECT
  return mix(pow(c, vec3(0.41666)) * 1.055 - 0.055, c * 12.92, vec3(lessThanEqual(c, vec3(0.0031308))));
#else
  return c;
#endif
}
#if TONE == 1
vec3 tone(vec3 c) {
  c = mat3(0.59719, 0.07600, 0.02840, 0.35458, 0.90834, 0.13383, 0.04823, 0.01566, 0.83777) * (c * uExposure / 0.6);
  c = (c * (c + 0.0245786) - 0.000090537) / (c * (0.983729 * c + 0.4329510) + 0.238081);
  return saturate(mat3(1.60475, -0.10208, -0.00327, -0.53108, 1.10813, -0.07276, -0.07367, -0.00605, 1.07602) * c);
}
#elif TONE == 2
vec3 tone(vec3 c) { c *= uExposure; return saturate(c / (1.0 + c)); }
#elif TONE == 3
vec3 tone(vec3 c) {
  c = mat3(0.6274, 0.0691, 0.0164, 0.3293, 0.9195, 0.0880, 0.0433, 0.0113, 0.8956) * (c * uExposure);
  c = mat3(0.856627153315983, 0.137318972929847, 0.11189821299995, 0.0951212405381588, 0.761241990602591,
    0.0767994186031903, 0.0482516061458583, 0.101439036467562, 0.811302368396859) * c;
  c = saturate((log2(max(c, 1e-10)) + 12.47393) / 16.499999);
  vec3 d = c * c, q = d * d;
  c = 15.5 * q * d - 40.14 * q * c + 31.96 * q - 6.868 * d * c + 0.4298 * d + 0.1191 * c - 0.00232;
  c = mat3(1.1271005818144368, -0.1413297634984383, -0.14132976349843826, -0.11060664309660323, 1.157823702216272,
    -0.11060664309660294, -0.016493938717834573, -0.016493938717834257, 1.2519364065950405) * c;
  c = pow(max(vec3(0.0), c), vec3(2.2));
  return saturate(mat3(1.6605, -0.1246, -0.0182, -0.5876, 1.1329, -0.1006, -0.0728, -0.0083, 1.1187) * c);
}
#elif TONE == 4
vec3 tone(vec3 c) {
  c *= uExposure;
  float x = min(c.r, min(c.g, c.b));
  c -= x < 0.08 ? x - 6.25 * x * x : 0.04;
  float peak = max(c.r, max(c.g, c.b));
  if (peak < 0.76) return c;
  float now = 1.0 - 0.0576 / (peak - 0.52);
  return mix(c * now / peak, vec3(now), 1.0 - 1.0 / (0.15 * (peak - now) + 1.0));
}
#else
vec3 tone(vec3 c) { return c; }
#endif
vec3 toneAndEncode(vec3 c) { return encode(tone(c)); }
