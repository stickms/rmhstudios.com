in vec2 vUv;
uniform highp SOURCE uPicture;
uniform vec4 uHow; // side, roughness (-1: as it is, 2: soft), size of the source
vec3 toward(vec2 uv, float side) {
  vec2 p = uv * 2.0 - 1.0;
  if (side < 0.5) return vec3(1.0, -p.y, -p.x);
  if (side < 1.5) return vec3(-1.0, -p.y, p.x);
  if (side < 2.5) return vec3(p.x, 1.0, p.y);
  if (side < 3.5) return vec3(p.x, -1.0, -p.y);
  if (side < 4.5) return vec3(p.x, -p.y, 1.0);
  return vec3(-p.x, -p.y, -1.0);
}
#ifdef ROUND
vec3 seen(vec3 d, float lod) {
  return textureLod(uPicture, vec2(atan(d.z, d.x) / 6.2831853 + 0.5, asin(clamp(d.y, -1.0, 1.0)) / PI + 0.5), lod).rgb;
}
#else
vec3 seen(vec3 d, float lod) { return textureLod(uPicture, d, lod).rgb; }
#endif
float reversed(uint i) {
  i = (i << 16u) | (i >> 16u);
  i = ((i & 0x55555555u) << 1u) | ((i & 0xAAAAAAAAu) >> 1u);
  i = ((i & 0x33333333u) << 2u) | ((i & 0xCCCCCCCCu) >> 2u);
  i = ((i & 0x0F0F0F0Fu) << 4u) | ((i & 0xF0F0F0F0u) >> 4u);
  i = ((i & 0x00FF00FFu) << 8u) | ((i & 0xFF00FF00u) >> 8u);
  return float(i) * 2.3283064365386963e-10;
}
void main() {
  vec3 n = normalize(toward(vUv, uHow.x));
  if (uHow.y < 0.0) { outColor = vec4(min(seen(n, 0.0), 1000.0), 1.0); return; }
  vec3 x = normalize(cross(abs(n.y) < 0.99 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0), n)), y = cross(n, x);
  vec3 sum = vec3(0.0);
  float all = 0.0, a = uHow.y * uHow.y;
  const uint COUNT = 64u;
  for (uint i = 0u; i < COUNT; i++) {
    float u = (float(i) + 0.5) / float(COUNT), phi = reversed(i) * 6.2831853;
    float cosine = uHow.y > 1.5 ? sqrt(1.0 - u) : sqrt((1.0 - u) / (1.0 + (a * a - 1.0) * u));
    float sine = sqrt(1.0 - cosine * cosine);
    vec3 h = x * cos(phi) * sine + y * sin(phi) * sine + n * cosine;
    vec3 l = uHow.y > 1.5 ? h : 2.0 * dot(n, h) * h - n;
    float nl = uHow.y > 1.5 ? 1.0 : dot(n, l);
    if (nl <= 0.0) continue;
    float d = cosine * cosine * (a * a - 1.0) + 1.0;
    float chance = uHow.y > 1.5 ? cosine / PI : a * a / (PI * d * d) * 0.25;
    float lod = 0.5 * log2(uHow.z * uHow.z * 6.0 / (float(COUNT) * chance * 4.0 * PI) ) + 1.0;
    sum += seen(l, max(lod, 0.0)) * nl;
    all += nl;
  }
  outColor = vec4(sum / max(all, 1e-4), 1.0);
}
