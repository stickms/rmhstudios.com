/**
 * The texture a war-painted weapon is drawn with, for a kit's script at a wear level and seed. Built in a
 * worker, so the preview keeps moving while it is drawn; `null` until it is ready (and when the kit has
 * not been synced), in which case the weapon keeps its own texture.
 */

import { useEffect, useRef, useState } from 'react';
import { CanvasTexture, SRGBColorSpace } from 'three';
import { renderWarPaint } from '@/lib/tf2-loadout/warpaint-client';

export function useWarPaintTexture(script: string | undefined, wear: number, seed: number): CanvasTexture | null {
  const [texture, setTexture] = useState<CanvasTexture | null>(null);

  // The script whose paint may be shown, or undefined once this is unmounted.
  const wanted = useRef<string | undefined>(undefined);

  useEffect(() => {
    if (!script) {
      setTexture(null);
      return undefined;
    }
    wanted.current = script;
    // Dragging the seed fires a lot of changes. The worker paints one at a time and keeps only the latest of those
    // waiting, so every paint that comes back is shown, also when the seed has moved on: the weapon follows the slider.
    void renderWarPaint(script, wear, seed).then((res) => {
      if (!res || wanted.current !== script) return;
      const canvas = document.createElement('canvas');
      canvas.width = res.w;
      canvas.height = res.h;
      canvas
        .getContext('2d')
        ?.putImageData(new ImageData(res.rgba as Uint8ClampedArray<ArrayBuffer>, res.w, res.h), 0, 0);
      const tex = new CanvasTexture(canvas);
      tex.colorSpace = SRGBColorSpace;
      tex.flipY = false; // glTF's UV origin is the top left, like the image
      tex.anisotropy = 4;
      setTexture(tex);
    });
    return () => {
      wanted.current = undefined;
    };
  }, [script, wear, seed]);

  useEffect(() => () => texture?.dispose(), [texture]);
  return texture;
}
