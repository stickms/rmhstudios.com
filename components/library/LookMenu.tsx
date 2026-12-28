/**
 * The reader's appearance panel: page theme, type, and what surrounds the book. One panel for EPUBs and PDFs, in the
 * reader's own dropdown (a fold-out row in the phone menu).
 */
import { useRef, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Check, Minus, Palette, Plus, RotateCcw, TriangleAlert } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { ChoiceGroup, choiceKeyTarget } from '@/components/ui/choice-group';
import { ColorPicker } from '@/components/ui/color-picker';
import { IconButton } from '@/components/ui/icon-button';
import { contrastRatio } from '@/lib/appearance/contrast';
import { fontEntry, TEXT_FONT_IDS } from '@/lib/appearance/fonts';
import {
  AROUNDS,
  DEFAULT_LOOKS,
  LINES,
  lookColors,
  READER_THEME_IDS,
  SIZE,
  textFor,
  type BookKind,
  type Line,
  type ReaderLook,
} from '@/lib/library/reader-look';
import { aroundLabels, readerThemeLabels } from './reader-look-labels';

/** One of many, on as many lines as it takes: a radio group of Buttons with the arrow keys of `ChoiceGroup`. */
function Picks<T extends string>({
  label,
  className,
  value,
  options,
  onChange,
  render,
  styleOf,
}: {
  label: string;
  className: string;
  value: T;
  options: readonly T[];
  onChange: (value: T) => void;
  render: (option: T, on: boolean) => ReactNode;
  styleOf?: (option: T) => CSSProperties | undefined;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const rtl = ref.current ? getComputedStyle(ref.current).direction === 'rtl' : false;
    const at = choiceKeyTarget(e.key, options.indexOf(value), options.length, rtl);
    const next = at === null ? undefined : options[at];
    if (at === null || next === undefined) return;
    e.preventDefault();
    if (next !== value) onChange(next);
    ref.current?.querySelectorAll<HTMLButtonElement>('[role="radio"]')[at]?.focus();
  };
  return (
    <div ref={ref} role="radiogroup" aria-label={label} className={className} onKeyDown={onKeyDown}>
      {options.map((option) => {
        const on = option === value;
        return (
          <Button
            key={option}
            type="button"
            role="radio"
            aria-checked={on}
            tabIndex={on ? 0 : -1}
            data-affordance="none"
            style={styleOf?.(option)}
            onClick={() => {
              if (!on) onChange(option);
            }}
          >
            {render(option, on)}
          </Button>
        );
      })}
    </div>
  );
}

type DropdownComponent = (props: {
  icon: ReactNode;
  label: string;
  wide?: boolean;
  panelRole?: 'menu' | 'dialog';
  children: (close: () => void) => ReactNode;
}) => ReactNode;

