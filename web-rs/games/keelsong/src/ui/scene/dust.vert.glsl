in vec4 aLook;
in vec2 aSize;
uniform float uScale;
out vec4 vL;
out float vGlow, vSeed;
void main() {
  vL = aLook;
  vGlow = aSize.y;
  vSeed = float(gl_VertexID) * 0.731;
  vec4 m = uView * uModel * vec4(aPosition, 1.0);
  gl_PointSize = aLook.a <= 0.0 ? 0.0 : min(420.0, aSize.x * uScale / max(0.5, -m.z));
  gl_Position = uProj * m;
  vL.a *= smoothstep(0.6, 3.0, -m.z);
}
