void main() {
  vec3 position = aPosition, normal = aNormal;
  vUv = aUv;
  vColor = aColor;
  vTint = aTint;
  vData = aData;
  gl_PointSize = 1.0;
//VERTEX
#ifdef SPRITE
  vec2 q = (mat3(aAt) * position).xy * vec2(length(uModel[0].xyz), length(uModel[1].xyz));
  vWorld = (uModel * vec4(aAt[3].xyz, 1.0)).xyz
    + vec3(uView[0].x, uView[1].x, uView[2].x) * q.x + vec3(uView[0].y, uView[1].y, uView[2].y) * q.y;
  vNormal = vec3(uView[0].z, uView[1].z, uView[2].z);
#else
  mat4 m = model();
  vWorld = (m * vec4(position, 1.0)).xyz;
  vec3 yz = cross(m[1].xyz, m[2].xyz);
  vNormal = mat3(yz, cross(m[2].xyz, m[0].xyz), cross(m[0].xyz, m[1].xyz)) * normal * sign(dot(m[0].xyz, yz));
#endif
//WORLD
  vTo = vWorld - uEye;
  vec4 seen = uView * vec4(vWorld, 1.0);
  vDepth = -seen.z;
  gl_Position = uProj * seen;
}
