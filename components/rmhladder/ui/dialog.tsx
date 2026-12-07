import * as React from 'react';
import { X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { cn } from '@/lib/utils';
import { Slot } from './slot';

/**
 * The ladder's modal: a native `<dialog>` opened with `showModal()`, so the browser supplies the top layer, the
 * focus trap, Escape and an inert page; focus returns to the opener on close. It renders in place, inside the
 * ladder root, so it wears the vault's palette. The compound API matches the site dialog it replaced.
 */
interface DialogState {
  open: boolean;
  setOpen: (open: boolean) => void;
  titleId: string;
  descriptionId: string;
}

const DialogContext = React.createContext<DialogState | null>(null);

function useDialog(): DialogState {
  const ctx = React.useContext(DialogContext);
  if (!ctx) throw new Error('Dialog parts must sit inside <Dialog>');
  return ctx;
}

export function Dialog({
  open: openProp,
  onOpenChange,
  defaultOpen = false,
  children,
}: {
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  defaultOpen?: boolean;
  children: React.ReactNode;
}) {
  const [inner, setInner] = React.useState(defaultOpen);
  const open = openProp ?? inner;
  const titleId = React.useId();
  const descriptionId = React.useId();
  const setOpen = React.useCallback(
    (next: boolean) => {
      if (openProp === undefined) setInner(next);
      onOpenChange?.(next);
    },
    [openProp, onOpenChange],
  );
  const value = React.useMemo(
    () => ({ open, setOpen, titleId, descriptionId }),
    [open, setOpen, titleId, descriptionId],
  );
  return <DialogContext value={value}>{children}</DialogContext>;
}

export function DialogTrigger({ children, asChild }: { children: React.ReactElement; asChild?: boolean }) {
  const { setOpen } = useDialog();
  if (asChild) return <Slot onClick={() => setOpen(true)}>{children}</Slot>;
  return (
    <button type="button" onClick={() => setOpen(true)}>
      {children}
    </button>
  );
}

export function DialogClose({ children }: { children: React.ReactElement }) {
  const { setOpen } = useDialog();
  return <Slot onClick={() => setOpen(false)}>{children}</Slot>;
}

export function DialogContent({
  className,
  children,
  mobileFullscreen = false,
  hideClose = false,
}: {
  className?: string;
  children: React.ReactNode;
  mobileFullscreen?: boolean;
  hideClose?: boolean;
}) {
  const { open, setOpen, titleId, descriptionId } = useDialog();
  const { t } = useTranslation('c-rmhladder');
  const ref = React.useRef<HTMLDialogElement>(null);

  React.useEffect(() => {
    const el = ref.current;
    if (!el || !open) return;
    if (!el.open && typeof el.showModal === 'function') el.showModal();
    return () => {
      if (el.open) el.close();
    };
  }, [open]);

  if (!open) return null;
  return (
    // eslint-disable-next-line jsx-a11y/click-events-have-key-events -- the backdrop press only; Escape closes it through onCancel
    <dialog
      ref={ref}
      className={cn('lx-dialog', mobileFullscreen && 'lx-dialog--full', className)}
      aria-labelledby={titleId}
      aria-describedby={descriptionId}
      onCancel={(e) => {
        e.preventDefault();
        setOpen(false);
      }}
      onClick={(e) => {
        // A press on the backdrop lands on the dialog element itself, outside the plate.
        if (e.target === e.currentTarget) setOpen(false);
      }}
    >
      <div className="lx-dialog__plate">
        {children}
        {hideClose ? null : (
          <button
            type="button"
            className="lx-dialog__close"
            aria-label={t('kit.close', { defaultValue: 'Close' })}
            onClick={() => setOpen(false)}
          >
            <X aria-hidden />
          </button>
        )}
      </div>
    </dialog>
  );
}

export function DialogHeader({ className, ...props }: React.HTMLAttributes<HTMLDivElement>) {
  return <div className={cn('lx-dialog__header', className)} {...props} />;
}

export function DialogFooter({ className, ...props }: React.HTMLAttributes<HTMLDivElement>) {
  return <div className={cn('lx-dialog__footer', className)} {...props} />;
}

export function DialogTitle({ className, children, ...props }: React.HTMLAttributes<HTMLHeadingElement>) {
  const { titleId } = useDialog();
  return (
    <h2 id={titleId} className={cn('lx-dialog__title', className)} {...props}>
      {children}
    </h2>
  );
}

export function DialogDescription({ className, ...props }: React.HTMLAttributes<HTMLParagraphElement>) {
  const { descriptionId } = useDialog();
  return <p id={descriptionId} className={cn('lx-dialog__description', className)} {...props} />;
}
