import { useEffect, useRef, useState, type CSSProperties, type PointerEvent as ReactPointerEvent } from 'react';
import { RotateCcw } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { LabeledSelect, NumberField } from '@/components/toolbox/fields';
import {
  CROP_ASPECTS,
  FULL_CROP,
  clampCrop,
  cropPixels,
  dragCrop,
  fitAspect,
  isFullCrop,
  type Crop,
  type CropAspectId,
  type CropHandle,
} from '@/lib/toolbox/convert/crop';
import type { InputKind } from '@/lib/toolbox/convert/formats';

const CORNERS: { handle: Exclude<CropHandle, 'move'>; style: CSSProperties; cursor: string }[] = [
  { handle: 'nw', style: { left: 0, top: 0 }, cursor: 'nwse-resize' },
  { handle: 'ne', style: { left: '100%', top: 0 }, cursor: 'nesw-resize' },
  { handle: 'sw', style: { left: 0, top: '100%' }, cursor: 'nesw-resize' },
  { handle: 'se', style: { left: '100%', top: '100%' }, cursor: 'nwse-resize' },
];

/**
 * Choosing the part of a picture, GIF or video to keep: the file is shown with a box over it, dragged to move and by
 * its corners to resize, held to a shape when one is chosen. The same box is four number fields in pixels, so it can be
 * set exactly and from the keyboard. A video shows one frame; the crop holds for all of it.
 *
 * The box is drawn on the picture, not the page, so its colours are fixed rather than themed: a white edge with a dark
 * hairline and a dark veil over what is cut away read on any photo.
 */
