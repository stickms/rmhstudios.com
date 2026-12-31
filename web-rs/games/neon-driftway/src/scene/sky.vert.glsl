out vec3 vDirection;
void main() {
  vDirection = normalize(aPosition);
  gl_Position = uProj * uView * model() * vec4(aPosition, 1.0);
}