export function LookMenu({
  kind,
  look,
  onChange,
  busy = false,
  Dropdown,
}: {
  kind: BookKind;
  look: ReaderLook;
  onChange: (patch: Partial<ReaderLook>) => void;
  /** The book is being set again in another face, size or spacing. */
  busy?: boolean;
  Dropdown: DropdownComponent;
}) {
  const { t } = useTranslation('c-library');
  const [part, setPart] = useState<'page' | 'text'>('page');
  const themes = readerThemeLabels(t);
  const arounds = aroundLabels(t);
  const colors = lookColors(look);
  const ratio = contrastRatio(look.page, look.text);
  const changed = JSON.stringify(look) !== JSON.stringify(DEFAULT_LOOKS[kind]);

  const pickTheme = (theme: ReaderLook['theme']) =>
    // The reader's own colours start from the ones on show.
    onChange(theme === 'custom' ? { theme, page: colors.page, text: colors.text } : { theme });
  const pickColor = (hex: string) => {
    if (part === 'text') return onChange({ text: hex });
    // Text that read on the old page follows the page across to dark or light; a pair the reader made is theirs.
    const follow = contrastRatio(look.text, look.page) >= 4.5 && contrastRatio(look.text, hex) < 4.5;
    onChange(follow ? { page: hex, text: textFor(hex) } : { page: hex });
  };

  return (
    <Dropdown
      wide
      panelRole="dialog"
      icon={<Palette size={16} />}
      label={t('appearance', { defaultValue: 'Appearance' })}
    >
      {() => (
        <div className="lib-look">
          <section>
            <h3 className="lib-marks__head">{t('look-page-colors', { defaultValue: 'Page colors' })}</h3>
            <Picks
              label={t('look-page-colors', { defaultValue: 'Page colors' })}
              className="lib-look__themes"
              value={look.theme}
              options={[...READER_THEME_IDS, 'custom']}
              onChange={pickTheme}
              styleOf={(theme) => {
                const { page, text } = lookColors({ ...look, theme });
                return { '--look-page': page, '--look-text': text } as CSSProperties;
              }}
              render={(theme, on) => (
                <>
                  <span className="lib-look__swatch" aria-hidden="true">
                    {on ? <Check /> : 'Aa'}
                  </span>
                  <span>{themes[theme]}</span>
                </>
              )}
            />
            {look.theme === 'custom' && (
              <div className="lib-look__own">
                <ChoiceGroup
                  value={part}
                  onChange={setPart}
                  aria-label={t('look-which-color', { defaultValue: 'Color to change' })}
                  options={[
                    { value: 'page', label: t('look-part-page', { defaultValue: 'Page' }) },
                    { value: 'text', label: t('look-part-text', { defaultValue: 'Text' }) },
                  ]}
                />
                {ratio < 4.5 && (
                  <p className="lib-look__warn" role="status">
                    <TriangleAlert aria-hidden="true" />
                    <span>
                      {t('look-hard-to-read', { defaultValue: 'These two colors are hard to read together.' })}
                    </span>
                    <Button type="button" size="sm" onClick={() => onChange({ text: textFor(look.page) })}>
                      {t('look-fix-text', { defaultValue: 'Fix the text' })}
                    </Button>
                  </p>
                )}
                <ColorPicker className="w-full" value={look[part]} onChange={pickColor} />
              </div>
            )}
          </section>

          <section>
            <h3 className="lib-marks__head">{t('look-type', { defaultValue: 'Text' })}</h3>
            {kind === 'pdf' && (
              <p className="lib-marks__empty">
                {t('look-pdf-type', {
                  defaultValue: 'A PDF page is printed as it is. These apply in Text view.',
                })}
              </p>
            )}
            <Picks
              label={t('look-font', { defaultValue: 'Font' })}
              className="lib-look__picks"
              value={look.font}
              options={['book', ...TEXT_FONT_IDS]}
              onChange={(font) => onChange({ font })}
              render={(font, on) => (
                <>
                  {on && <Check aria-hidden="true" />}
                  {font === 'book' ? t('look-font-book', { defaultValue: 'The book’s own' }) : fontEntry(font)?.label}
                </>
              )}
            />
            <div className="lib-look__row">
              <span>{t('look-size', { defaultValue: 'Text size' })}</span>
              <span className="lib-look__size">
                <IconButton
                  icon={Minus}
                  size="icon-sm"
                  label={t('look-smaller', { defaultValue: 'Smaller text' })}
                  disabled={look.size <= SIZE.min}
                  onClick={() => onChange({ size: look.size - SIZE.step })}
                />
                <output>{Math.round(look.size * 100)}%</output>
                <IconButton
                  icon={Plus}
                  size="icon-sm"
                  label={t('look-larger', { defaultValue: 'Larger text' })}
                  disabled={look.size >= SIZE.max}
                  onClick={() => onChange({ size: look.size + SIZE.step })}
                />
              </span>
            </div>
            <div className="lib-look__row">
              <span>{t('look-line', { defaultValue: 'Line spacing' })}</span>
              <ChoiceGroup
                value={String(look.line)}
                onChange={(line) => onChange({ line: Number(line) as Line })}
                aria-label={t('look-line', { defaultValue: 'Line spacing' })}
                options={LINES.map((line) => ({
                  value: String(line),
                  label: line === 0 ? t('look-line-auto', { defaultValue: 'Auto' }) : line.toFixed(1),
                }))}
              />
            </div>
            <p className="lib-marks__empty" role="status">
              {busy ? t('look-setting', { defaultValue: 'Setting the pages again…' }) : null}
            </p>
          </section>

          <section>
            <h3 className="lib-marks__head">{t('look-around', { defaultValue: 'Around the book' })}</h3>
            <Picks
              label={t('look-around', { defaultValue: 'Around the book' })}
              className="lib-look__picks"
              value={look.around}
              options={AROUNDS}
              onChange={(around) => onChange({ around })}
              render={(around, on) => (
                <>
                  {on && <Check aria-hidden="true" />}
                  {arounds[around]}
                </>
              )}
            />
            {look.around === 'custom' && (
              <ColorPicker
                className="w-full"
                value={look.aroundColor}
                onChange={(aroundColor) => onChange({ aroundColor })}
              />
            )}
          </section>

          {changed && (
            <Button type="button" variant="ghost" size="sm" onClick={() => onChange(DEFAULT_LOOKS[kind])}>
              <RotateCcw aria-hidden="true" />
              {t('look-reset', { defaultValue: 'Reset all' })}
            </Button>
          )}
        </div>
      )}
    </Dropdown>
  );
}
