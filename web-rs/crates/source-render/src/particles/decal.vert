in vec4 aData;
out vec2 vUv;
out float vKind;
out float vFade;
out float vSeed;
void main() {
  vUv = aUv;
  vKind = aData.x;
  vFade = aData.y;
  vSeed = aData.z;
  gl_Position = uProj * uView * model() * vec4(aPosition, 1.0);
}
