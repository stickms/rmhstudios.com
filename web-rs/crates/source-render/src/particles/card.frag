// lib/tf2-loadout/particles/shaders.ts without what needs a picture of the scene.
uniform sampler2D uSkin, uSecond, uRamp;
uniform vec2 uScroll;
uniform vec3 uCardColor;
uniform float uAlpha, uOverbright, uAddSelf, uAddSecond, uAlphaTest, uBlendMode, uZoomSecond;
in vec4 vCard;
in vec2 vUv0, vUv1, vUv2, vUv3, vBlend;
vec4 frame(vec2 a, vec2 b, float blend, bool brightest) {
  vec4 first = texture(uSkin, a + uScroll);
#ifndef BLEND_FRAMES
  return first;
#else
  vec4 second = texture(uSkin, b + uScroll);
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
  float opacity = vCard.a * uAlpha;
  vec4 result = own * vec4(vCard.rgb * uCardColor * uOverbright, opacity);
  if (result.a < uAlphaTest) discard;
#ifdef PREMULTIPLIED
  // spritecard_ps2x.fxc ($addself): what is added of itself is scaled by its opacity and its brightness too.
  result.rgb *= result.a * (1.0 + uOverbright * uAddSelf * opacity);
#endif
  outColor = vec4(toneAndEncode(max(result.rgb, 0.0)), result.a);
}
