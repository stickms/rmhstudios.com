/**
 * Select — a themed dropdown, popup included.
 *
 * ## Why this is not a native `<select>` any more
 *
 * It used to be one: a styled control with a lucide chevron, and the option list
 * left to the platform. That is a defensible v1 — a native picker is the most
 * accessible listbox there is, and it costs nothing — but it means the *menu*,
 * the part people actually look at while choosing, was drawn by the OS in the
 * OS's colours. On a site whose whole contract is that every surface re-themes
 * through `--site-*`, opening a select punched a grey platform rectangle through
 * the glass, in every theme, including high-contrast. So the list is ours now,
 * in-house (it was `@radix-ui/react-select`): a `combobox` button, a `listbox` of `option` rows with roving focus,
 * typeahead, Escape / outside-press dismissal through the shared overlay layers, and collision-aware placement from
 * `use-popper`. The list scrolls natively; the checked row carries the check.
 *
 * ## The API is still the native one
 *
 * Callers write `<option>` children and read `e.target.value` off `onChange`,
 * exactly as before, so the swap needs no edits at any of the call sites and no
 * flag-day. The shim below translates:
 *
 *  - **children** — `<option>` / `<optgroup>` elements (through fragments and
 *    arrays) are read into list rows. Anything else is ignored rather than
 *    rendered raw, because a stray node inside a listbox breaks its semantics.
 *  - **onChange** — the list reports the new value; this synthesises the
 *    `{ target: { value, name } }` shape every existing caller destructures.
 *    Nothing here reads the other event fields, so the cast is honest about what
 *    it is: as much of a ChangeEvent as callers actually use.
 *  - **the empty string** — `<option value="">` is the placeholder / "any" row in several forms and is an ordinary
 *    row here.
 *
 * `name` / `required` are forwarded to a hidden native `<select>`, so plain `<form>` submission and native validation
 * keep working.
 */

import * as React from 'react';
import { createPortal } from 'react-dom';
import { Check, ChevronDown } from 'lucide-react';
import { cn } from '@/lib/utils';
import { chromeContentChanged } from '@/lib/chrome/signal';
import { usePopPresence } from '@/hooks/usePopPresence';
import { pushLayer, type OverlayLayer } from './overlay-layers';
import { useFocusScopeBranch } from './use-focus-branch';
import { usePopper } from './use-popper';

/**
 * Which token contract the control paints in.
 *
 * `site` is the `--site-*` design language (every `_site` route). `app` is the
 * parallel `--app-*` contract the full-screen apps use
 * (`components/shared/app-theme.css`) — RMHbox, the studio, the minigames. They
 * are separate palettes on purpose, and a site-token dropdown opened inside a
 * dark app reads as a bug, so the tier is explicit rather than guessed.
 *
 * The app tier also portals differently: `--app-*` is declared on the
 * `.app-theme` shell element, not on `:root`, so a popup portalled to `<body>`
 * would resolve every one of those variables to nothing. It portals into the
 * shell instead — which also keeps the `data-app-theme` appearance variant.
 *
 * `slice` is Slice It's neumorphic tier and portals for the same reason:
 * `--slice-*` is scoped to `.slice-theme`, so a popup on `<body>` would render
 * with none of the game's palette. Its own tier rather than a `className`
 * override at the call site because a select is a TRIGGER PLUS A POPUP and the
 * popup is not in the caller's tree — there is nowhere for a class to reach it
 * from. Material, not colour: this tier's rows and panel are the raised/inset
 * shadow pair, which no amount of token swapping on the site tier produces.
 */
export type SelectTier = 'site' | 'app' | 'slice';


type OptionNode = {
  kind: 'option';
  value: string;
  label: React.ReactNode;
  disabled?: boolean;
};
type GroupNode = {
  kind: 'group';
  label: string;
  options: OptionNode[];
};
type ParsedNode = OptionNode | GroupNode;

/**
 * Read `<option>` / `<optgroup>` children into a data model.
 *
 * Descends through fragments and arrays, because call sites build their lists
 * with `.map()` and conditionals. A native `<option>` may carry its text in a
 * `label` attribute instead of children, so both are honoured, and an option
 * with no explicit `value` falls back to its text exactly as HTML does.
 */
