import { useState, useEffect, useCallback, useId, useRef } from'react';
import * as DialogPrimitive from '@/components/ui/dialog-primitive';
import { DialogTitle } from '@/components/ui/dialog';
import { X, ChevronLeft, ChevronRight } from'lucide-react';
import { useTranslation } from'react-i18next';
import { BlurImage } from'@/components/ui/BlurImage';
import { knownSize, rememberSize } from'@/lib/image-aspect';
import { runLiquidOpen, liquidVTName } from'@/lib/view-transition';
import { AltChip } from './AltChip';
import { IconButton } from '@/components/ui/icon-button';

interface PostImageGridProps {
 urls: string[];
 /** Per-image alt text, aligned by index with `urls`(may be shorter/empty). */
 alts?: string[];
 className?: string;
 /** When set, tags the first image with this `view-transition-name`so it can
 * morph between the feed card and the post detail (see lib/view-transition). */
 heroName?: string;
 /**
 * Treat the FIRST image as the page's LCP candidate (eager, `fetchpriority=
 * high`, no blur-up). Opt-in and off everywhere by default: this grid also
 * renders inside feed cards, group chats and announcement lists, where a
 * prioritised image would be one of many and would take bandwidth from
 * whatever the real LCP element is. Only a page showing a SINGLE post should
 * pass it.
 */
 priority?: boolean;
 /**
 * Draw the visual ALT chip on described images (default). A message row turns it
 * off because it renders its own ALT button, which names itself and shows the text.
 */
 altChip?: boolean;
}

// A lone image is capped at this share of the viewport height, matching the
// pre-reservation layout. Baked into the reserved box so tall images don't
// dominate the column.
const SINGLE_MAX_VH = 80;

export function PostImageGrid({
 urls,
 alts,
 className ='',
 heroName,
 priority = false,
 altChip = true,
}: PostImageGridProps) {
 const [lightboxIndex, setLightboxIndex] = useState<number | null>(null);
 // §5.48: liquidly expand the clicked thumbnail into the lightbox (same-document
 // VT). Names are unique per (grid instance, index) and set only at open time.
 const vtBase = useId();
 const imgVTName = (i: number) => liquidVTName('img', `${vtBase}-${i}`);

 if (!urls || urls.length === 0) return null;

 const single = urls.length === 1;

 return (
 <>
 <div className={`grid gap-1 ${single ?'grid-cols-1':'grid-cols-2'} ${className}`}>
 {urls.map((url, i) => (
 <GridImage
 key={url}
 url={url}
 alt={alts?.[i]?.trim() || undefined}
 single={single}
 heroName={i === 0 ? heroName : undefined}
 // Only the first tile — a second priority image would halve the
 // bandwidth advantage this one was granted.
 priority={priority && i === 0}
 altChip={altChip}
 onOpen={(el) => runLiquidOpen(el, imgVTName(i), () => setLightboxIndex(i))}
 />
 ))}
 </div>

 {lightboxIndex !== null && (
 <Lightbox
 urls={urls}
 alts={alts}
 index={lightboxIndex}
 vtName={imgVTName(lightboxIndex)}
 onIndexChange={setLightboxIndex}
 onClose={() => setLightboxIndex(null)}
 />
 )}
 </>
 );
}

