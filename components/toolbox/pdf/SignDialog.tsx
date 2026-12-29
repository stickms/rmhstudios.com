import { useEffect, useId, useRef, useState, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import pinyon from '@/app/fonts/vendor/@fontsource/pinyon-script/files/pinyon-script-latin-400-normal.woff2?url';
import { Button } from '@/components/ui/button';
import { ChoiceGroup } from '@/components/ui/choice-group';
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { boundsOf, type Point } from '@/lib/toolbox/pdf/geometry';
import { findInk } from '@/lib/toolbox/pdf/paper';
import { FieldError } from '@/components/toolbox/ToolFrame';
import { decodePicture } from '../convert/canvas-engine';
import { InkView } from './ItemView';

/** A signature drawn here stays lines, and any other is a picture that is clear around its ink. */
export type Signature = { strokes: Point[][]; color: string; width: number } | HTMLCanvasElement;

type How = 'draw' | 'type' | 'picture';
const INKS = { black: '#111111', blue: '#1a3fae' } as const;
const FAMILY = 'RMH PDF Signature';
const PAD = { width: 400, height: 150 };

/** `canvas` with everything outside its ink cut away. */
function trimmed(canvas: HTMLCanvasElement): HTMLCanvasElement | null {
  const { width, height } = canvas;
  const { data } = canvas.getContext('2d')!.getImageData(0, 0, width, height);
  const seen: Point[] = [];
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) if (data[(y * width + x) * 4 + 3]! > 100) seen.push({ x, y });
  if (!seen.length) return null;
  // Too many to spread into Math.min.
  const edge = seen.reduce((b, p) => ({ l: Math.min(b.l, p.x), t: Math.min(b.t, p.y), r: Math.max(b.r, p.x), b: Math.max(b.b, p.y) }), { l: width, t: height, r: 0, b: 0 });
  const out = document.createElement('canvas');
  out.width = edge.r - edge.l + 5;
  out.height = edge.b - edge.t + 5;
  out.getContext('2d')!.drawImage(canvas, 2 - edge.l, 2 - edge.t);
  return out;
}

async function typed(text: string, color: string): Promise<HTMLCanvasElement | null> {
  await document.fonts.load(`200px "${FAMILY}"`, text);
  const canvas = document.createElement('canvas');
  const ctx = canvas.getContext('2d')!;
  const font = `200px "${FAMILY}", cursive`;
  ctx.font = font;
  canvas.width = Math.min(8000, Math.ceil(ctx.measureText(text).width) + 300);
  canvas.height = 500;
  ctx.font = font;
  ctx.fillStyle = color;
  ctx.fillText(text, 150, 300);
  return trimmed(canvas);
}

/** The ink of a photo of a signature, without its paper. */
async function lifted(file: File): Promise<HTMLCanvasElement | null> {
  const { source, size } = await decodePicture(file);
  const k = Math.min(1, 1600 / Math.max(size.width, size.height));
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(size.width * k));
  canvas.height = Math.max(1, Math.round(size.height * k));
  const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
  ctx.fillStyle = '#fff';
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.drawImage(source, 0, 0, canvas.width, canvas.height);
  if ('close' in source) source.close();
  const image = ctx.getImageData(0, 0, canvas.width, canvas.height);
  const ink = findInk({ width: canvas.width, height: canvas.height, data: image.data });
  if (!ink) return null;
  // Faint marks are the paper's own.
  ink.cover.forEach((c, i) => (image.data[i * 4 + 3] = c < 0.25 ? 0 : c * 255));
  ctx.putImageData(image, 0, 0);
  return trimmed(canvas);
}

