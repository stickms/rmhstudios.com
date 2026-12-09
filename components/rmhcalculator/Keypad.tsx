/**
 * Keypad: the Scientific keys, two toolbars of kit `Keycap`s (spec docs/superpowers/specs/2026-12-09-rmhcalculator-
 * redesign.md section 5.3).
 *
 * Layout and arrow order come from one table (keys.ts): each toolbar's `grid-template-areas` is its matrix, so the
 * functions are 3 by 5 beside the main block's 4 by 5 from 720px and 6 by 2 above it below, with a `2nd` layer.
 * Left to right in every language: a keypad keeps its order in Arabic interfaces, and `n!` must not read `!n`.
 *
 * Keyboard: each block is a `role="toolbar"` with one tab stop (the last key focused there). Arrows move through the
 * block's matrix, Home and End go to the row's ends. A printable character typed while a key has focus is typed at
 * the field's caret, Backspace acts as the backspace key, and Enter or Space press the focused key (the button's own
 * behaviour); focus stays on the key.
 *
 * Pointer: `onMouseDown` prevents the default, so a press never takes focus from the field (that stops the focus move
 * in every engine; preventing `pointerdown`'s default does not, in Safari and Firefox). The caller restores the caret
 * after the commit. A touch press tells the caller, which closes the system keyboard (`inputMode="none"`).
 *
 * The keystroke echo: typing on a physical keyboard presses the matching on-screen key for 140ms (`echo`, exposed to
 * the caller through `ref`). Off under Still.
 */
import {
  useCallback,
  useEffect,
  useImperativeHandle,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type Ref,
} from 'react';
import { useTranslation } from 'react-i18next';
import { Delete, Pi, Radical } from 'lucide-react';
import { Keycap } from '@/components/ui/keycap';
import {
  FN_KEYS,
  FN_NARROW,
  FN_WIDE,
  KEYS,
  MAIN,
  MAIN_KEYS,
  SECOND_LAYER,
  WIDE_KEYS_QUERY,
  gridAreas,
  keyForInput,
  keyMove,
  rowOf,
  type KeyDef,
  type KeyId,
  type KeyMatrix,
  type Legend,
} from '@/components/rmhcalculator/keys';
import { T_EXIT, calcStill } from '@/components/rmhcalculator/motion';

export interface KeypadHandle {
  /** Press the on-screen twin of a key typed on a physical keyboard (`KeyboardEvent.key`), for a moment. */
  echo: (key: string) => void;
}

/** How a key was pressed: by a pointer (the caller puts the caret back in the field) and whether by touch. */
export interface KeyVia {
  pointer: boolean;
  touch: boolean;
  /** The key, so a keyboard press can keep focus on it. */
  target: HTMLButtonElement;
}

/** The four second-layer keys' bases, so a hidden key's tab stop falls on its visible twin. */
const BASE_OF: Partial<Record<KeyId, KeyId>> = { asin: 'sin', acos: 'cos', atan: 'tan', fact: 'sqrt' };
const WIDE_ONLY = new Set<KeyId>(['asin', 'acos', 'atan', 'fact']);

function LegendFace({ legend }: { legend: Legend }) {
  if ('glyph' in legend) {
    // Geist Mono carries neither π nor √; a drawn glyph keeps the legend one face instead of a fallback's.
    const Glyph = legend.glyph === 'pi' ? Pi : legend.glyph === 'sqrt' ? Radical : Delete;
    return <Glyph aria-hidden="true" strokeWidth={1.75} />;
  }
  return (
    <span className="rmhcalc-key__legend">
      {legend.text}
      {legend.sup ? <sup className="rmhcalc-key__sup">{legend.sup}</sup> : null}
    </span>
  );
}