function GridImage({
 url,
 alt,
 single,
 heroName,
 priority = false,
 altChip = true,
 onOpen,
}: {
 url: string;
 alt?: string;
 single: boolean;
 heroName?: string;
 priority?: boolean;
 altChip?: boolean;
 onOpen: (el: HTMLElement) => void;
}) {
 const { t } = useTranslation('feed');
 // When the author described the image, use that as both the image alt and the
 // button's accessible name; otherwise fall back to a generic"Open image".
 const openLabel = alt
 ? t('open-image-described', { alt, defaultValue:'Open image: {{alt}}'})
 : t('open-image', { defaultValue:'Open image'});
 // Start from any size we already know (URL-tagged or measured earlier), and
 // learn it on load for legacy images so later renders reserve space too.
 const [size, setSize] = useState(() => knownSize(url));
 const onNaturalSize = useCallback(
 (w: number, h: number) => {
 rememberSize(url, w, h);
 setSize((prev) => prev ?? { width: w, height: h });
 },
 [url],
 );

 const vt = heroName ? { viewTransitionName: heroName } : undefined;

 // Multi-image cells are always square, so they already reserve their space.
 if (!single) {
 return (
 // ui-handrolled-ok: the whole picture is the button (an image tile); no primitive wraps media
 <button
 type="button"
 onClick={(e) => {
 e.stopPropagation();
 onOpen(e.currentTarget);
 }}
 style={vt}
 className="group relative block aspect-square overflow-hidden rounded-site-sm"
 aria-label={openLabel}
 >
 <BlurImage
 src={url}
 alt={alt ??''}
 fit="cover"
 width={640}
 aspectRatio={1}
 sizes="(max-width: 640px) 50vw, 300px"
 className="h-full w-full"
 // transition-transform stays: it replaces BlurImage's opacity transition, so a tile appears without a fade.
 imgClassName="transition-transform duration-site"
 priority={priority}
 />
 {altChip && <AltChip alt={alt} />}
 </button>
 );
 }

 // Single image, size known: reserve an exact box (capped at 80vh and the
 // image's own width so small images aren't upscaled) → zero layout shift.
 if (size) {
 const ratio = size.width / size.height;
 return (
 // ui-handrolled-ok: the whole picture is the button (an image tile); no primitive wraps media
 <button
 type="button"
 onClick={(e) => {
 e.stopPropagation();
 onOpen(e.currentTarget);
 }}
 style={{ ...vt, maxWidth: `min(100%, ${size.width}px, calc(${SINGLE_MAX_VH}vh * ${ratio}))`}}
 className="group relative mx-auto block w-full overflow-hidden rounded-site-sm"
 aria-label={openLabel}
 >
 <BlurImage
 src={url}
 alt={alt ??''}
 fit="cover"
 width={1024}
 aspectRatio={ratio}
 sizes="(max-width: 640px) 100vw, 600px"
 className="w-full"
 priority={priority}
 />
 {altChip && <AltChip alt={alt} />}
 </button>
 );
 }

 // Single image, size unknown (legacy): render at natural size as before, but
 // learn the size on load so subsequent renders take the reserved path above.
 return (
 // ui-handrolled-ok: the whole picture is the button (an image tile); no primitive wraps media
 <button
 type="button"
 onClick={(e) => {
 e.stopPropagation();
 onOpen(e.currentTarget);
 }}
 style={vt}
 className="group relative block overflow-hidden rounded-site-sm"
 aria-label={t('open-image', { defaultValue:'Open image'})}
 >
 <BlurImage
 src={url}
 alt={alt ??''}
 fit="contain"
 width={1024}
 sizes="(max-width: 640px) 100vw, 600px"
 className="mx-auto block w-fit max-w-full rounded-site-sm"
 imgClassName="max-h-[80vh] max-w-full"
 onNaturalSize={onNaturalSize}
 priority={priority}
 />
 {altChip && <AltChip alt={alt} />}
 </button>
 );
}

interface LightboxProps {
 urls: string[];
 alts?: string[];
 index: number;
 /** Shared-element name for the currently-shown image (the open-morph target). */
 vtName?: string;
 onIndexChange: (i: number) => void;
 onClose: () => void;
}