function parseOptions(children: React.ReactNode): ParsedNode[] {
  const out: ParsedNode[] = [];

  const readOption = (element: React.ReactElement): OptionNode => {
    const props = element.props as React.OptionHTMLAttributes<HTMLOptionElement> & {
      children?: React.ReactNode;
    };
    const label = props.children ?? props.label ?? '';
    return {
      kind: 'option',
      value: String(props.value ?? (typeof label === 'string' ? label : '')),
      label,
      disabled: props.disabled,
    };
  };

  const walk = (node: React.ReactNode, into: ParsedNode[]) => {
    React.Children.forEach(node, (child) => {
      if (!React.isValidElement(child)) return;
      if (child.type === React.Fragment) {
        walk(
          (
            child.props as {
              children?: React.ReactNode;
            }
          ).children,
          into,
        );
        return;
      }
      if (child.type === 'option') {
        into.push(readOption(child));
        return;
      }
      if (child.type === 'optgroup') {
        const props = child.props as React.OptgroupHTMLAttributes<HTMLOptGroupElement> & {
          children?: React.ReactNode;
        };
        const nested: ParsedNode[] = [];
        walk(props.children, nested);
        into.push({
          kind: 'group',
          label: props.label ?? '',
          options: nested.filter((n): n is OptionNode => n.kind === 'option'),
        });
      }
    });
  };

  walk(children, out);
  return out;
}

/**
 * The trigger is a `<button>`, so the pass-through props are a button's — `id`,
 * `aria-*`, `title`, `tabIndex`, `data-*` all still reach it. What that
 * deliberately drops is the select-only surface (`multiple`, `size`, `autoComplete`
 * on the control itself): this renders a single-value listbox, and a caller that
 * asks for a multi-select should get a compile error rather than a control that
 * silently ignores the prop. `value`/`defaultValue`/`onChange`/`name`/`required`
 * keep their native meaning and are handled explicitly below.
 */
export interface SelectProps extends Omit<
  React.ButtonHTMLAttributes<HTMLButtonElement>,
  'onChange' | 'value' | 'defaultValue' | 'type'
> {
  /** Compact controls for toolbars (36px); standard form selects are 40px (K4). */
  controlSize?: 'sm' | 'default';
  /** Layout classes for the chevron-owning wrapper. */
  containerClassName?: string;
  value?: string | number;
  defaultValue?: string | number;
  /** Native-shaped change handler — read `e.target.value` as you always have. */
  onChange?: (event: React.ChangeEvent<HTMLSelectElement>) => void;
  /** Forwarded to a hidden native select, so `<form>` submission works. */
  name?: string;
  /** Marks that hidden input required, so native form validation still fires. */
  required?: boolean;
  /** Shown when nothing is selected and no option covers the empty value. */
  placeholder?: string;
  /** Token contract to paint in — see {@link SelectTier}. */
  tier?: SelectTier;
}

/** Per-tier classes. Same structure, two palettes. */
const TIER_CLASSES = {
  site: {
    // Steel K4 (a 40px field: surface fill, 1px border) and S5 (the list is an overlay: `--site-surface`, 1px border,
    // 8px radius, the T4 shadow, no blur). Rows are plain text; the highlighted row takes `--site-bg-subtle` (M1). The
    // focus ring is the global K10 outline.
    trigger:
      'rounded-site border border-site-border bg-site-surface text-site-text text-base sm:text-sm aria-invalid:border-site-danger',
    content: 'surface-overlay text-site-text',
    item: 'rounded-none text-sm text-site-text data-[highlighted]:bg-site-bg-subtle data-[state=checked]:font-semibold',
    label: 'text-site-text-muted',
    chevron: 'text-site-text-muted',
  },
  slice: {
    // Inset trigger — the neumorphic rule is that a value you read out of a
    // control is recessed, and the thing you press is raised.
    trigger:
      'rounded-[var(--slice-radius,12px)] border-0 bg-(--slice-bg) text-(--slice-text) text-sm shadow-[inset_3px_3px_6px_var(--slice-shadow-dark),inset_-3px_-3px_6px_var(--slice-shadow-light)] focus-visible:ring-2 focus-visible:ring-(--slice-primary)',
    // The popup is a raised panel sitting above the surface, so it takes the
    // outward pair — the mirror of the trigger it came out of.
    content:
      'rounded-[var(--slice-radius-lg,16px)] border-0 bg-(--slice-bg) text-(--slice-text) shadow-[6px_6px_14px_var(--slice-shadow-dark),-6px_-6px_14px_var(--slice-shadow-light)]',
    item: 'rounded-none text-sm text-(--slice-text) [--evert-tint:color-mix(in_srgb,var(--slice-shadow-dark)_30%,transparent)] data-[state=checked]:text-(--slice-primary) data-[state=checked]:font-bold',
    label: 'text-(--slice-text-light)',
    chevron: 'text-(--slice-text-muted)',
  },
  app: {
    trigger:
      'rounded-app-sm border border-app-border bg-app-surface text-app-text text-sm hover:border-app-border-bright focus-visible:border-app-accent focus-visible:ring-2 focus-visible:ring-app-accent',
    content: 'rounded-app-sm border border-app-border bg-app-surface text-app-text shadow-[var(--app-shadow)]',
    item: 'rounded-none text-sm text-app-text [--evert-tint:var(--app-surface-hover)] [--evert-rest-opacity:1] data-[state=checked]:text-app-accent',
    label: 'text-app-text-dim',
    chevron: 'text-app-text-dim',
  },
} as const;

