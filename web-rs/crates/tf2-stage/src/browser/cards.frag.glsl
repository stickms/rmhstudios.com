uniform sampler2D uMap, uSecond, uRamp, uScene;
uniform highp sampler2D uDepth;
uniform vec2 uResolution, uScroll;
uniform vec3 uColor;
uniform float uAlpha, uOverbright, uAddSelf, uAddSecond, uAlphaTest, uDepthScale, uRefract, uBlendMode, uZoomSecond;
in vec4 vTint;
in vec2 vUv0, vUv1, vUv2, vUv3, vBlend;
in float vDepth;
out vec4 outColor;
vec4 frame(vec2 a, vec2 b, float blend, bool brightest) {
  vec4 first = texture(uMap, a + uScroll);
#ifndef BLEND_FRAMES
  return first;
#else
  vec4 second = texture(uMap, b + uScroll);
  if (brightest) {
    vec3 weigh = vec3(0.3, 0.59, 0.11);
    return dot(first.rgb, weigh) * (1.0 - blend) > dot(second.rgb, weigh) * blend ? first : second;
  }
  return mix(first, second, blend);
#endif
}
void main() {
#ifdef MAX_LUM1
  vec4 own = frame(vUv0, vUv1, vBlend.x, true);
#else
  vec4 own = frame(vUv0, vUv1, vBlend.x, false);
#endif
#ifdef EXTRACT_GREEN_ALPHA
  own = vec4(own.g);
#endif
#ifdef DUAL_SEQUENCE
  vec2 a = (vUv2 - 0.5) / uZoomSecond + 0.5, b = (vUv3 - 0.5) / uZoomSecond + 0.5;
#ifdef MAX_LUM2
  vec4 other = frame(a, b, vBlend.y, true);
#else
  vec4 other = frame(a, b, vBlend.y, false);
#endif
  if (uBlendMode < 0.5) own = (own + other) * 0.5;
  else if (uBlendMode < 1.5) own.rgb = other.rgb;
  else own.rgb = mix(own.rgb, other.rgb, other.a);
#endif
#ifdef COLOR_RAMP
  own.rgb = texture(uRamp, own.rg).rgb;
#endif
#ifdef SECOND_TEXTURE
  own.rgb += texture(uSecond, vUv0 + uScroll).rgb * uAddSecond;
#endif
  float opacity = vTint.a * uAlpha;
  vec2 screen = gl_FragCoord.xy / uResolution;
#ifdef SOFT_PARTICLE
  opacity *= clamp((texture(uDepth, screen).r - vDepth) / max(0.0001, uDepthScale), 0.0, 1.0);
#endif
  vec4 result = own * vec4(vTint.rgb * uColor * uOverbright, opacity);
#ifdef REFRACT
  vec4 there = texture(uScene, clamp(screen + (own.rg * 2.0 - 1.0) * uRefract * opacity, 0.0, 1.0));
  result = vec4(there.rgb * vTint.rgb * uColor, there.a * opacity);
#endif
  if (result.a < uAlphaTest) discard;
#ifdef PREMULTIPLIED
  // spritecard_ps2x.fxc ($addself): what is added of itself is scaled by its opacity and its brightness too.
  result.rgb *= result.a * (1.0 + uOverbright * uAddSelf * opacity);
#endif
  vec3 c = max(result.rgb, 0.0);
  outColor = vec4(mix(pow(c, vec3(0.41666)) * 1.055 - 0.055, c * 12.92, lessThanEqual(c, vec3(0.0031308))), result.a);
}
