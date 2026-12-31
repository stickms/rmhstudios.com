  // Haze takes the sun's colour when looking toward it.
  vec3 look = normalize(vPos - uEye);
  float toward = pow(max(0.0, dot(look, uSun)), 5.0);
  float f = 1.0 - exp(-uFog.x * uFog.x * depth * depth);
  light = mix(light, uFogColor + uSunTint * toward * 0.3 * uDay * (1.0 - uSquall), f);
