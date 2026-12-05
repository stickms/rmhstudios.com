/**
 * ColorPalette — a strip of colour swatches with a custom-colour picker popover.
 *
 * Used for both stroke colour and background colour selection in Minimalist Masterpiece.
 *
 * Steel: a swatch is flat. The chosen one is marked by a 2px ink border and a check (never by colour alone, A2), and
 * nothing scales or glows on hover (R5). The popover is an overlay (`surface-overlay`, the only raised surface) that
 * closes on Escape and gives focus back to the button that opened it.
 */

import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import { Check, Pipette } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { ColorPicker } from '@/components/ui/color-picker';
import { readableInk } from '@/lib/hsv-color';
import { cn } from '@/lib/utils';

interface ColorPaletteProps {
  colors: string[];
  selectedColor: string;
  onSelect: (color: string) => void;
  /** Swatch size class — defaults to 'w-8 h-8' */
  swatchSize?: string;
  /** Label to display before swatches */
  label?: string;
}

const SWATCH = 'hit-slop relative flex shrink-0 items-center justify-center rounded-full border';
const CHOSEN = 'border-2 border-site-text';

export default function ColorPalette({
  colors,
  selectedColor,
  onSelect,
  swatchSize = 'w-8 h-8',
  label,
}: ColorPaletteProps) {
  const { t } = useTranslation('c-rmhbox');
  const [showPicker, setShowPicker] = useState(false);
  const wrapRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const popoverRef = useRef<HTMLDivElement>(null);
  const popoverId = useId();
  // Where the popover sits, as an offset from its button's inline start: centred on the button, then pulled back inside
  // the viewport. A phone's palette can put the button at either edge, and a popover that runs off the screen hides the
  // hex field it exists to show.
  const [popoverLeft, setPopoverLeft] = useState(0);

  // Whether the current color is a custom (non-palette) color
  const isCustomColor = !colors.includes(selectedColor);
  const pickerSelected = showPicker || isCustomColor;

  useLayoutEffect(() => {
    const wrap = wrapRef.current;
    const pop = popoverRef.current;
    if (!showPicker || !wrap || !pop) return;
    const margin = 8;
    const button = wrap.getBoundingClientRect();
    const width = pop.offsetWidth;
    const centred = button.left + (button.width - width) / 2;
    const clamped = Math.max(margin, Math.min(centred, window.innerWidth - width - margin));
    setPopoverLeft(clamped - button.left);
  }, [showPicker]);

  // Close the picker on a press outside it, or on Escape (focus goes back to the button that opened it).
  useEffect(() => {
    if (!showPicker) return;
    function onPointerDown(e: PointerEvent) {
      if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) setShowPicker(false);
    }
    function onKeyDown(e: KeyboardEvent) {
      if (e.key !== 'Escape') return;
      e.stopPropagation();
      setShowPicker(false);
      triggerRef.current?.focus();
    }
    document.addEventListener('pointerdown', onPointerDown);
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('pointerdown', onPointerDown);
      document.removeEventListener('keydown', onKeyDown);
    };
  }, [showPicker]);

  return (
    <div className="flex items-center gap-2 flex-wrap justify-center">
      {label && <span className="text-xs text-app-text-muted">{label}</span>}
      {colors.map((color) => {
        const chosen = selectedColor === color && !showPicker;
        return (
          // ui-handrolled-ok: a colour chip, not a text control; no Button variant draws an arbitrary fill.
          <button
            key={color}
            type="button"
            onClick={() => {
              onSelect(color);
              setShowPicker(false);
            }}
            aria-pressed={chosen}
            className={cn(SWATCH, swatchSize, chosen ? CHOSEN : 'border-site-border')}
            style={{ backgroundColor: color }}
            aria-label={t('select-color', {
              defaultValue: 'Select color {{color}}',
              color,
            })}
          >
            {chosen && <Check size={14} aria-hidden style={{ color: readableInk(color) }} />}
          </button>
        );
      })}
      {/* Custom color picker — aligned with swatches via inline-flex */}
      <div className="relative inline-flex items-center" ref={wrapRef}>
        {/* ui-handrolled-ok: shows the chosen colour as its fill, like the swatches. */}
        <button
          ref={triggerRef}
          type="button"
          className={cn(SWATCH, swatchSize, pickerSelected ? CHOSEN : 'border-site-border')}
          style={{ backgroundColor: selectedColor }}
          onClick={() => setShowPicker((v) => !v)}
          aria-expanded={showPicker}
          aria-controls={showPicker ? popoverId : undefined}
          title={t('custom-color', {
            defaultValue: 'Custom color',
          })}
          aria-label={t('custom-color-picker', {
            defaultValue: 'Custom color picker',
          })}
        >
          <Pipette size={14} aria-hidden style={{ color: readableInk(selectedColor) }} />
        </button>
        {showPicker && (
          <div
            id={popoverId}
            ref={popoverRef}
            role="group"
            aria-label={t('custom-color-picker', { defaultValue: 'Custom color picker' })}
            className="surface-overlay absolute z-50 top-full mt-2 p-3"
            style={{ left: popoverLeft }}
          >
            <ColorPicker value={selectedColor} onChange={onSelect} />
          </div>
        )}
      </div>
    </div>
  );
}