export function CropEditor({
  file,
  kind,
  value,
  onChange,
}: {
  file: File;
  kind: InputKind;
  value: Crop | null;
  onChange: (crop: Crop | null) => void;
}) {
  const { t } = useTranslation('toolbox');
  const [url, setUrl] = useState<string | null>(null);
  const [size, setSize] = useState<{ width: number; height: number } | null>(null);
  const [unreadable, setUnreadable] = useState(false);
  const [aspectId, setAspectId] = useState<CropAspectId>('free');
  const frame = useRef<HTMLDivElement>(null);
  const drag = useRef<{ handle: CropHandle; x: number; y: number; start: Crop } | null>(null);
  const crop = value ?? FULL_CROP;

  useEffect(() => {
    const next = URL.createObjectURL(file);
    setUrl(next);
    setSize(null);
    setUnreadable(false);
    return () => URL.revokeObjectURL(next);
  }, [file]);

  const aspect = size ? size.width / size.height : 1;
  const preset = CROP_ASPECTS.find((a) => a.id === aspectId)!;
  const ratio = aspectId === 'original' ? aspect : preset.ratio;
  const commit = (next: Crop) => onChange(isFullCrop(next) ? null : clampCrop(next));

  const onPointerDown = (handle: CropHandle) => (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    frame.current?.setPointerCapture(event.pointerId);
    drag.current = { handle, x: event.clientX, y: event.clientY, start: crop };
  };
  const onPointerMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    const box = frame.current?.getBoundingClientRect();
    if (!d || !box || box.width === 0 || box.height === 0) return;
    const dx = (event.clientX - d.x) / box.width;
    const dy = (event.clientY - d.y) / box.height;
    commit(dragCrop(d.start, d.handle, dx, dy, ratio, aspect));
  };
  const onPointerUp = (event: ReactPointerEvent<HTMLDivElement>) => {
    drag.current = null;
    if (frame.current?.hasPointerCapture(event.pointerId)) frame.current.releasePointerCapture(event.pointerId);
  };

  const chooseAspect = (id: CropAspectId) => {
    setAspectId(id);
    const next = CROP_ASPECTS.find((a) => a.id === id)!;
    const r = id === 'original' ? aspect : next.ratio;
    // A shape starts as the largest box of that shape, centred, so the choice shows at once.
    if (r) commit(fitAspect(FULL_CROP, r, aspect));
  };

  const px = size ? cropPixels(crop, size.width, size.height) : null;
  const aspectLabel = (id: CropAspectId) =>
    id === 'free'
      ? t('fc-crop-aspect-free', { defaultValue: 'Free' })
      : id === 'original'
        ? t('fc-crop-aspect-original', { defaultValue: 'Original shape' })
        : id;

  return (
    <div className="flex flex-col gap-4">
      {url && !unreadable && (
        // The frame is laid out left to right in every language: it is the picture's own coordinates.
        <div dir="ltr" className="relative w-fit max-w-full self-start overflow-hidden rounded-site">
          {kind === 'video' ? (
            <video
              src={url}
              muted
              playsInline
              preload="auto"
              className="block max-h-[60vh] max-w-full"
              aria-label={t('fc-crop-preview-video', { defaultValue: 'A frame of the video being cropped' })}
              onLoadedMetadata={(e) => {
                const v = e.currentTarget;
                if (v.videoWidth && v.videoHeight) setSize({ width: v.videoWidth, height: v.videoHeight });
                else setUnreadable(true);
                // The first frame is often black; show one a moment in.
                if (Number.isFinite(v.duration)) v.currentTime = Math.min(1, v.duration / 2);
              }}
              onError={() => setUnreadable(true)}
            />
          ) : (
            <img
              src={url}
              alt={t('fc-crop-preview', { defaultValue: 'The picture being cropped' })}
              className="block max-h-[60vh] max-w-full"
              draggable={false}
              onLoad={(e) => setSize({ width: e.currentTarget.naturalWidth, height: e.currentTarget.naturalHeight })}
              onError={() => setUnreadable(true)}
            />
          )}
          {size && (
            <div
              ref={frame}
              className="absolute inset-0 touch-none select-none"
              onPointerMove={onPointerMove}
              onPointerUp={onPointerUp}
              onPointerCancel={onPointerUp}
            >
              <div
                className="absolute cursor-move"
                onPointerDown={onPointerDown('move')}
                style={{
                  left: `${crop.x * 100}%`,
                  top: `${crop.y * 100}%`,
                  width: `${crop.w * 100}%`,
                  height: `${crop.h * 100}%`,
                  outline: '2px solid rgb(255 255 255)',
                  boxShadow: '0 0 0 1px rgb(0 0 0 / 0.6), 0 0 0 9999px rgb(0 0 0 / 0.55)',
                }}
              >
                {CORNERS.map(({ handle, style, cursor }) => (
                  // A 44px target around a 14px square on the corner.
                  <div
                    key={handle}
                    className="absolute flex size-11 -translate-x-1/2 -translate-y-1/2 items-center justify-center"
                    style={{ ...style, cursor }}
                    onPointerDown={onPointerDown(handle)}
                  >
                    <span
                      aria-hidden
                      className="block size-3.5"
                      style={{ background: 'rgb(255 255 255)', boxShadow: '0 0 0 1px rgb(0 0 0 / 0.7)' }}
                    />
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      )}
      {unreadable && (
        <p className="t-body text-site-text-muted">
          {t('fc-crop-unreadable', { defaultValue: 'This browser cannot show this file, so it cannot be cropped here. Convert it to MP4 first, then crop that.' })}
        </p>
      )}

      {size && px && (
        <>
          <div className="grid grid-cols-2 items-end gap-3 sm:grid-cols-[minmax(0,12rem)_auto]">
            <LabeledSelect
              label={t('fc-crop-aspect', { defaultValue: 'Shape' })}
              value={aspectId}
              onChange={chooseAspect}
              options={CROP_ASPECTS.map((a) => ({ value: a.id, label: aspectLabel(a.id) }))}
            />
            <Button variant="ghost" size="sm" className="justify-self-start" onClick={() => { setAspectId('free'); onChange(null); }} disabled={value == null}>
              <RotateCcw aria-hidden />
              {t('fc-crop-reset', { defaultValue: 'Keep the whole frame' })}
            </Button>
          </div>
          <PixelFields crop={crop} size={size} ratio={ratio} onChange={commit} />
          <p className="t-body text-site-text-muted" aria-live="polite">
            {isFullCrop(value)
              ? t('fc-crop-none', { defaultValue: 'Keeps the whole frame, {{w}} × {{h}} pixels. Drag the box or its corners to crop.', w: size.width, h: size.height })
              : t('fc-crop-keeps', { defaultValue: 'Keeps {{w}} × {{h}} pixels of {{fw}} × {{fh}}.', w: px.width, h: px.height, fw: size.width, fh: size.height })}
            {kind === 'video' || kind === 'animation' ? ` ${t('fc-crop-whole', { defaultValue: 'The crop holds for the whole clip.' })}` : ''}
          </p>
        </>
      )}
    </div>
  );
}

/** The crop as four numbers in pixels: the keyboard's way to set it, and the exact way. */
function PixelFields({
  crop,
  size,
  ratio,
  onChange,
}: {
  crop: Crop;
  size: { width: number; height: number };
  ratio: number | null;
  onChange: (crop: Crop) => void;
}) {
  const { t } = useTranslation('toolbox');
  const px = cropPixels(crop, size.width, size.height);
  const [text, setText] = useState({ width: String(px.width), height: String(px.height), x: String(px.x), y: String(px.y) });
  useEffect(() => {
    setText({ width: String(px.width), height: String(px.height), x: String(px.x), y: String(px.y) });
  }, [px.width, px.height, px.x, px.y]);

  const set = (field: keyof typeof text) => (value: string) => {
    setText((prev) => ({ ...prev, [field]: value }));
    const n = Number(value);
    if (value.trim() === '' || !Number.isFinite(n)) return;
    const next = { ...px, [field]: Math.round(n) };
    // With a shape chosen, a new width sets the height and the other way round.
    if (ratio && field === 'width') next.height = Math.round(next.width / ratio);
    if (ratio && field === 'height') next.width = Math.round(next.height * ratio);
    onChange({ x: next.x / size.width, y: next.y / size.height, w: next.width / size.width, h: next.height / size.height });
  };

  return (
    <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
      <NumberField label={t('fc-crop-width', { defaultValue: 'Width (px)' })} value={text.width} min={1} max={size.width} step="1" onChange={set('width')} />
      <NumberField label={t('fc-crop-height', { defaultValue: 'Height (px)' })} value={text.height} min={1} max={size.height} step="1" onChange={set('height')} />
      <NumberField label={t('fc-crop-left', { defaultValue: 'From the left (px)' })} value={text.x} min={0} max={size.width - 1} step="1" onChange={set('x')} />
      <NumberField label={t('fc-crop-top', { defaultValue: 'From the top (px)' })} value={text.y} min={0} max={size.height - 1} step="1" onChange={set('y')} />
    </div>
  );
}
