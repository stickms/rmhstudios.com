out vec2 vUv;
out vec3 vNormalW;
out vec3 vWorldPos;
out vec3 vObjPos;
out float vDepth;
void main() {
  mat4 m = model();
  vUv = aUv;
  vObjPos = aPosition;
  vec4 wp = m * vec4(aPosition, 1.0);
  vWorldPos = wp.xyz;
  vNormalW = normalize(mat3(m) * aNormal);
  vec4 mv = uView * wp;
  vDepth = -mv.z;
  gl_Position = uProj * mv;
}
