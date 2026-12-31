uniform highp sampler2D uH;
uniform vec4 uKeel;   // x, z, yaw, strength of the wake
uniform vec4 uPit;    // x, z, radius, depth of the sinkhole
uniform vec2 uFoot;   // the player: sand never heaps over the camera
uniform float uTime;
vec4 floorAt(vec2 p) { return textureLod(uH, p / 2400.0 + 0.5, 0.0); }
float wake(vec2 p) {
  float h = 0.0;
  vec2 d = p - uKeel.xy;
  if (uKeel.w > 0.01 && dot(d, d) < 14400.0) {
    vec2 f = vec2(sin(uKeel.z), cos(uKeel.z));
    float back = -dot(d, f);
    float side = abs(dot(d, vec2(f.y, -f.x)));
    h += 3.4 * exp(-(back * back) / 110.0 - side * side / 34.0);
    float tail = smoothstep(0.0, 14.0, back) * exp(-max(back, 0.0) / 46.0);
    float edge = side - 3.0 - back * 0.16;
    h += tail * (1.9 * exp(-edge * edge / 5.0) - 1.3 * exp(-side * side / 12.0));
    h *= uKeel.w * (0.15 + 0.85 * smoothstep(2.0, 11.0, distance(p, uFoot)));
  }
  vec2 q = p - uPit.xy;
  float r = length(q);
  if (r < uPit.z * 2.0) {
    h -= uPit.w * (1.0 - smoothstep(0.0, uPit.z, r));
    h += uPit.w * 0.16 * sin(r * 1.5 - uTime * 16.0) * (1.0 - smoothstep(uPit.z * 0.7, uPit.z * 1.9, r));
  }
  return h;
}
