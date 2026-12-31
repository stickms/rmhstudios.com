vec2 slope = fl.yz;
float e = 0.35;
if (uKeel.w > 0.01 || uPit.w > 0.01) {
  float w0 = wake(vPos.xz);
  slope += vec2(wake(vPos.xz + vec2(e, 0.0)) - w0, wake(vPos.xz + vec2(0.0, e)) - w0) / e;
}
float fine = (1.0 - smoothstep(12.0, 46.0, reach)) * (1.0 - coral);
float mid = (1.0 - smoothstep(60.0, 210.0, reach)) * (1.0 - coral * 0.7);
if (mid > 0.0) {
  vec2 p = vPos.xz;
  float calm = 1.0 - smoothstep(0.3, 0.75, steep);
  if (fine > 0.0) {
    float a = ripple(p, 0.46, 9.0);
    float patchy = smoothstep(0.25, 0.75, vnoise(p * 0.14 + 5.0));
    slope += fine * calm * patchy * 0.2 * vec2(ripple(p + vec2(0.03, 0.0), 0.46, 9.0) - a, ripple(p + vec2(0.0, 0.03), 0.46, 9.0) - a) / 0.26;
  }
  float b = ripple(p, 5.6, 9.0);
  slope += mid * calm * 0.085 * vec2(ripple(p + vec2(0.3, 0.0), 5.6, 9.0) - b, ripple(p + vec2(0.0, 0.3), 5.6, 9.0) - b) / 0.3;
  float n0 = vnoise(p * 1.3);
  slope += coral * (1.0 - smoothstep(25.0, 80.0, reach)) * 0.22 * vec2(vnoise(p * 1.3 + vec2(0.3, 0.0)) - n0, vnoise(p * 1.3 + vec2(0.0, 0.3)) - n0) / 0.3;
  float near = coral * (1.0 - smoothstep(8.0, 26.0, reach));
  vec2 tp = mat2(0.8, 0.6, -0.6, 0.8) * p;
  float n1 = grit(tp);
  slope += near * 0.055 * vec2(grit(tp + vec2(0.05, 0.0)) - n1, grit(tp + vec2(0.0, 0.05)) - n1) / 0.05;
}
normal = normalize(vec3(-slope.x, 1.0, -slope.y));
