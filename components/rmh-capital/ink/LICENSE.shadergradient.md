# shadergradient and glsl-noise: licences

The live ink (`InkField.tsx`, `shaders.ts`, `glsl/noise.ts`) ports the "defaults" plane shader of shadergradient.

- Source: https://github.com/ruucm/shadergradient, branch `main`, package `packages/shadergradient`
  (`@shadergradient/react` 2.4.24), files `src/shaders/defaults/plane/vertex.glsl` and `fragment.glsl`, and the halo
  preset's geometry and camera (`src/presets.ts`, `src/ShaderGradient/Mesh/Geometry.tsx`). Taken on 2026-12-07.
- What we copied verbatim: the `cnoise` block (`mod289` to `cnoise`) in `glsl/noise.ts`.
- What we changed: the `MeshPhysicalMaterial` and `onBeforeCompile` route is replaced by a plain `ShaderMaterial`
  (`shaders.ts`) that keeps the displacement line and the colour mix; the colour mix's z term is clamped to 0..1; three
  colour uniforms replace the nine float uniforms; the looping, the environment lighting and the halftone grain are left
  out. Under the halo preset's ambient-only light the result matches upstream within 1.19/255 per channel on average.
- Licence evidence: `packages/shadergradient/package.json` declares `"license": "MIT"`, author ruucm; the README ends
  "MIT (c) ruucm, stone-skipper". The repository has no LICENSE file of its own, so the MIT text is reproduced here
  with the README's copyright line.

## shadergradient

MIT License

Copyright (c) ruucm, stone-skipper

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## glsl-noise (the `cnoise` function)

shadergradient takes `cnoise` from https://github.com/hughsk/glsl-noise (`classic/3d.glsl`), a packaging of
https://github.com/ashima/webgl-noise. Its notice: "Copyright (c) 2011 Stefan Gustavson. All rights reserved.
Distributed under the MIT license." Copyright (C) 2011 by Ashima Arts (simplex noise) and Copyright (C) 2011-2016 by
Stefan Gustavson (classic noise and others), under the same MIT terms as above.