export function Keypad({
  ref,
  onPress,
  onType,
}: {
  ref?: Ref<KeypadHandle>;
  /** A key was pressed (with the `2nd` layer already applied). */
  onPress: (key: KeyDef, via: KeyVia) => void;
  /** A printable character was typed while a key had focus. */
  onType: (text: string) => void;
}) {
  const { t } = useTranslation('c-rmhcalculator');
  const refs = useRef(new Map<KeyId, HTMLButtonElement>());
  const pointerType = useRef<string>('mouse');
  const [second, setSecond] = useState(false);
  const [wide, setWide] = useState(true);
  const [activeFn, setActiveFn] = useState<KeyId>('sin');
  const [activeMain, setActiveMain] = useState<KeyId>('clear');
  // The echoed key, and a count so the same key typed twice is a new echo.
  const [echoed, setEchoed] = useState<{ id: KeyId; n: number } | null>(null);

  // The function block's layout follows the window; `2nd` only exists below 720px, so it turns off from there, and a
  // tab stop left on a key the new layout hides moves to its visible twin.
  useEffect(() => {
    const mq = window.matchMedia(WIDE_KEYS_QUERY);
    const read = () => {
      setWide(mq.matches);
      if (mq.matches) {
        setSecond(false);
        setActiveFn((a) => (a === 'second' ? 'sin' : a));
      } else {
        setActiveFn((a) => (WIDE_ONLY.has(a) ? (BASE_OF[a] ?? 'sin') : a));
      }
    };
    read();
    mq.addEventListener('change', read);
    return () => mq.removeEventListener('change', read);
  }, []);

  // The echo lasts as long as the old answer takes to leave (140ms): long enough to see, short enough to keep up. The
  // clock starts once the pressed key is committed, not at the key press, so the render does not eat into it.
  useEffect(() => {
    if (!echoed) return;
    const id = window.setTimeout(() => setEchoed(null), T_EXIT);
    return () => window.clearTimeout(id);
  }, [echoed]);

  const echo = useCallback((id: KeyId | null) => {
    if (!id || calcStill()) return;
    setEchoed((prev) => ({ id, n: (prev?.n ?? 0) + 1 }));
  }, []);

  useImperativeHandle(ref, () => ({ echo: (key: string) => echo(keyForInput(key)) }), [echo]);

  /** The key a cell is right now: below 720px with `2nd` on, the four layer keys are their second function. */
  const effective = (id: KeyId): KeyDef => {
    const layered = second && !wide ? SECOND_LAYER[id] : undefined;
    return KEYS[layered ?? id];
  };

  const press = (id: KeyId, via: KeyVia) => {
    if (id === 'second') {
      setSecond((s) => !s);
      return;
    }
    const def = effective(id);
    onPress(def, via);
    if (second && def.fn) setSecond(false);
  };

  const name = (id: KeyId): string | undefined => {
    switch (id) {
      case 'second':
        return t('key-second', { defaultValue: 'Second functions' });
      case 'sin':
        return t('key-sin', { defaultValue: 'Sine' });
      case 'cos':
        return t('key-cos', { defaultValue: 'Cosine' });
      case 'tan':
        return t('key-tan', { defaultValue: 'Tangent' });
      case 'asin':
        return t('key-asin', { defaultValue: 'Inverse sine' });
      case 'acos':
        return t('key-acos', { defaultValue: 'Inverse cosine' });
      case 'atan':
        return t('key-atan', { defaultValue: 'Inverse tangent' });
      case 'ln':
        return t('key-ln', { defaultValue: 'Natural logarithm' });
      case 'log':
        return t('key-log', { defaultValue: 'Logarithm base 10' });
      case 'sqrt':
        return t('key-sqrt', { defaultValue: 'Square root' });
      case 'pow':
        return t('key-pow', { defaultValue: 'Power' });
      case 'pi':
        return t('key-pi', { defaultValue: 'Pi' });
      case 'e':
        return t('key-e', { defaultValue: "Euler's number" });
      case 'open':
        return t('key-open', { defaultValue: 'Open bracket' });
      case 'close':
        return t('key-close', { defaultValue: 'Close bracket' });
      case 'fact':
        return t('key-fact', { defaultValue: 'Factorial' });
      case 'clear':
        return t('key-clear', { defaultValue: 'All clear' });
      case 'back':
        return t('key-back', { defaultValue: 'Delete one character' });
      case 'percent':
        return t('key-percent', { defaultValue: 'Percent' });
      case 'divide':
        return t('key-divide', { defaultValue: 'Divide' });
      case 'multiply':
        return t('key-multiply', { defaultValue: 'Multiply' });
      case 'minus':
        return t('key-minus', { defaultValue: 'Minus' });
      case 'plus':
        return t('key-plus', { defaultValue: 'Plus' });
      case 'point':
        return t('key-point', { defaultValue: 'Decimal point' });
      case 'equals':
        return t('key-equals', { defaultValue: 'Calculate' });
      default:
        // Digits are named by their legend.
        return undefined;
    }
  };

  const onToolbarKeyDown =
    (block: 'fn' | 'main') =>
    (e: KeyboardEvent<HTMLDivElement>): void => {
      const cell = (e.target as HTMLElement).closest<HTMLElement>('[data-key]');
      const id = cell?.dataset.key as KeyId | undefined;
      if (!id || e.altKey || e.metaKey || e.nativeEvent.isComposing) return;
      const matrix: KeyMatrix =
        block === 'main' ? MAIN : window.matchMedia(WIDE_KEYS_QUERY).matches ? FN_WIDE : FN_NARROW;
      const to = keyMove(matrix, id, e.key, e.ctrlKey);
      if (to) {
        e.preventDefault();
        (block === 'main' ? setActiveMain : setActiveFn)(to);
        refs.current.get(to)?.focus();
        return;
      }
      if (e.ctrlKey) return;
      const target = e.target as HTMLButtonElement;
      if (e.key === 'Backspace') {
        e.preventDefault();
        echo('back');
        onPress(KEYS.back, { pointer: false, touch: false, target });
        return;
      }
      // A printable character (one code point, not Space, which presses the key) is typed at the field's caret.
      if ([...e.key].length === 1 && e.key !== ' ') {
        e.preventDefault();
        echo(keyForInput(e.key));
        onType(e.key);
      }
    };

  const renderKey = (id: KeyId, block: 'fn' | 'main') => {
    const def = effective(id);
    const base = KEYS[id];
    const active = block === 'fn' ? activeFn : activeMain;
    const style = {
      gridArea: id,
      // `2nd` is not in the wide matrix (it is hidden there); it lands with the first row.
      '--key-row': Math.max(0, rowOf(block === 'fn' ? FN_WIDE : MAIN, id)),
      '--key-row-n': block === 'fn' ? rowOf(FN_NARROW, id) : rowOf(MAIN, id),
    } as CSSProperties;
    return (
      <Keycap
        key={id}
        ref={(el) => {
          if (el) refs.current.set(id, el);
          else refs.current.delete(id);
        }}
        tone={base.tone}
        span={base.span}
        toggle={id === 'second'}
        pressed={id === 'second' ? second : echoed?.id === id}
        className="rmhcalc-key"
        data-key={id}
        data-only={id === 'second' ? 'narrow' : WIDE_ONLY.has(id) ? 'wide' : undefined}
        data-strong={base.strong ? '' : undefined}
        data-fn={block === 'fn' ? '' : undefined}
        aria-label={name(def.id)}
        tabIndex={id === active ? 0 : -1}
        style={style}
        onFocus={() => (block === 'fn' ? setActiveFn : setActiveMain)(id)}
        onPointerDown={(e) => {
          pointerType.current = e.pointerType;
        }}
        onMouseDown={(e) => e.preventDefault()}
        onClick={(e) => {
          // A click from Enter or Space has no pointer detail: keep focus on the key.
          const pointer = e.detail > 0;
          press(id, {
            pointer,
            touch: pointer && (pointerType.current === 'touch' || pointerType.current === 'pen'),
            target: e.currentTarget,
          });
        }}
      >
        <LegendFace legend={def.legend} />
      </Keycap>
    );
  };

  return (
    <div className="rmhcalc-keys" dir="ltr">
      <div
        role="toolbar"
        aria-label={t('keys-functions', { defaultValue: 'Functions' })}
        className="rmhcalc-keys__fn"
        data-second={second ? '' : undefined}
        style={{ '--areas-wide': gridAreas(FN_WIDE), '--areas-narrow': gridAreas(FN_NARROW) } as CSSProperties}
        onKeyDown={onToolbarKeyDown('fn')}
      >
        {FN_KEYS.map((id) => renderKey(id, 'fn'))}
      </div>
      <div
        role="toolbar"
        aria-label={t('keys-numbers', { defaultValue: 'Numbers and operators' })}
        className="rmhcalc-keys__main"
        style={{ '--areas': gridAreas(MAIN) } as CSSProperties}
        onKeyDown={onToolbarKeyDown('main')}
      >
        {MAIN_KEYS.map((id) => renderKey(id, 'main'))}
      </div>
    </div>
  );
}
