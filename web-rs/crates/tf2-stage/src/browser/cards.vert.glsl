layout(location = 0) in vec2 aCorner;
layout(location = 1) in vec3 aCenter;
layout(location = 2) in vec3 aRight;
layout(location = 3) in vec3 aUp;
layout(location = 4) in vec4 aTint;
layout(location = 5) in vec4 aUv0;
layout(location = 6) in vec4 aUv1;
layout(location = 7) in vec4 aUv2;
layout(location = 8) in vec4 aUv3;
layout(location = 9) in vec2 aBlend;
uniform mat4 uView, uProj;
uniform vec4 uPlace, uSize;
out vec4 vTint;
out vec2 vUv0, vUv1, vUv2, vUv3, vBlend;
out float vDepth;
vec2 sheet(vec4 box) { return vec2(mix(box.x, box.z, aCorner.x), mix(box.w, box.y, aCorner.y)); }
void main() {
  // The game's GammaToLinear, which is no sRGB curve.
  vTint = vec4(pow(aTint.rgb, vec3(2.2)), aTint.a);
  vBlend = aBlend;
  vUv0 = sheet(aUv0);
  vUv1 = sheet(aUv1);
  vUv2 = sheet(aUv2);
  vUv3 = sheet(aUv3);
  vec3 right = aRight, up = aUp, middle = aCenter * uPlace.w + uPlace.xyz;
#ifdef SIZE_LIMITS
  // spritecard_vsxx.fxc: the least and most of a sprite's size, and where it fades out, are parts of how far it is.
  float away = length((uView * vec4(middle, 1.0)).xyz);
  float radius = length(aUp) * uPlace.w;
  float size = max(radius, uSize.x * away);
  if (size > uSize.w * away) { vTint = vec4(0.0); size = 0.0; }
  else if (size > uSize.z * away) vTint *= 1.0 - (size - uSize.z * away) / max(1e-6, (uSize.w - uSize.z) * away);
  size = min(size, uSize.y * away);
  float grow = radius > 1e-9 ? size / radius : 0.0;
  right *= grow;
  up *= grow;
#endif
  vec2 corner = aCorner * 2.0 - 1.0;
  vec4 seen = uView * vec4(middle + (corner.x * right + corner.y * up) * uPlace.w, 1.0);
  vDepth = -seen.z;
  gl_Position = uProj * seen;
}
