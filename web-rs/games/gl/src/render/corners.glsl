in vec2 vUv;
uniform highp sampler2D uPicture, uDepth;
uniform vec4 uHow; // strength, reach
vec3 placed(vec2 uv) {
  float z = texture(uDepth, uv).r * 2.0 - 1.0;
  vec4 p = inverse(uProj) * vec4(uv * 2.0 - 1.0, z, 1.0);
  return p.xyz / p.w;
}
void main() {
  vec4 c = texture(uPicture, vUv);
  vec3 p = placed(vUv);
  vec3 n = normalize(cross(dFdx(p), dFdy(p)));
  float spin = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) * 6.2831853;
  float size = uHow.y * uProj[1][1] * 0.5 / max(-p.z, 0.1), dark = 0.0;
  for (int i = 0; i < 12; i++) {
    float a = float(i) * 2.399963 + spin, r = sqrt((float(i) + 0.5) / 12.0) * min(size, 0.25);
    vec3 to = placed(vUv + vec2(cos(a) * uScreen.y / uScreen.x, sin(a)) * r) - p;
    float far = length(to);
    dark += max(dot(n, to / max(far, 1e-4)) - 0.08, 0.0) * smoothstep(uHow.y, uHow.y * 0.3, far);
  }
  c.rgb *= 1.0 - uHow.x * saturate(dark / 6.0) * step(texture(uDepth, vUv).r, 0.99999);
  outColor = c;
}
