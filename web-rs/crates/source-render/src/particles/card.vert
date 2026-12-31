uniform vec4 uSize;
out vec4 vCard;
out vec2 vUv0, vUv1, vUv2, vUv3, vBlend;
// The instance's matrix holds the card: in its columns' last places, and in the third column, are the other places in
// the picture, two to a number.
vec2 two(float both) { float first = floor(both / 4096.0); return vec2(first, both - first * 4096.0) / 4095.0; }
vec2 sheet(vec4 box) { vec2 at = aPosition.xy * 0.5 + 0.5; return vec2(mix(box.x, box.z, at.x), mix(box.w, box.y, at.y)); }
void main() {
  // The game's GammaToLinear, which is no sRGB curve.
  vCard = vec4(pow(max(aTint.rgb, 0.0), vec3(2.2)), aTint.a);
  vBlend = two(aAt[3].w);
  vUv0 = sheet(aData);
  vUv1 = sheet(vec4(two(aAt[0].w), two(aAt[1].w)));
  vUv2 = sheet(vec4(two(aAt[2].x), two(aAt[2].y)));
  vUv3 = sheet(vec4(two(aAt[2].z), two(aAt[2].w)));
  vec3 right = aAt[0].xyz, up = aAt[1].xyz, middle = aAt[3].xyz;
#ifdef SIZE_LIMITS
  // spritecard_vsxx.fxc: the least and most of a sprite's size, and where it fades out, are parts of how far it is.
  float away = length((uView * uModel * vec4(middle, 1.0)).xyz);
  float radius = length(up);
  float size = max(radius, uSize.x * away);
  if (size > uSize.w * away) { vCard = vec4(0.0); size = 0.0; }
  else if (size > uSize.z * away) vCard *= 1.0 - (size - uSize.z * away) / max(1e-6, (uSize.w - uSize.z) * away);
  size = min(size, uSize.y * away);
  float grow = radius > 1e-9 ? size / radius : 0.0;
  right *= grow;
  up *= grow;
#endif
  vec3 at = middle + aPosition.x * right + aPosition.y * up;
  gl_Position = uProj * uView * uModel * vec4(at, 1.0);
}
