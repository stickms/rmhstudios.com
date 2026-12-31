out vec2 vAt;
out vec4 vColor4;
void main() {
  vAt = vec2(mix(aData.x, aData.z, aPosition.x * 0.5 + 0.5), mix(aData.y, aData.w, 0.5 - aPosition.y * 0.5));
  vColor4 = aTint;
  gl_Position = uProj * uView * model() * vec4(aPosition, 1.0);
}
