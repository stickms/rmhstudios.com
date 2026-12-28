/**
 * The pages on show, blurred, behind the open book. The blur is done once per turn on 1,440 pixels
 * (`lib/library/page-ambience.ts`) and the browser stretches the result, so nothing here costs a frame at rest. A turn
 * fades from one backdrop to the next; under Still it changes at once (reader.css).
 */
import { useEffect, useRef, useState } from 'react';
import { BACKDROP_SCALE, type Pixels } from '@/lib/library/page-ambience';

export function ReaderBackdrop({ backdrop }: { backdrop: Pixels }) {
  const layers = useRef<(HTMLCanvasElement | null)[]>([null, null]);
  const [front, setFront] = useState(0);
  const next = useRef(0);
  useEffect(() => {
    const canvas = layers.current[next.current];
    const ctx = canvas?.getContext('2d');
    const small = document.createElement('canvas');
    const pen = small.getContext('2d');
    if (!canvas || !ctx || !pen) return;
    small.width = backdrop.width;
    small.height = backdrop.height;
    const image = pen.createImageData(backdrop.width, backdrop.height);
    image.data.set(backdrop.data);
    pen.putImageData(image, 0, 0);
    canvas.width = backdrop.width * BACKDROP_SCALE;
    canvas.height = backdrop.height * BACKDROP_SCALE;
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(small, 0, 0, canvas.width, canvas.height);
    setFront(next.current);
    next.current = 1 - next.current;
  }, [backdrop]);
  return (
    <div className="lib-reader__backdrop" aria-hidden="true">
      {[0, 1].map((layer) => (
        <canvas
          key={layer}
          ref={(el) => {
            layers.current[layer] = el;
          }}
          data-front={layer === front || undefined}
        />
      ))}
    </div>
  );
}