export function SignDialog({ open, onClose, onSign }: { open: boolean; onClose: () => void; onSign: (signature: Signature) => void }) {
  const { t } = useTranslation('toolbox');
  const id = useId();
  const [how, setHow] = useState<How>('draw');
  const [ink, setInk] = useState<keyof typeof INKS>('black');
  const [strokes, setStrokes] = useState<Point[][]>([]);
  const [name, setName] = useState('');
  const [unread, setUnread] = useState(false);
  const pad = useRef<SVGSVGElement>(null);
  const drawing = useRef(false);

  useEffect(() => {
    if (!open || [...document.fonts].some((f) => f.family.replaceAll('"', '') === FAMILY)) return;
    document.fonts.add(new FontFace(FAMILY, `url(${pinyon})`));
  }, [open]);

  const at = (e: { clientX: number; clientY: number }): Point => {
    const box = pad.current!.getBoundingClientRect();
    return { x: ((e.clientX - box.x) / box.width) * PAD.width, y: ((e.clientY - box.y) / box.height) * PAD.height };
  };
  const draw = (e: PointerEvent) => {
    if (!drawing.current) return;
    const more = (e.nativeEvent.getCoalescedEvents?.() ?? []).map(at);
    setStrokes((all) => [...all.slice(0, -1), [...all.at(-1)!, ...(more.length ? more : [at(e)])]]);
  };

  const finish = (signature: Signature | null) => {
    if (!signature) return setUnread(true);
    setStrokes([]);
    setUnread(false);
    onSign(signature);
  };
  const color = INKS[ink];
  const box = boundsOf(strokes.length ? strokes.flat() : [{ x: 0, y: 0 }]);
  const ready = how === 'draw' ? box.width + box.height > 10 : how === 'type' && name.trim() !== '';

  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t('pdf-sign-title', { defaultValue: 'Add a signature' })}</DialogTitle>
        </DialogHeader>
        <div className="flex flex-col gap-4">
          <ChoiceGroup<How>
            aria-label={t('pdf-sign-how', { defaultValue: 'How to sign' })}
            value={how}
            onChange={setHow}
            options={[
              { value: 'draw', label: t('pdf-sign-draw', { defaultValue: 'Draw' }) },
              { value: 'type', label: t('pdf-sign-type', { defaultValue: 'Type' }) },
              { value: 'picture', label: t('pdf-sign-picture', { defaultValue: 'Photo' }) },
            ]}
          />
          {how === 'draw' && (
            <svg
              ref={pad}
              role="img"
              aria-label={t('pdf-sign-pad', { defaultValue: 'Signing area' })}
              data-gesture=""
              viewBox={`0 0 ${PAD.width} ${PAD.height}`}
              className="w-full cursor-crosshair touch-none rounded-site border border-site-edge pdf-sheet select-none"
              onPointerDown={(e) => {
                if (!e.isPrimary || e.button !== 0) return;
                e.currentTarget.setPointerCapture(e.pointerId);
                drawing.current = true;
                const p = at(e);
                setStrokes((all) => [...all, [p]]);
              }}
              onPointerMove={draw}
              onPointerUp={() => (drawing.current = false)}
              onPointerCancel={() => (drawing.current = false)}
            >
              <line x1={24} x2={PAD.width - 24} y1={112} y2={112} stroke="#9aa0a8" strokeWidth={1} />
              <InkView item={{ shape: 'pen', strokes, color, width: 2.5 }} />
            </svg>
          )}
          {how === 'type' && (
            <div className="flex flex-col gap-2">
              <Label htmlFor={id}>{t('pdf-sign-name', { defaultValue: 'Your name' })}</Label>
              <Input id={id} value={name} maxLength={80} autoComplete="name" onChange={(e) => setName(e.target.value)} />
              <p aria-hidden dir="auto" className="min-h-20 overflow-hidden rounded-site border border-site-edge pdf-sheet px-4 py-2 text-4xl leading-relaxed" style={{ fontFamily: `"${FAMILY}", cursive`, color }}>
                {name}
              </p>
            </div>
          )}
          {how === 'picture' && (
            <div className="flex flex-col gap-2">
              <Label htmlFor={id}>{t('pdf-sign-photo', { defaultValue: 'A photo of your signature on plain paper' })}</Label>
              <Input
                id={id}
                type="file"
                accept="image/*,.heic,.heif"
                onChange={(e) => {
                  const file = e.target.files?.[0];
                  e.target.value = '';
                  if (file) void lifted(file).then(finish, () => setUnread(true));
                }}
              />
              {unread && <FieldError>{t('pdf-sign-none', { defaultValue: 'No signature was found in that picture. Try one with dark ink on white paper.' })}</FieldError>}
            </div>
          )}
          {how !== 'picture' && (
            <ChoiceGroup<keyof typeof INKS>
              aria-label={t('pdf-sign-ink', { defaultValue: 'Ink' })}
              value={ink}
              onChange={setInk}
              options={[
                { value: 'black', label: t('pdf-ink-black', { defaultValue: 'Black' }) },
                { value: 'blue', label: t('pdf-ink-blue', { defaultValue: 'Blue' }) },
              ]}
            />
          )}
          <p className="t-meta">{t('pdf-sign-note', { defaultValue: 'This adds a picture of your signature. It is not a certificate signature.' })}</p>
        </div>
        {how !== 'picture' && (
          <DialogFooter>
            {how === 'draw' && (
              <Button disabled={!strokes.length} onClick={() => setStrokes([])}>
                {t('pdf-sign-clear', { defaultValue: 'Clear' })}
              </Button>
            )}
            <Button variant="primary" disabled={!ready} onClick={() => (how === 'draw' ? finish({ strokes, color, width: 2.5 }) : void typed(name.trim(), color).then(finish))}>
              {t('pdf-sign-add', { defaultValue: 'Add to page' })}
            </Button>
          </DialogFooter>
        )}
      </DialogContent>
    </Dialog>
  );
}
