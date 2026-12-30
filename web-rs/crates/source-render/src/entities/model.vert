precision highp float;
layout(location = 0) in vec3 aPosition;
layout(location = 1) in vec3 aNormal;
layout(location = 2) in vec2 aUv;
layout(location = 3) in uvec4 aJoints;
layout(location = 4) in vec4 aWeights;
uniform mat4 uModel;
uniform mat4 uView;
uniform mat4 uProjection;
uniform highp sampler2D uBones; // four texels a bone
uniform bool uSkinned;
out vec2 vUv;
out vec3 vNormalW;
out vec3 vWorldPos;
out vec3 vObjPos;
out float vDepth;

mat4 bone(uint i) {
  int y = int(i);
  return mat4(texelFetch(uBones, ivec2(0, y), 0), texelFetch(uBones, ivec2(1, y), 0),
              texelFetch(uBones, ivec2(2, y), 0), texelFetch(uBones, ivec2(3, y), 0));
}

void main() {
  mat4 m = uModel;
  if (uSkinned) {
    m = aWeights.x * bone(aJoints.x) + aWeights.y * bone(aJoints.y)
      + aWeights.z * bone(aJoints.z) + aWeights.w * bone(aJoints.w);
  }
  vUv = aUv;
  vObjPos = aPosition;
  vec4 wp = m * vec4(aPosition, 1.0);
  vWorldPos = wp.xyz;
  vNormalW = normalize(mat3(m) * aNormal);
  vec4 mv = uView * wp;
  vDepth = -mv.z;
  gl_Position = uProjection * mv;
}
