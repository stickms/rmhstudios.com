precision highp float;
layout(location = 0) in vec3 position;
layout(location = 2) in vec2 uv;
layout(location = 5) in float aKind;
layout(location = 6) in float aFade;
layout(location = 7) in float aSeed;
layout(location = 8) in mat4 instanceMatrix;
uniform mat4 uView;
uniform mat4 uProjection;
out vec2 vUv;
out float vKind;
out float vFade;
out float vSeed;
void main() {
  vUv = uv;
  vKind = aKind;
  vFade = aFade;
  vSeed = aSeed;
  gl_Position = uProjection * uView * instanceMatrix * vec4(position, 1.0);
}
