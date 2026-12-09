import type { Dispatch, RefObject, SetStateAction } from 'react';
import {
  Plus,
  MoreHorizontal,
  BarChart3,
  ImagePlus,
  Coins,
  Type,
  FileText,
  CalendarClock,
  AlertTriangle,
  Smile,
} from 'lucide-react';
import { GifIcon } from '@/components/ui/gif-icon';
import { useTranslation } from 'react-i18next';
import { AnchoredMenu } from '@/components/ui/anchored-menu';
import { MenuItem, MenuSeparator } from '@/components/ui/menu';
import {
  CodeEmbedMenuItem,
  type useCodeEmbedCompose,
} from '@/components/code-embed/CodeEmbedCompose';
import {
  PostsPlusMenuItems,
  type usePostsPlusCompose,
} from '@/components/posts-plus/PostsPlusCompose';
import { TakeMenuItem } from '../TakeCompose';
import { MAX_IMAGES, type AudienceValue, type ReplyControlValue } from './compose-state';
import { COMPOSER_NARROW_ROW_CLASS, ComposerTool } from './ComposerRow';
import { useAudienceOptions, useReplyOptions } from './compose-options';

/**
 * The (+) button and its menu: visibility, replies, content warning, take,
 * code embed, posts-plus, image, GIF, poll, unlock price, formatting help,
 * draft and schedule.
 *
 * In the home composer (`variant="row"`) the trigger is the three dots at the end of the quick actions and the menu is
 * a dropdown under them. A picture, a GIF and a poll have their own buttons in that row, so their rows are left out
 * here (the GIF and poll rows show only under 380px, where those two buttons leave the row), and the emoji picker,
 * which has no button there, gets one.
 *
 * The panel is an AnchoredMenu: it portals to <body> (in place it is trapped
 * inside the page frame's stacking context, so the top bar and the floating
 * chrome paint over it) and it opens on whichever side of the composer has
 * room, rather than being shoved back down the screen by a viewport clamp.
 */
