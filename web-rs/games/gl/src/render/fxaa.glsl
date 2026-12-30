in vec2 vUv;
uniform highp sampler2D uPicture;
float luma(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }
void main() {
  vec2 px = 1.0 / uScreen;
  vec4 mid = texture(uPicture, vUv);
  float m = luma(mid.rgb);
  float a = luma(texture(uPicture, vUv + vec2(-px.x, -px.y)).rgb), b = luma(texture(uPicture, vUv + vec2(px.x, -px.y)).rgb);
  float c = luma(texture(uPicture, vUv + vec2(-px.x, px.y)).rgb), d = luma(texture(uPicture, vUv + px).rgb);
  float low = min(m, min(min(a, b), min(c, d))), high = max(m, max(max(a, b), max(c, d)));
  if (high - low < max(0.0312, high * 0.125)) { outColor = mid; return; }
  vec2 way = vec2((c + d) - (a + b), (a + c) - (b + d));
  way = clamp(way / (min(abs(way.x), abs(way.y)) + max((a + b + c + d) * 0.03125, 0.0078125)), -8.0, 8.0) * px;
  vec3 one = 0.5 * (texture(uPicture, vUv - way / 6.0).rgb + texture(uPicture, vUv + way / 6.0).rgb);
  vec3 two = one * 0.5 + 0.25 * (texture(uPicture, vUv - way * 0.5).rgb + texture(uPicture, vUv + way * 0.5).rgb);
  float l = luma(two);
  outColor = vec4(l < low || l > high ? one : two, mid.a);
}
