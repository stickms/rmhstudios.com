in vec2 vUv;
uniform highp sampler2D uPicture;
uniform vec4 uHow; // vignette, fringe, grain, seed
#ifdef BLOOM
uniform highp sampler2D uBloom0, uBloom1, uBloom2, uBloom3, uBloom4;
uniform vec4 uStep; // strength, radius
#endif
void main() {
#ifdef FRINGE
  vec2 off = (vUv - 0.5) * uHow.y;
  vec4 c = texture(uPicture, vUv);
  c.r = texture(uPicture, vUv + off).r;
  c.b = texture(uPicture, vUv - off).b;
#else
  vec4 c = texture(uPicture, vUv);
#endif
#ifdef BLOOM
#define PART(k, t) mix(k, 1.2 - k, uStep.y) * texture(t, vUv).rgb
  c.rgb += 3.0 * uStep.x
    * (PART(1.0, uBloom0) + PART(0.8, uBloom1) + PART(0.6, uBloom2) + PART(0.4, uBloom3) + PART(0.2, uBloom4));
#endif
#ifdef LAST
  vec2 q = vUv - 0.5;
  c.rgb *= 1.0 - uHow.x * smoothstep(0.15, 0.75, dot(q, q) * 1.5);
  c.rgb = toneAndEncode(c.rgb);
#ifdef GRAIN
  c.rgb += (fract(sin(dot(vUv + uHow.w, vec2(12.9898, 78.233))) * 43758.5453) - 0.5) * uHow.z;
#endif
#endif
  outColor = c;
}