type IndexedOption = OptionNode & { index: number };
type IndexedGroup = { kind: 'group'; label: string; options: IndexedOption[] };
type IndexedNode = IndexedOption | IndexedGroup;

/** Give every option its position in the flat, keyboard-order list. */
function indexNodes(nodes: ParsedNode[]): { tree: IndexedNode[]; flat: IndexedOption[] } {
  const flat: IndexedOption[] = [];
  const tree = nodes.map((node): IndexedNode => {
    if (node.kind === 'option') {
      const option = { ...node, index: flat.length };
      flat.push(option);
      return option;
    }
    return {
      kind: 'group',
      label: node.label,
      options: node.options.map((option) => {
        const indexed = { ...option, index: flat.length };
        flat.push(indexed);
        return indexed;
      }),
    };
  });
  return { tree, flat };
}

const TYPEAHEAD_MS = 1000;

const Select = ({
  className,
  children,
  controlSize = 'default',
  containerClassName,
  value,
  defaultValue,
  onChange,
  name,
  disabled,
  required,
  placeholder,
  tier = 'site',
  ref,
  onKeyDown,
  onClick,
  ...props
}: SelectProps & {
  ref?: React.Ref<HTMLButtonElement>;
}) => {
  const nodes = React.useMemo(() => parseOptions(children), [children]);
  const { tree, flat } = React.useMemo(() => indexNodes(nodes), [nodes]);
  const styles = TIER_CLASSES[tier];

  // `--app-*` lives on the `.app-theme` shell, so an app-tier popup has to be portalled inside it or every token
  // resolves to nothing. Both scoped tiers portal into the element their tokens are declared on; `site` stays null,
  // and the list goes to `<body>`, which is correct there because `--site-*` lives on `:root`.
  const [appContainer, setAppContainer] = React.useState<HTMLElement | null>(null);
  React.useEffect(() => {
    const host = tier === 'app' ? '.app-theme' : tier === 'slice' ? '.slice-theme' : null;
    if (!host) return;
    setAppContainer(document.querySelector<HTMLElement>(host));
  }, [tier]);
  const [mounted, setMounted] = React.useState(false);
  React.useEffect(() => setMounted(true), []);

  const [inner, setInner] = React.useState<string | undefined>(
    defaultValue === undefined ? undefined : String(defaultValue),
  );
  const current = value === undefined ? inner : String(value);
  const selected = current === undefined ? undefined : flat.find((o) => o.value === current);

  const [open, setOpenState] = React.useState(false);
  const [highlighted, setHighlighted] = React.useState(-1);
  const triggerRef = React.useRef<HTMLButtonElement | null>(null);
  const panelRef = React.useRef<HTMLDivElement | null>(null);
  const itemRefs = React.useRef<Array<HTMLDivElement | null>>([]);
  const typeahead = React.useRef({ text: '', timer: 0 });
  const listId = React.useId();
  const [panelNode, setPanelNode] = React.useState<HTMLDivElement | null>(null);
  useFocusScopeBranch(panelNode);

  const setTrigger = React.useCallback(
    (node: HTMLButtonElement | null) => {
      triggerRef.current = node;
      if (typeof ref === 'function') ref(node);
      else if (ref) (ref as React.MutableRefObject<HTMLButtonElement | null>).current = node;
    },
    [ref],
  );

  const setOpen = React.useCallback((next: boolean) => {
    setOpenState((prev) => {
      if (prev !== next) {
        // V8: the chrome reflects the open list, and the page again once it closes.
        queueMicrotask(chromeContentChanged);
      }
      return next;
    });
  }, []);

  const enabled = React.useCallback(() => flat.filter((o) => !o.disabled).map((o) => o.index), [flat]);

  const openList = React.useCallback(
    (at?: 'first' | 'last') => {
      if (disabled) return;
      const list = enabled();
      const start =
        at === 'last'
          ? list[list.length - 1]
          : at === 'first'
            ? list[0]
            : selected && !selected.disabled
              ? selected.index
              : list[0];
      setHighlighted(start ?? -1);
      setOpen(true);
    },
    [disabled, enabled, selected, setOpen],
  );

  const choose = React.useCallback(
    (option: IndexedOption) => {
      if (option.disabled) return;
      if (value === undefined) setInner(option.value);
      if (option.value !== current) {
        const target = { value: option.value, name: name ?? '' };
        onChange?.({ target, currentTarget: target } as React.ChangeEvent<HTMLSelectElement>);
      }
      setOpen(false);
      triggerRef.current?.focus();
    },
    [value, current, name, onChange, setOpen],
  );

  // Placement, presence, and the layer (Escape and an outside press reach only the top surface).
  const { present, state } = usePopPresence(open);
  usePopper(open, triggerRef, panelRef, { side: 'bottom', align: 'start', offset: 6 });
  React.useEffect(() => {
    if (!open) return;
    const layer: OverlayLayer = {
      getNode: () => panelRef.current,
      pointerInside: false,
      focusInside: false,
      since: performance.now(),
      escape(event) {
        event.preventDefault();
        setOpen(false);
        triggerRef.current?.focus();
      },
      pointerOutside(event) {
        // A press on the trigger is its own toggle: leave that to the click.
        if (triggerRef.current?.contains(event.target as Node)) return;
        setOpen(false);
      },
    };
    return pushLayer(layer);
  }, [open, setOpen]);

  // Focus the highlighted row as the list opens, and as the keyboard moves it.
  React.useEffect(() => {
    if (!open || highlighted < 0) return;
    const row = itemRefs.current[highlighted];
    if (row && document.activeElement !== row) row.focus({ preventScroll: true });
    row?.scrollIntoView({ block: 'nearest' });
  }, [open, highlighted, present]);

  const move = (to: number) => {
    const list = enabled();
    if (list.length === 0) return;
    setHighlighted(list[Math.max(0, Math.min(list.length - 1, to))]!);
  };

  const onListKeyDown = (event: React.KeyboardEvent) => {
    const list = enabled();
    const at = list.indexOf(highlighted);
    switch (event.key) {
      case 'ArrowDown':
        event.preventDefault();
        move(at + 1);
        return;
      case 'ArrowUp':
        event.preventDefault();
        move(at - 1);
        return;
      case 'Home':
      case 'PageUp':
        event.preventDefault();
        move(0);
        return;
      case 'End':
      case 'PageDown':
        event.preventDefault();
        move(list.length - 1);
        return;
      case 'Tab':
        event.preventDefault();
        return;
      case 'Enter':
        event.preventDefault();
        if (flat[highlighted]) choose(flat[highlighted]!);
        return;
    }
    if (event.key === ' ' && typeahead.current.text === '') {
      event.preventDefault();
      if (flat[highlighted]) choose(flat[highlighted]!);
      return;
    }
    if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
      // Typeahead: typed letters narrow to the next row whose text starts with them.
      const state = typeahead.current;
      window.clearTimeout(state.timer);
      state.text += event.key.toLowerCase();
      state.timer = window.setTimeout(() => (state.text = ''), TYPEAHEAD_MS);
      const order = list.slice(at + 1).concat(list.slice(0, at + 1));
      const repeated = state.text.length > 1 && [...state.text].every((c) => c === state.text[0]);
      const query = repeated ? state.text[0]! : state.text;
      const hit = order.find((i) => (itemRefs.current[i]?.textContent ?? '').trim().toLowerCase().startsWith(query));
      if (hit !== undefined) setHighlighted(hit);
    }
  };

  const renderOption = (option: IndexedOption) => {
    const isSelected = option.index === selected?.index;
    return (
      <div
        key={`option-${option.index}`}
        ref={(node) => {
          itemRefs.current[option.index] = node;
        }}
        role="option"
        id={`${listId}-${option.index}`}
        aria-selected={isSelected}
        aria-disabled={option.disabled || undefined}
        tabIndex={-1}
        data-slot="select-item"
        data-state={isSelected ? 'checked' : 'unchecked'}
        data-highlighted={highlighted === option.index ? '' : undefined}
        data-disabled={option.disabled ? '' : undefined}
        onPointerMove={() => {
          if (!option.disabled && highlighted !== option.index) setHighlighted(option.index);
        }}
        onClick={() => choose(option)}
        onKeyDown={onListKeyDown}
        className={cn(
          // The same row metrics as `MenuItem` (components/ui/menu.tsx), because a select's list and an overflow
          // menu are the same object to whoever is looking at them: same gap, same padding, same `min-h-9` with the
          // `pointer-coarse:min-h-11` touch floor.
          'relative flex w-full min-h-9 pointer-coarse:min-h-11 cursor-pointer select-none items-center gap-2.5 py-2 ps-4 pe-9 outline-none',
          'data-[disabled]:pointer-events-none data-[disabled]:opacity-50',
          styles.item,
        )}
      >
        <span>{option.label}</span>
        {isSelected && (
          <span className="absolute end-2.5 flex items-center">
            <Check className="h-3.5 w-3.5" aria-hidden />
          </span>
        )}
      </div>
    );
  };

  return (
    <span className={cn('relative block', containerClassName)} data-slot="select-control">
      <button
        type="button"
        ref={setTrigger}
        role="combobox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        aria-haspopup="listbox"
        aria-autocomplete="none"
        data-state={open ? 'open' : 'closed'}
        data-placeholder={selected ? undefined : ''}
        data-disabled={disabled ? '' : undefined}
        disabled={disabled}
        data-slot="select"
        className={cn(
          'flex w-full cursor-pointer appearance-none items-center justify-between gap-2 transition-colors duration-(--m1) ease-[ease]',
          // Full-size selects match Input (K4, 40px); compact ones are 36px. The chevron's room and the chevron are at
          // the inline end, so a right-to-left page has them on the left, away from the value.
          controlSize === 'sm' ? 'h-9 px-3 py-1 pe-9' : 'h-10 px-3 py-2 pe-9',
          'disabled:cursor-not-allowed disabled:opacity-50',
          // The value can be longer than the control: clip it rather than let it push the chevron out of the box.
          '[&>span:first-child]:min-w-0 [&>span:first-child]:truncate [&>span:first-child]:text-start',
          styles.trigger,
          className,
        )}
        {...props}
        onClick={(event) => {
          onClick?.(event);
          if (event.defaultPrevented) return;
          if (open) setOpen(false);
          else openList();
        }}
        onKeyDown={(event) => {
          onKeyDown?.(event);
          if (event.defaultPrevented || disabled) return;
          if (event.key === 'ArrowDown' || event.key === 'ArrowUp' || event.key === 'Enter' || event.key === ' ') {
            event.preventDefault();
            openList(event.key === 'ArrowUp' ? 'last' : undefined);
          }
        }}
      >
        <span>{selected ? selected.label : placeholder}</span>
        <ChevronDown
          aria-hidden
          className={cn('pointer-events-none absolute end-3 top-1/2 h-4 w-4 -translate-y-1/2', styles.chevron)}
        />
      </button>

      {(name || required) && (
        // Native form participation: submission and `required` validation, with nothing to see or tab to.
        <select
          aria-hidden
          tabIndex={-1}
          name={name}
          required={required}
          disabled={disabled}
          value={current ?? ''}
          onChange={() => {}}
          style={{ position: 'absolute', width: 1, height: 1, opacity: 0, pointerEvents: 'none', overflow: 'hidden' }}
        >
          <option value="" />
          {flat.map((o) => (
            <option key={o.index} value={o.value} />
          ))}
        </select>
      )}

      {mounted &&
        present &&
        createPortal(
          <div
            ref={(node) => {
              panelRef.current = node;
              setPanelNode(node);
            }}
            id={listId}
            role="listbox"
            data-slot="select-content"
            // M5: an overlay fades in and out in 160 ms (no scale, no slide) via `data-motion="pop"`, which
            // app/styles/steel-overlay.css reduces to an opacity transition.
            data-motion="pop"
            data-state={state}
            style={{ position: 'fixed', top: 0, left: 0, pointerEvents: 'auto' }}
            className={cn(
              // The list is one of OUR surfaces, in the theme's own material. `surface-overlay` is the shared
              // floating-panel tier (globals.css §5.1). z-topbar clears the z-50 dialogs a select can open from.
              'z-topbar flex max-h-[min(22rem,var(--popper-available-height))] min-w-[var(--popper-anchor-width)] flex-col overflow-hidden py-1.5',
              styles.content,
            )}
          >
            <div className="min-h-0 overflow-y-auto overscroll-contain p-0.5">
              {tree.map((node, i) =>
                node.kind === 'option' ? (
                  renderOption(node)
                ) : (
                  <div key={`group-${i}`} role="group" aria-label={node.label || undefined}>
                    <div
                      aria-hidden
                      className={cn(
                        // Matches `MenuLabel` — same inset as the rows below it.
                        'px-3 pb-1 pt-2 text-xs font-semibold',
                        styles.label,
                      )}
                    >
                      {node.label}
                    </div>
                    {node.options.map((option) => renderOption(option))}
                  </div>
                ),
              )}
            </div>
          </div>,
          appContainer ?? document.body,
        )}
    </span>
  );
};
Select.displayName = 'Select';

export { Select };
