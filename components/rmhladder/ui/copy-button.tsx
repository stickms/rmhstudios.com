import * as React from 'react';
import { Check, Copy, type LucideIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { useClipboard } from '@/hooks/useClipboard';
import { Button, type ButtonProps } from './button';

type CopyButtonProps = Omit<ButtonProps, 'value' | 'children'> & {
  value: string;
  label?: string;
  children?: React.ReactNode;
  /** Toast on success; defaults to true for icon-only buttons. */
  toastOnCopy?: boolean;
  icon?: LucideIcon;
};

/** Copy to clipboard: the glyph turns to a check and the change is announced without moving focus. */
export function CopyButton({
  value,
  label,
  children,
  toastOnCopy,
  icon: Icon = Copy,
  variant = 'ghost',
  size,
  onClick,
  ...props
}: CopyButtonProps) {
  const { t } = useTranslation('c-rmhladder');
  const { copied, copy } = useClipboard();
  const idleLabel = label ?? t('kit.copy', { defaultValue: 'Copy' });
  const doneLabel = t('kit.copied', { defaultValue: 'Copied' });
  const iconOnly = !children;
  const showToast = toastOnCopy ?? iconOnly;

  const handleClick = async (e: React.MouseEvent<HTMLButtonElement>) => {
    onClick?.(e);
    if (e.defaultPrevented) return;
    const ok = await copy(value);
    if (ok && showToast) toast.success(doneLabel);
  };

  return (
    <Button
      type="button"
      variant={variant}
      size={size ?? (iconOnly ? 'icon-sm' : 'sm')}
      aria-label={iconOnly ? (copied ? doneLabel : idleLabel) : undefined}
      title={iconOnly ? idleLabel : undefined}
      data-copied={copied || undefined}
      onClick={handleClick}
      {...props}
    >
      {copied ? <Check aria-hidden /> : <Icon aria-hidden />}
      {children ? <span>{copied ? doneLabel : children}</span> : null}
      <span className="sr-only" role="status" aria-live="polite">
        {copied ? doneLabel : ''}
      </span>
    </Button>
  );
}
