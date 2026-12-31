layout(location = 0) in vec3 aPosition;
layout(location = 1) in vec3 aNormal;
layout(location = 2) in vec2 aUv;
layout(location = 3) in vec4 aColor;
layout(location = 4) in uvec4 aJoints;
layout(location = 5) in vec4 aWeights;
layout(location = 6) in mat4 aAt;
layout(location = 10) in vec4 aTint;
layout(location = 11) in vec4 aData;
uniform mat4 uModel;
#ifdef SKIN
uniform highp sampler2D uBones;
mat4 bone(uint i) {
  int x = int(i) * 4;
  return mat4(texelFetch(uBones, ivec2(x, 0), 0), texelFetch(uBones, ivec2(x + 1, 0), 0),
    texelFetch(uBones, ivec2(x + 2, 0), 0), texelFetch(uBones, ivec2(x + 3, 0), 0));
}
#endif
mat4 model() {
#if defined(SKIN)
  return bone(aJoints.x) * aWeights.x + bone(aJoints.y) * aWeights.y + bone(aJoints.z) * aWeights.z
    + bone(aJoints.w) * aWeights.w;
#elif defined(MANY)
  return uModel * aAt;
#else
  return uModel;
#endif
}