export function Lightbox({ urls, alts, index, vtName, onIndexChange, onClose }: LightboxProps) {
 const { t } = useTranslation('feed');
 const hasMultiple = urls.length > 1;

 const prev = useCallback(() => {
 onIndexChange((index - 1 + urls.length) % urls.length);
 }, [index, urls.length, onIndexChange]);

 const next = useCallback(() => {
 onIndexChange((index + 1) % urls.length);
 }, [index, urls.length, onIndexChange]);

 const overlayRef = useRef<HTMLDivElement | null>(null);

 // Escape / arrow keys, background-scroll blocking, and the focus trap.
 //
 // Background scroll is blocked from the OVERLAY (wheel with `passive: false`
 // plus the overlay's `touch-action` below), NOT with a document scroll-lock. This
 // matches RadialHub: `overflow: hidden` on the body clips the document to the
 // visual viewport, which on iOS strips the content that scrolls under Safari's
 // floating bottom bar and leaves a stray band of bare page background there.
 // On desktop it also collapses the scrollbar, shifting the whole page sideways
 // as the lightbox opens and back again as it closes.
 useEffect(() => {
 const overlay = overlayRef.current;
 // The lightbox is a modal, so keep Tab inside it — otherwise focus walks the
 // page behind a fully-opaque overlay with nothing visible to follow it.
 const focusables = () =>
 Array.from(
 overlay?.querySelectorAll<HTMLElement>('button, [href], [tabindex]:not([tabindex="-1"])') ??
 [],
 ).filter((el) => !el.hasAttribute('disabled'));
 const onKey = (e: KeyboardEvent) => {
 // Escape is Radix's (DialogPrimitive.Content below).
 if (e.key ==='ArrowLeft'&& hasMultiple) prev();
 else if (e.key ==='ArrowRight'&& hasMultiple) next();
 else if (e.key ==='Tab') {
 const items = focusables();
 if (items.length === 0) return;
 const first = items[0];
 const last = items[items.length - 1];
 const active = document.activeElement as HTMLElement | null;
 if (e.shiftKey && (active === first || !overlay?.contains(active))) {
 e.preventDefault();
 last.focus();
 } else if (!e.shiftKey && active === last) {
 e.preventDefault();
 first.focus();
 }
 }
 };
 const onWheel = (e: WheelEvent) => {
 if (e.cancelable) e.preventDefault();
 };
 window.addEventListener('keydown', onKey);
 overlay?.addEventListener('wheel', onWheel, { passive: false });
 return () => {
 window.removeEventListener('keydown', onKey);
 overlay?.removeEventListener('wheel', onWheel);
 };
 }, [onClose, prev, next, hasMultiple]);

 // Move focus into the lightbox on open and hand it back to whatever opened it
 // on close, so keyboard users are not dropped at the top of the document.
 useEffect(() => {
 const opener = document.activeElement as HTMLElement | null;
 overlayRef.current?.focus();
 return () => opener?.focus?.();
 }, []);

 return (
 <DialogPrimitive.Root open modal={false} onOpenChange={(o) => !o && onClose()}>
 <DialogPrimitive.Portal>
 <DialogPrimitive.Content
 ref={overlayRef}
 aria-describedby={undefined}
 tabIndex={-1}
 // The lightbox keeps its own focus hand-off, Tab trap and wheel block (effects
 // above) and deliberately no document scroll-lock, so Radix's are off.
 onOpenAutoFocus={(e) => e.preventDefault()}
 onCloseAutoFocus={(e) => e.preventDefault()}
 // `touch-pinch-zoom` blocks the one-finger pan that would scroll the page
 // behind the overlay while still allowing the two-finger zoom a photo viewer
 // should support (plain `touch-none` would take that away too).
 className="fixed inset-0 z-100 flex touch-pinch-zoom items-center justify-center bg-site-media-veil p-4 outline-none"
 onClick={(e) => {
 e.stopPropagation();
 onClose();
 }}
 >
 <DialogTitle className="sr-only">
 {t('image-viewer', { defaultValue:'Image viewer'})}
 </DialogTitle>
 <IconButton icon={X} label={t('close', { defaultValue:'Close'})} onClick={onClose} variant="ghost" size="icon" showTooltip={false} className="absolute right-4 top-4 rounded-full bg-site-media-scrim [&_svg]:size-6 text-site-media-ink/90 transition-colors hover:bg-site-media-scrim-hover hover:text-site-media-ink" />

 {hasMultiple && (
 <>
 <IconButton icon={ChevronLeft} label={t('previous-image', { defaultValue:'Previous image'})} onClick={(e) => {
 e.stopPropagation();
 prev();
 }} variant="ghost" size="icon" showTooltip={false} className="absolute left-4 top-1/2 -translate-y-1/2 rounded-full bg-site-media-scrim [&_svg]:size-7 text-site-media-ink/90 transition-colors hover:bg-site-media-scrim-hover hover:text-site-media-ink" />
 <IconButton icon={ChevronRight} label={t('next-image', { defaultValue:'Next image'})} onClick={(e) => {
 e.stopPropagation();
 next();
 }} variant="ghost" size="icon" showTooltip={false} className="absolute right-4 top-1/2 -translate-y-1/2 rounded-full bg-site-media-scrim [&_svg]:size-7 text-site-media-ink/90 transition-colors hover:bg-site-media-scrim-hover hover:text-site-media-ink" />
 </>
 )}

 <BlurImage
 key={urls[index]}
 src={urls[index]}
 alt={alts?.[index]?.trim() ||''}
 fit="contain"
 width={1600}
 quality={85}
 sizes="100vw"
 loading="eager"
 className="max-h-full max-w-full rounded-site-sm"
 imgClassName="max-h-[90vh] max-w-full"
 style={vtName ? { viewTransitionName: vtName } : undefined}
 onClick={(e) => e.stopPropagation()}
 />

 {hasMultiple && (
 <div className="absolute bottom-4 left-1/2 -translate-x-1/2 rounded-full bg-site-media-scrim px-3 py-1 text-sm text-site-media-ink/90">
 {index + 1} / {urls.length}
 </div>
 )}
 </DialogPrimitive.Content>
 </DialogPrimitive.Portal>
 </DialogPrimitive.Root>
 );
}
