uniform vec4 uColor, uUvAt;
uniform float uCutoff;
#ifdef MAP
uniform sampler2D uMap;
#endif
//HEAD
void main() {
#ifdef CUTOFF
  vec4 base = uColor * vTint;
  float rough = 1.0, metal = 0.0;
  vec3 glow = vec3(0.0);
#ifdef MAP
  base *= texture(uMap, vUv * uUvAt.xy + uUvAt.zw);
#endif
//COLOR
  if (base.a < uCutoff) discard;
#endif
}
