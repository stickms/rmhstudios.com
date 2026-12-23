/** Bundle the solo game into one folder: `node scripts/keelsong/preview.mjs <out-dir>`. */
import { build } from 'esbuild';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';

const out = process.argv[2];
if (!out) throw new Error('usage: node scripts/keelsong/preview.mjs <out-dir>');
await build({
  entryPoints: { game: 'features/keelsong/preview.tsx' },
  outdir: out,
  bundle: true,
  minify: true,
  format: 'iife',
  target: 'es2022',
  jsx: 'automatic',
  define: { 'process.env.NODE_ENV': '"production"' },
});
writeFileSync(
  join(out, 'index.html'),
  `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Keelsong demo</title>
<meta name="claude:search" content="Playable 3D demo of Keelsong, an original desert survival game on a dried-up sea floor. Walk or fly a moth-winged glider, cut glowing salt, and dodge the keelback, a giant burrowing predator that hunts by sound. Includes a field guide of the models. Browser game, survival sandbox.">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Familjen+Grotesk:wght@500;600;700&display=swap">
<link rel="stylesheet" href="game.css">
<style>html,body{margin:0;height:100%;background:#0c2129}#root{position:fixed;inset:0;--ks-font:"Familjen Grotesk",system-ui,sans-serif;--ks-display:"Familjen Grotesk",system-ui,sans-serif}</style>
</head>
<body>
<script>if(matchMedia("(prefers-reduced-motion: reduce)").matches)document.documentElement.dataset.jellyMotion="still"</script>
<div id="root"></div>
<script src="game.js"></script>
</body>
</html>
`,
);
