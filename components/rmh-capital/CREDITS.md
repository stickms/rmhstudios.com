# RMH Capital: credits

Code and pictures brought in from elsewhere, each with its licence. One row per source.

| What | Source | Author | Licence | Taken | Changes |
| ---- | ------ | ------ | ------- | ----- | ------- |
| Liquid-glass displacement map and filter chain (`glass/displacement.ts`, `glass/runtime.ts`) | [shuding/liquid-glass](https://github.com/shuding/liquid-glass) `liquid-glass.js`; aberration passes after [rdev/liquid-glass-react](https://github.com/rdev/liquid-glass-react) | Shu Ding; Max Rovensky | MIT (notices in `glass/LICENSE-liquid-glass.md`) | 2026-12-07 | Technique and parts of the code: edge-only convex squircle bezel, per-corner radii, edge-only bars, size-bucketed cache, frost inside the filter; no file copied whole |
| Shader ink: the "defaults" plane shader and halo preset (`ink/shaders.ts`, `ink/InkField.tsx`), with `cnoise` copied verbatim (`ink/glsl/noise.ts`) | [ruucm/shadergradient](https://github.com/ruucm/shadergradient) `packages/shadergradient/src/shaders/defaults/plane/`; `cnoise` from [hughsk/glsl-noise](https://github.com/hughsk/glsl-noise) (after [ashima/webgl-noise](https://github.com/ashima/webgl-noise)) | ruucm, stone-skipper; Stefan Gustavson, Ashima Arts | MIT (notices in `ink/LICENSE.shadergradient.md`) | 2026-12-07 | MeshPhysicalMaterial route replaced by a ShaderMaterial; z clamped and scaled; colour uniforms as vec3; no loop, env light or halftone grain; our palette from the site tokens |
