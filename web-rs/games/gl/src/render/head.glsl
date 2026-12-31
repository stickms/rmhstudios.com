layout(std140) uniform Frame {
  mat4 uView, uProj;
  vec3 uEye; float uIsFlat;
  vec2 uScreen; float uExposure, uEnvLight;
  vec3 uFogColor; float uFogPad;
  vec4 uFog;
  vec4 uCut;
  vec4 uAmbient, uSky, uGround;
  vec4 uSunWay[4], uSunColor[4];
  vec4 uLampAt[8], uLampColor[8];
  vec4 uSpotAt[4], uSpotWay[4], uSpotColor[4], uSpotEdge[4];
  mat4 uShadowAt, uSpotShadowAt;
  vec4 uShadowHow, uSpotShadowHow;
};
#define PI 3.141592653589793
#define saturate(a) clamp(a, 0.0, 1.0)