export function ComposeMenu({
  variant,
  anchorRef,
  menuOpen,
  setMenuOpen,
  closeMenu,
  imageInputRef,
  audience,
  replyControl,
  setAudienceOpen,
  setReplyOpen,
  isSensitive,
  setIsSensitive,
  isTake,
  setIsTake,
  codeEmbed,
  postsPlus,
  imageCount,
  onAddGif,
  onAddPoll,
  onAddEmoji,
  setShowPriceModal,
  setShowCheatSheet,
  canSubmit,
  onSaveDraft,
  setShowSchedule,
}: {
  variant: 'box' | 'row';
  /** The trigger, owned by the composer: the GIF and emoji popovers it opens from this menu hang off the same button. */
  anchorRef: RefObject<HTMLButtonElement | null>;
  menuOpen: boolean;
  setMenuOpen: Dispatch<SetStateAction<boolean>>;
  closeMenu: () => void;
  imageInputRef: RefObject<HTMLInputElement | null>;
  audience: AudienceValue;
  replyControl: ReplyControlValue;
  setAudienceOpen: (open: boolean) => void;
  setReplyOpen: (open: boolean) => void;
  isSensitive: boolean;
  setIsSensitive: Dispatch<SetStateAction<boolean>>;
  isTake: boolean;
  setIsTake: Dispatch<SetStateAction<boolean>>;
  codeEmbed: ReturnType<typeof useCodeEmbedCompose>;
  postsPlus: ReturnType<typeof usePostsPlusCompose>;
  imageCount: number;
  onAddGif: () => void;
  onAddPoll: () => void;
  onAddEmoji: () => void;
  setShowPriceModal: (open: boolean) => void;
  setShowCheatSheet: (open: boolean) => void;
  canSubmit: boolean;
  onSaveDraft: () => void;
  setShowSchedule: (show: boolean) => void;
}) {
  const { t } = useTranslation('feed');
  const audienceOptions = useAudienceOptions();
  const replyOptions = useReplyOptions();
  const currentAudience = audienceOptions.find((o) => o.value === audience) ?? audienceOptions[0];
  const CurrentAudienceIcon = currentAudience.icon;
  const currentReply = replyOptions.find((o) => o.value === replyControl) ?? replyOptions[0];
  const CurrentReplyIcon = currentReply.icon;

  return (
    <>
      <ComposerTool
        ref={anchorRef}
        icon={variant === 'row' ? MoreHorizontal : Plus}
        label={
          variant === 'row'
            ? t('compose-post-options', { defaultValue: 'Post options' })
            : t('add-to-post-aria', { defaultValue: 'Add to post' })
        }
        aria-haspopup="menu"
        aria-expanded={menuOpen}
        onClick={() => setMenuOpen((v) => !v)}
      />

      <AnchoredMenu
        open={menuOpen}
        onClose={closeMenu}
        anchorRef={anchorRef}
        label={
          variant === 'row'
            ? t('compose-post-options', { defaultValue: 'Post options' })
            : t('add-to-post-aria', { defaultValue: 'Add to post' })
        }
        side={variant === 'row' ? 'bottom' : 'top'}
        align={variant === 'row' ? 'start' : 'end'}
        className="w-56"
      >
        {/* Post visibility (audience) — opens a picker modal */}
        <MenuItem
          icon={CurrentAudienceIcon}
          hint={currentAudience.label}
          onSelect={() => {
            setAudienceOpen(true);
            setMenuOpen(false);
          }}
        >
          {t('menu-audience', { defaultValue: 'Visibility' })}
        </MenuItem>
        {/* Who can reply — opens a picker modal */}
        <MenuItem
          icon={CurrentReplyIcon}
          hint={currentReply.short}
          onSelect={() => {
            setReplyOpen(true);
            setMenuOpen(false);
          }}
        >
          {t('menu-reply-control', { defaultValue: 'Replies' })}
        </MenuItem>
        {/* Content-warning toggle — flips in place so the check is
 visible; the active pill above mirrors the state. */}
        <MenuItem icon={AlertTriangle} checked={isSensitive} onSelect={() => setIsSensitive((v) => !v)}>
          {t('menu-content-warning', { defaultValue: 'Content warning' })}
        </MenuItem>
        <TakeMenuItem active={isTake} onToggle={() => setIsTake((v) => !v)} />
        <CodeEmbedMenuItem ce={codeEmbed} onPick={() => setMenuOpen(false)} />
        <PostsPlusMenuItems pp={postsPlus} onPick={() => setMenuOpen(false)} />
        <MenuSeparator />
        {variant === 'row' ? (
          <>
            {/* Under 380px the GIF and poll tools leave the row for these two rows (ComposerRow). */}
            <MenuItem
              icon={GifIcon}
              className={COMPOSER_NARROW_ROW_CLASS}
              onSelect={() => {
                setMenuOpen(false);
                onAddGif();
              }}
            >
              {t('menu-add-gif', { defaultValue: 'Add GIF' })}
            </MenuItem>
            <MenuItem
              icon={BarChart3}
              className={COMPOSER_NARROW_ROW_CLASS}
              onSelect={() => {
                onAddPoll();
                setMenuOpen(false);
              }}
            >
              {t('menu-create-poll', { defaultValue: 'Create Poll' })}
            </MenuItem>
            <MenuItem
              icon={Smile}
              onSelect={() => {
                setMenuOpen(false);
                onAddEmoji();
              }}
            >
              {t('emoji-picker-open', { defaultValue: 'Add emoji' })}
            </MenuItem>
          </>
        ) : (
          <>
            <MenuItem
              icon={ImagePlus}
              disabled={imageCount >= MAX_IMAGES}
              title={
                imageCount >= MAX_IMAGES
                  ? t('max-images-title', { defaultValue: 'Maximum 4 images' })
                  : undefined
              }
              onSelect={() => {
                imageInputRef.current?.click();
                setMenuOpen(false);
              }}
            >
              {t('menu-add-image', { defaultValue: 'Add Image' })}
            </MenuItem>
            <MenuItem
              icon={GifIcon}
              onSelect={() => {
                setMenuOpen(false);
                onAddGif();
              }}
            >
              {t('menu-add-gif', { defaultValue: 'Add GIF' })}
            </MenuItem>
            <MenuItem
              icon={BarChart3}
              onSelect={() => {
                onAddPoll();
                setMenuOpen(false);
              }}
            >
              {t('menu-create-poll', { defaultValue: 'Create Poll' })}
            </MenuItem>
          </>
        )}
        <MenuItem
          icon={Coins}
          onSelect={() => {
            setShowPriceModal(true);
            setMenuOpen(false);
          }}
        >
          {t('menu-set-unlock-price', { defaultValue: 'Set unlock price' })}
        </MenuItem>
        <MenuItem
          icon={Type}
          onSelect={() => {
            setShowCheatSheet(true);
            setMenuOpen(false);
          }}
        >
          {t('menu-markdown-cheatsheet', { defaultValue: 'Formatting help' })}
        </MenuItem>
        <MenuSeparator />
        <MenuItem
          icon={FileText}
          disabled={!canSubmit}
          onSelect={() => {
            onSaveDraft();
            setMenuOpen(false);
          }}
        >
          {t('menu-save-draft', { defaultValue: 'Save as draft' })}
        </MenuItem>
        <MenuItem
          icon={CalendarClock}
          disabled={!canSubmit}
          onSelect={() => {
            setShowSchedule(true);
            setMenuOpen(false);
          }}
        >
          {t('menu-schedule', { defaultValue: 'Schedule…' })}
        </MenuItem>
        <MenuItem icon={FileText} href="/drafts" onClick={() => setMenuOpen(false)}>
          {t('menu-view-drafts', { defaultValue: 'View drafts' })}
        </MenuItem>
      </AnchoredMenu>
    </>
  );
}
