import { useRef, useState } from 'react';
import { Copy, Flag, LogOut, MoreHorizontal, Trash2, UserPlus } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { AnchoredMenu } from '@/components/ui/anchored-menu';
import { Button } from '@/components/ui/button';
import { MenuItem } from '@/components/ui/menu';
import { setName } from './bingo-labels';

/** What can be done with one set. A caller passes only what this visitor may do. */
export function BingoSetMenu({
  title,
  className,
  onShare,
  onCopy,
  onLeave,
  onReport,
  onDelete,
}: {
  title: string;
  className?: string;
  onShare?: (() => void) | undefined;
  onCopy?: (() => void) | undefined;
  onLeave?: (() => void) | undefined;
  onReport?: (() => void) | undefined;
  onDelete?: (() => void) | undefined;
}) {
  const { t } = useTranslation('toolbox');
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const pick = (act: () => void) => () => {
    setOpen(false);
    act();
  };
  return (
    <>
      <Button
        ref={trigger}
        variant="ghost"
        size="icon-sm"
        className={className}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={t('bingo-menu', { defaultValue: 'Actions for {{name}}', name: setName(t, title) })}
        onClick={() => setOpen((now) => !now)}
      >
        <MoreHorizontal aria-hidden />
      </Button>
      <AnchoredMenu
        open={open}
        onClose={() => setOpen(false)}
        anchorRef={trigger}
        align="end"
        label={t('bingo-menu-panel', { defaultValue: 'Set actions' })}
        className="w-52"
      >
        {onShare && (
          <MenuItem icon={UserPlus} onSelect={pick(onShare)}>
            {t('bingo-share', { defaultValue: 'Share' })}
          </MenuItem>
        )}
        {onCopy && (
          <MenuItem icon={Copy} onSelect={pick(onCopy)}>
            {t('bingo-make-copy', { defaultValue: 'Make a copy' })}
          </MenuItem>
        )}
        {onReport && (
          <MenuItem icon={Flag} onSelect={pick(onReport)}>
            {t('bingo-report', { defaultValue: 'Report' })}
          </MenuItem>
        )}
        {onLeave && (
          <MenuItem icon={LogOut} onSelect={pick(onLeave)}>
            {t('bingo-leave', { defaultValue: 'Leave set' })}
          </MenuItem>
        )}
        {onDelete && (
          <MenuItem icon={Trash2} tone="danger" onSelect={pick(onDelete)}>
            {t('bingo-delete', { defaultValue: 'Delete set' })}
          </MenuItem>
        )}
      </AnchoredMenu>
    </>
  );
}
