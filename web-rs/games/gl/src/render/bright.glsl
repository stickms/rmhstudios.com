in vec2 vUv;
uniform highp sampler2D uPicture;
uniform vec4 uStep;
void main() {
  vec4 c = texture(uPicture, vUv);
  outColor = c * smoothstep(uStep.x, uStep.x + 0.01, dot(c.rgb, vec3(0.2126, 0.7152, 0.0722)));
}
