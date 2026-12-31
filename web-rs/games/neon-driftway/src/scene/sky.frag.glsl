uniform vec3 uTop;
uniform vec3 uHorizon;
uniform vec3 uBottom;
in vec3 vDirection;
void main() {
  float h = vDirection.y;
  vec3 sky = mix(uHorizon, uTop, smoothstep(0.0, 0.9, h));
  vec3 col = mix(uBottom, sky, smoothstep(-0.12, 0.06, h));
  outColor = vec4(toneAndEncode(col), 1.0);
}
