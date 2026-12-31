uniform sampler2D uSkin;
uniform float uHasMap;
in vec2 vAt;
in vec4 vColor4;
void main() {
  vec4 t = uHasMap > 0.5 ? texture(uSkin, vAt) : vec4(1.0);
  vec4 c = t * vColor4;
  if (c.a < 0.001) discard;
  outColor = c;
}
