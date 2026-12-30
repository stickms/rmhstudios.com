in vec2 vUv;
uniform highp sampler2D uPicture;
uniform vec4 uStep; // way, number of pairs, weight of the middle
uniform vec2 uWeights[11];
void main() {
  vec3 sum = texture(uPicture, vUv).rgb * uStep.w;
  int pairs = int(uStep.z);
  for (int i = 0; i < pairs; i++) {
    vec2 off = uStep.xy * uWeights[i].x;
    sum += (texture(uPicture, vUv + off).rgb + texture(uPicture, vUv - off).rgb) * uWeights[i].y;
  }
  outColor = vec4(sum, 1.0);
}
