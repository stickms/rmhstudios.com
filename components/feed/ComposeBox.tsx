import {
  lazy,
  useState,
  useRef,
  useEffect,
  useLayoutEffect,
  useCallback,
  type KeyboardEvent,
  type RefObject,
} from 'react';
import { BarChart3, ImagePlus, Check } from 'lucide-react';
import { GifIcon } from '@/components/ui/gif-icon';
import { AIGenerateButton } from './AIGenerateButton';
import { AIImageButton } from './AIImageButton';
import { ComposeAssist } from './ComposeAssist';
import { TagSuggest } from './TagSuggest';
import { MentionTextarea } from './MentionTextarea';
import { EmojiPickerButton, EmojiPickerPopover } from '@/components/shared/EmojiPickerButton';
import { useEmojiInsert } from '@/lib/emoji/use-emoji-insert';
import { useSession, useResolvedUser } from '@/components/Providers';
import { ArrivalSuspense } from '@/components/ui/arrive';
import { Button } from '@/components/ui/button';
import { ScheduleControl } from '@/components/ui/schedule-control';
import { useSmartPaste } from '@/hooks/useSmartPaste';
import { MAX_RMHARK_LENGTH } from '@/lib/rmhark-limits';
import { Link } from '@tanstack/react-router';
import { TakeChip } from './TakeCompose';
import { AltTextNotice, useRequireAltText } from './AltTextNotice';
import {
  PostsPlusChips,
  PostsPlusDialogs,
  usePostsPlusCompose,
} from '@/components/posts-plus/PostsPlusCompose';
import {
  CodeEmbedChip,
  CodeEmbedDialog,
  useCodeEmbedCompose,
} from '@/components/code-embed/CodeEmbedCompose';
import { missingAltIndexes } from '@/lib/feed/alt-text';
import { useTranslation } from 'react-i18next';
import {
  readComposeDraft,
  clearComposeDraft,
  useComposeDraftAutosave,
  type ComposeDraft,
} from '@/hooks/useComposeDraft';
import { ComposerAvatar, ContentWarningPill, UnlockPricePill } from './compose/ComposeChips';
import { DraftRestoreBanner } from './compose/DraftRestoreBanner';
import { PollEditor } from './compose/PollEditor';
import { GifAttachment, GifPopover } from './compose/GifAttachment';
import { ImagePreviewStrip } from './compose/ImagePreviewStrip';
import { ComposeMenu } from './compose/ComposeMenu';
import { ComposeAiMenu } from './compose/ComposeAiMenu';
import {
  COMPOSER_FIELD_CLASS,
  ComposerRow,
  COMPOSER_WIDE_TOOL_CLASS,
  ComposerTool,
  useComposerFieldGrow,
  type ComposerFieldHandoff,
  type ComposerOpen,
} from './compose/ComposerRow';
import { HOME_COMPOSER_INPUT_ID } from './home-composer-id';
import { AudiencePickerDialog, ReplyPickerDialog } from './compose/PickerDialogs';
import { AltTextDialog, CheatSheetDialog, UnlockPriceDialog } from './compose/ComposeDialogs';
import { useComposeUploads } from './compose/useComposeUploads';
import { useComposeSubmit } from './compose/useComposeSubmit';
import {
  MAX_IMAGES,
  appendImages,
  buildComposeBody,
  buildOptimisticItem,
  computeCanSubmit,
  counterToneClass,
  emptyPoll,
  isComposerEmpty,
  isGifPostable,
  isPollPostable,
  prependFailedContent,
  removeAt,
  threadBlockedBy,
  type Attachment,
  type AudienceValue,
  type PollDraft,
  type ReplyControlValue,
  type SessionUserShape,
} from './compose/compose-state';

// X1: the "Post as thread" preview + splitter. Mounted only once a draft is
// longer than one post, so it is a separate chunk almost nobody downloads.
const ThreadPostPanel = lazy(() => import('./ThreadPostPanel'));

/**
 * The full composer. It has two looks over one set of state:
 *
 * - `box` (the default): a bordered text well with the AI chips, the counter and the (+) menu under it.
 * - `row`: the home feed's composer, and a community's (`CommunityComposer`, in the same `home-composer` sheet), drawn with the same parts as the light row `HomeComposer` shows before this chunk
 *   is fetched (`compose/ComposerRow`), so the swap from one to the other is not visible. Its options are popovers
 *   and dropdowns hanging off the quick actions; the only things that appear in the composer itself are what the post
 *   carries.
 */
export function ComposeBox({
  communityId,
  requireImageAlt = false,
  onPosted,
  extraBody,
  variant = 'box',
  initialContent = '',
  initialOpen,
  initialFiles,
  fieldHandoff,
}: {
  variant?: 'box' | 'row';
  /** Text the composer starts with: what was typed in the home row before this composer took over. */
  initialContent?: string;
  /** What the home row was pressed for: the options menu, the GIF popover, the poll editor or the AI menu. */
  initialOpen?: ComposerOpen;
  /** Pictures chosen in the home row's own file picker before the composer was fetched; uploaded as it mounts. */
  initialFiles?: File[];
  /** The home row's caret, and whether its field had focus, at the moment this composer replaced it. */
  fieldHandoff?: RefObject<ComposerFieldHandoff | null>;
  communityId?: string;
  /** s07-16: the community needs a description on every image; the submit points at the first one without. */
  requireImageAlt?: boolean;
  onPosted?: (item: any) => void;
  /** Extra fields merged into the create body (community flair / challenge entry). */
  extraBody?: Record<string, unknown>;
} = {}) {
  const [content, setContent] = useState(initialContent);
  const [audience, setAudience] = useState<AudienceValue>('PUBLIC');
  const [replyControl, setReplyControl] = useState<ReplyControlValue>('EVERYONE');
  const [replyOpen, setReplyOpen] = useState(false);
  const [isSensitive, setIsSensitive] = useState(false);
  const [isTake, setIsTake] = useState(false); // X6: readers vote agree/disagree
  const codeEmbed = useCodeEmbedCompose(); // F14 runnable snippet
  const postsPlus = usePostsPlusCompose(); // X8 expiry, X5 series, X4 QOTD tag, Z7 capsule
  const [pollDuration, setPollDuration] = useState(0); // hours; 0 = no limit
  const [unlockPrice, setUnlockPrice] = useState(''); // coins to unlock;''= free
  const [submitting, setSubmitting] = useState(false);
  const [attachment, setAttachment] = useState<Attachment>(initialOpen === 'poll' ? 'poll' : null);
  const [menuOpen, setMenuOpen] = useState(initialOpen === 'menu');
  const [audienceOpen, setAudienceOpen] = useState(false);
  const [poll, setPoll] = useState<PollDraft>(emptyPoll);
  const [gifUrl, setGifUrl] = useState('');
  const {
    imageUrls,
    setImageUrls,
    imageAlts,
    setImageAlts,
    altEditIndex,
    setAltEditIndex,
    imageError,
    setImageError,
    uploadingCount,
    uploadEpochRef,
    uploadImages,
    handleImageFiles,
    explainRejection,
  } = useComposeUploads();
  // The home row hands over the pictures it was given; they upload once, as the composer mounts.
  const initialFilesRef = useRef(initialFiles);
  useEffect(() => {
    const files = initialFilesRef.current;
    initialFilesRef.current = undefined;
    if (files?.length) void uploadImages(files.slice(0, MAX_IMAGES));
    // eslint-disable-next-line react-hooks/exhaustive-deps -- once, on mount
  }, []);
  const [showSchedule, setShowSchedule] = useState(false);
  const [scheduleAt, setScheduleAt] = useState(''); // datetime-local value
  const [savedMsg, setSavedMsg] = useState<string | null>(null);
  const [pendingDraft, setPendingDraft] = useState<ComposeDraft | null>(null);
  const [showPriceModal, setShowPriceModal] = useState(false); // unlock-price popover
  const [showCheatSheet, setShowCheatSheet] = useState(false); // markdown cheat sheet
  // The GIF picker is a popover: open or not is separate from whether a GIF is attached.
  const [gifOpen, setGifOpen] = useState(initialOpen === 'gif');
  // Row look only: the AI menu, the emoji picker (opened from the options menu) and the suggested-tags strip.
  const [aiOpen, setAiOpen] = useState(initialOpen === 'ai');
  const [emojiOpen, setEmojiOpen] = useState(false);
  const [tagsOn, setTagsOn] = useState(false);
  // The description of the chosen GIF (s06-15). Declared last: the characterization suite seeds the states above by ordinal.
  const [gifAlt, setGifAlt] = useState('');
  const [contentWarning, setContentWarning] = useState(''); // s06-16 (declared last so the characterization test's seeded state indexes hold): why the post is warned (optional)
  // In the row, the GIF picker hangs off the GIF button, or off the three dots when it was chosen from their menu (on a
  // narrow phone the GIF button is in that menu, ComposerRow's `COMPOSER_WIDE_TOOL_CLASS`). Declared after the rest so
  // the characterization test's seeded state indexes hold.
  const [gifFromMenu, setGifFromMenu] = useState(false);
  const imageInputRef = useRef<HTMLInputElement>(null);
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const menuBtnRef = useRef<HTMLButtonElement>(null);
  const gifBtnRef = useRef<HTMLButtonElement>(null);
  const row = variant === 'row';
  useComposerFieldGrow(textareaRef, row ? content : '');
  // Taking over from the home row: put the caret where it was, and keep the focus if the field had it, so someone
  // still typing when this chunk arrives carries on in the same place.
  useLayoutEffect(() => {
    const handoff = fieldHandoff?.current;
    const el = textareaRef.current;
    if (!handoff || !el) return;
    el.setSelectionRange(handoff.start, handoff.end);
    if (handoff.focused) el.focus({ preventScroll: true });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- once, as this composer takes over
  }, []);
  const insertEmoji = useEmojiInsert(textareaRef, content, setContent);

  // Autosave the draft text so a refresh/navigation can't eat an unsent post;
  // offer any stored draft back once on mount.
  useComposeDraftAutosave(content, gifUrl, true, gifAlt);
  useEffect(() => {
    setPendingDraft(readComposeDraft());
  }, []);

  const { t } = useTranslation('feed');
  const { data: session } = useSession();
  // Pro and above can generate images. Server re-enforces this.
  const userTier = (session?.user as { tier?: string } | undefined)?.tier;
  const canGenerateImage =
    userTier === 'starter' || userTier === 'pro' || userTier === 'enterprise';
  const { resolved: resolvedUser } = useResolvedUser();
  const remaining = MAX_RMHARK_LENGTH - content.length;

  // Outside-press dismissal, Escape, and focus return all live in AnchoredMenu —
  // they have to, now that the panel is portaled away from this subtree and a
  // "did the press land inside the menu?" test can no longer be a `contains`
  // check on the trigger's wrapper.
  const closeMenu = useCallback(() => setMenuOpen(false), []);
  const closeGif = useCallback(() => setGifOpen(false), []);
  const closeEmoji = useCallback(() => setEmojiOpen(false), []);

  const hasPoll = isPollPostable(attachment, poll, pollDuration);
  const hasGif = isGifPostable(attachment, gifUrl);
  const hasImages = imageUrls.length > 0;
  const hasContent = content.trim().length > 0;
  // X12: with "Require alt text" on, every attached image needs a description.
  const requireAlt = useRequireAltText(hasImages || hasGif);
  const missingAlt = requireAlt ? missingAltIndexes(imageUrls, imageAlts) : [];
  // The same setting asks for a description on a GIF (s06-15); the field under the GIF says so.
  const gifNeedsAlt = requireAlt && hasGif && !gifAlt.trim();
  const canSubmit = computeCanSubmit({
    hasContent,
    hasPoll,
    hasGif,
    hasImages,
    hasCodeEmbed: !!codeEmbed.embed,
    remaining,
    submitting,
    uploadingCount,
    missingAltCount: missingAlt.length + (gifNeedsAlt ? 1 : 0),
  });

  const smartPaste = useSmartPaste({
    onFiles: (files) => void uploadImages(files),
    onRejected: explainRejection,
    selectionRef: textareaRef,
    // Read at gesture time: the number of free slots changes as images attach.
    screen: () => ({ remainingSlots: MAX_IMAGES - imageUrls.length }),
    disabled: submitting,
    // Pasting a URL over selected text links it, the way every editor does.
    onLink: (url, selection) => {
      const el = textareaRef.current;
      if (!el || el.selectionStart === null || el.selectionEnd === null) return;
      const start = el.selectionStart;
      const end = el.selectionEnd;
      const linked = `[${selection}](${url})`;
      setContent((prev) => prev.slice(0, start) + linked + prev.slice(end));
      requestAnimationFrame(() => {
        el.focus();
        const caret = start + linked.length;
        el.setSelectionRange(caret, caret);
      });
    },
  });

  const buildBody = (): Record<string, unknown> =>
    buildComposeBody({
      content,
      hasPoll,
      poll,
      pollDuration,
      hasGif,
      gifUrl,
      gifAlt,
      hasImages,
      imageUrls,
      imageAlts,
      audience,
      isSensitive,
      contentWarning,
      isTake,
      replyControl,
      unlockPrice,
      communityId,
      extraBody,
      featureFields: [postsPlus.bodyFields, codeEmbed.bodyFields],
    });

  const resetForm = () => {
    uploadEpochRef.current += 1;
    clearComposeDraft();
    setContent('');
    setAudience('PUBLIC');
    setReplyControl('EVERYONE');
    setReplyOpen(false);
    setIsSensitive(false);
    setContentWarning('');
    setIsTake(false);
    setUnlockPrice('');
    setAttachment(null);
    setPoll(emptyPoll());
    setGifUrl('');
    setGifAlt('');
    setImageUrls([]);
    setImageAlts([]);
    setAltEditIndex(null);
    setImageError(null);
    setShowSchedule(false);
    setScheduleAt('');
    setShowPriceModal(false);
    setShowCheatSheet(false);
    setTagsOn(false);
    postsPlus.reset();
    codeEmbed.reset();
  };

  // A snapshot of the composer's contents, so an optimistic post that fails to
  // save can be restored into the box for a one-tap retry.
  const snapshotDraft = () => ({
    content,
    audience,
    replyControl,
    isSensitive,
    contentWarning,
    isTake,
    codeEmbed: codeEmbed.embed,
    unlockPrice,
    attachment,
    poll,
    gifUrl,
    gifAlt,
    imageUrls,
    imageAlts,
    postsPlus: { ttl: postsPlus.ttl, series: postsPlus.series },
  });
  const restoreDraft = (d: ReturnType<typeof snapshotDraft>) => {
    setContent(d.content);
    setAudience(d.audience);
    setReplyControl(d.replyControl);
    setIsSensitive(d.isSensitive);
    setContentWarning(d.contentWarning ?? '');
    setIsTake(d.isTake);
    codeEmbed.setEmbed(d.codeEmbed);
    setUnlockPrice(d.unlockPrice);
    setAttachment(d.attachment);
    setPoll(d.poll);
    setGifUrl(d.gifUrl);
    setGifAlt(d.gifAlt ?? '');
    setImageUrls(d.imageUrls);
    setImageAlts(d.imageAlts);
    postsPlus.restore(d.postsPlus);
  };
  // Whether the composer is still as `resetForm` left it. A failed optimistic
  // post restores its draft only into an empty box; if the user has started the
  // next post meanwhile, the failed text is prepended instead of overwriting it.
  const composerEmptyRef = useRef(true);
  useEffect(() => {
    composerEmptyRef.current = isComposerEmpty({
      content,
      attachment,
      imageCount: imageUrls.length,
      gifUrl,
      hasCodeEmbed: !!codeEmbed.embed,
    });
  });
  const restoreFailedDraft = (d: ReturnType<typeof snapshotDraft>) => {
    if (composerEmptyRef.current) {
      restoreDraft(d);
      return;
    }
    if (d.content.trim()) {
      setContent((cur) => prependFailedContent(d.content, cur));
    }
  };

  const { handleSubmit: submitPost, handleThreadPosted, handleSaveScheduled } = useComposeSubmit({
    canSubmit,
    buildBody,
    buildOptimisticItem: (id) =>
      buildOptimisticItem({
        id,
        content,
        sessionUser: session!.user as SessionUserShape,
        resolvedUser: resolvedUser ?? null,
        hasImages,
        imageUrls,
        imageAlts,
        isSensitive,
        contentWarning,
        isTake,
        replyControl,
        hasGif,
        gifUrl,
        gifAlt,
        hasPoll,
        poll,
        unlockPrice,
      }),
    snapshotDraft,
    restoreFailedDraft,
    resetForm,
    onPosted,
    setSubmitting,
    setSavedMsg,
  });

  if (!session) {
    return (
      <div className="relative py-6 text-center">
        <p className="text-sm text-site-text-muted mb-2">
          {t('sign-in-prompt', { defaultValue: 'Sign in to post RMHarks' })}
        </p>
        <Link to="/login" search={{ callbackURL: undefined }}>
          <Button variant="default" size="sm">
            {t('sign-in', { defaultValue: 'Sign in' })}
          </Button>
        </Link>
      </div>
    );
  }

  const rootHandlers = {
    onPaste: smartPaste.onPaste,
    onDragEnter: smartPaste.onDragEnter,
    onDragOver: smartPaste.onDragOver,
    onDragLeave: smartPaste.onDragLeave,
    onDrop: smartPaste.onDrop,
  };

  // Drop hint. `.surface-overlay`: it floats over the composer's own content.
  const dropHint = smartPaste.dragActive && (
    <div className="surface-overlay pointer-events-none absolute inset-0 z-20 flex items-center justify-center">
      <span className="flex items-center gap-2 text-sm font-semibold text-site-text">
        <ImagePlus className="h-4 w-4" aria-hidden />
        {t('drop-images-here', { defaultValue: 'Drop images to attach' })}
      </span>
    </div>
  );

  const draftBanner = pendingDraft && !content && (
    <DraftRestoreBanner
      draft={pendingDraft}
      onRestore={() => {
        setContent(pendingDraft.content);
        if (pendingDraft.gifUrl) {
          // `hasGif` needs the attachment too, or the GIF is restored
          // invisibly and never posted.
          setAttachment('gif');
          setGifUrl(pendingDraft.gifUrl);
          setGifAlt(pendingDraft.gifAlt ?? '');
        }
        setPendingDraft(null);
      }}
      onDiscard={() => {
        clearComposeDraft();
        setPendingDraft(null);
      }}
    />
  );

  // s07-16: the Post button stays enabled; with an undescribed image the press focuses that image's describe control.
  const communityAltNeeded = requireImageAlt ? missingAltIndexes(imageUrls, imageAlts) : [];
  const handleSubmit = () => {
    const first = communityAltNeeded[0];
    if (first !== undefined) {
      document.getElementById(`compose-image-alt-${first}`)?.focus();
      return;
    }
    if (requireImageAlt && hasGif && !gifAlt.trim()) {
      document.querySelector<HTMLElement>('[data-gif-alt-input]')?.focus();
      return;
    }
    submitPost();
  };

  const submitOnModEnter = (e: KeyboardEvent) => {
    if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) handleSubmit();
  };

  const addPoll = () => {
    setAttachment('poll');
    setGifUrl('');
    setGifAlt('');
  };

  // What the post carries, under the field in both looks: the thread offer, the active options' chips, the poll
  // editor, the chosen GIF, the pictures, the schedule panel.
  const attachments = (
    <>
      {remaining < 0 && !communityId && (
        <ArrivalSuspense>
          <ThreadPostPanel
            content={content}
            blockedBy={threadBlockedBy({
              hasImages,
              hasGif,
              hasPoll,
              audience,
              isSensitive,
              replyControl,
              unlockPrice,
            })}
            onPosted={handleThreadPosted}
          />
        </ArrivalSuspense>
      )}

      {parseInt(unlockPrice, 10) > 0 && (
        <UnlockPricePill price={parseInt(unlockPrice, 10)} onEdit={() => setShowPriceModal(true)} />
      )}

      {isSensitive && (
        <ContentWarningPill
          reason={contentWarning}
          onReasonChange={setContentWarning}
          onRemove={() => {
            setIsSensitive(false);
            setContentWarning('');
          }}
        />
      )}

      {isTake && <TakeChip onRemove={() => setIsTake(false)} />}
      <CodeEmbedChip ce={codeEmbed} />
      <PostsPlusChips pp={postsPlus} />

      {/* Poll creator */}
      {attachment === 'poll' && (
        <PollEditor
          poll={poll}
          setPoll={setPoll}
          pollDuration={pollDuration}
          setPollDuration={setPollDuration}
          onRemove={() => {
            setAttachment(null);
            setPoll(emptyPoll());
          }}
        />
      )}

      {/* The chosen GIF. Choosing one is the popover's job (GifPopover, below). */}
      {hasGif && (
        <GifAttachment
          gifUrl={gifUrl.trim()}
          gifAlt={gifAlt}
          onGifAltChange={setGifAlt}
          altRequired={requireAlt || (requireImageAlt && !gifAlt.trim())}
          onRemove={() => {
            setAttachment(null);
            setGifUrl('');
            setGifAlt('');
          }}
        />
      )}

      {/* Uploaded image preview strip */}
      {imageUrls.length > 0 && (
        <ImagePreviewStrip
          imageUrls={imageUrls}
          imageAlts={imageAlts}
          needed={communityAltNeeded}
          onEditAlt={setAltEditIndex}
          onRemove={(i) => {
            setImageUrls((prev) => removeAt(prev, i));
            setImageAlts((prev) => removeAt(prev, i));
          }}
        />
      )}
      <AltTextNotice missing={missingAlt} onFix={setAltEditIndex} />
      {imageError && <p className="text-xs text-site-danger mt-1">{imageError}</p>}

      {/* Schedule panel — the shared control (B17), so the community composer
 and the drafts list get the same field, the same zone label and the
 same "must be in the future" refusal without a second copy. */}
      {showSchedule && (
        <ScheduleControl
          className="mt-2"
          value={scheduleAt}
          onChange={setScheduleAt}
          disabled={!canSubmit}
          submitting={submitting}
          onSubmit={(iso) => handleSaveScheduled(iso)}
          onCancel={() => {
            setShowSchedule(false);
            setScheduleAt('');
          }}
        />
      )}
    </>
  );

  const fileInput = (
    <input
      aria-label={t('field-attach-images', { defaultValue: 'Attach images' })}
      ref={imageInputRef}
      type="file"
      accept="image/png,image/jpeg,image/gif,image/webp"
      multiple
      className="hidden"
      onChange={(e) => handleImageFiles(e.target.files)}
    />
  );

  const savedNote = savedMsg && (
    <p className="mt-2 inline-flex items-center gap-1 text-xs text-site-accent">
      <Check className="h-3.5 w-3.5" /> {savedMsg}
    </p>
  );

  const menu = (
    <ComposeMenu
      variant={variant}
      anchorRef={menuBtnRef}
      menuOpen={menuOpen}
      setMenuOpen={setMenuOpen}
      closeMenu={closeMenu}
      imageInputRef={imageInputRef}
      audience={audience}
      replyControl={replyControl}
      setAudienceOpen={setAudienceOpen}
      setReplyOpen={setReplyOpen}
      isSensitive={isSensitive}
      setIsSensitive={setIsSensitive}
      isTake={isTake}
      setIsTake={setIsTake}
      codeEmbed={codeEmbed}
      postsPlus={postsPlus}
      imageCount={imageUrls.length}
      onAddGif={() => {
        setGifFromMenu(true);
        setGifOpen(true);
      }}
      onAddPoll={addPoll}
      onAddEmoji={() => setEmojiOpen(true)}
      setShowPriceModal={setShowPriceModal}
      setShowCheatSheet={setShowCheatSheet}
      canSubmit={canSubmit}
      onSaveDraft={() => handleSaveScheduled(null)}
      setShowSchedule={setShowSchedule}
    />
  );

  const dialogs = (
    <>
      {/* The GIF picker: a popover off the GIF quick action (row) or the (+) button (box). */}
      <GifPopover
        open={gifOpen}
        onClose={closeGif}
        anchorRef={row && !gifFromMenu ? gifBtnRef : menuBtnRef}
        onSelect={({ url, description }) => {
          setAttachment('gif');
          setGifUrl(url);
          setGifAlt(description);
          setPoll(emptyPoll());
        }}
      />

      <CodeEmbedDialog ce={codeEmbed} />
      <PostsPlusDialogs
        pp={postsPlus}
        getBody={buildBody}
        canSubmit={canSubmit}
        onSealed={resetForm}
      />

      {/* Post visibility (audience) picker — opened from the (+) menu */}
      {audienceOpen && (
        <AudiencePickerDialog
          audience={audience}
          onSelect={setAudience}
          onClose={() => setAudienceOpen(false)}
        />
      )}

      {/* Who-can-reply picker — opened from the (+) menu */}
      {replyOpen && (
        <ReplyPickerDialog
          replyControl={replyControl}
          onSelect={setReplyControl}
          onClose={() => setReplyOpen(false)}
        />
      )}

      {/* Unlock-price popover — opened from the (+) menu */}
      {showPriceModal && (
        <UnlockPriceDialog
          unlockPrice={unlockPrice}
          setUnlockPrice={setUnlockPrice}
          onClose={() => setShowPriceModal(false)}
        />
      )}

      {/* Markdown cheat sheet — opened from the (+) menu */}
      {showCheatSheet && <CheatSheetDialog onClose={() => setShowCheatSheet(false)} />}

      {/* Image alt-text editor — opened from the ALT pill on a preview image */}
      {altEditIndex !== null && imageUrls[altEditIndex] && (
        <AltTextDialog
          imageUrl={imageUrls[altEditIndex]}
          imageAlts={imageAlts}
          index={altEditIndex}
          setImageAlts={setImageAlts}
          onClose={() => setAltEditIndex(null)}
        />
      )}
    </>
  );

  if (row) {
    return (
      <ComposerRow
        image={resolvedUser?.image || session.user.image || null}
        name={resolvedUser?.name || session.user.name || null}
        {...rootHandlers}
        field={
          <MentionTextarea
            ref={textareaRef}
            id={HOME_COMPOSER_INPUT_ID}
            value={content}
            onChange={setContent}
            placeholder={t('compose-prompt-home', { defaultValue: 'What are you making today?' })}
            aria-label={t('compose-prompt-home', { defaultValue: 'What are you making today?' })}
            rows={1}
            // A community post cannot become a thread, so its field stops at the limit (X1, as the box did).
            maxLength={communityId ? MAX_RMHARK_LENGTH : undefined}
            className={COMPOSER_FIELD_CLASS}
            onKeyDown={submitOnModEnter}
          />
        }
        tools={
          <>
            {fileInput}
            <ComposerTool
              icon={ImagePlus}
              label={t('menu-add-image', { defaultValue: 'Add Image' })}
              disabled={imageUrls.length >= MAX_IMAGES}
              onClick={() => imageInputRef.current?.click()}
            />
            <ComposerTool
              ref={gifBtnRef}
              icon={GifIcon}
              label={t('menu-add-gif', { defaultValue: 'Add GIF' })}
              aria-haspopup="dialog"
              aria-expanded={gifOpen}
              className={COMPOSER_WIDE_TOOL_CLASS}
              onClick={() => {
                setGifFromMenu(false);
                setGifOpen((v) => !v);
              }}
            />
            <ComposerTool
              icon={BarChart3}
              label={t('menu-create-poll', { defaultValue: 'Create Poll' })}
              className={COMPOSER_WIDE_TOOL_CLASS}
              onClick={addPoll}
            />
            <ComposeAiMenu
              open={aiOpen}
              setOpen={setAiOpen}
              content={content}
              setContent={setContent}
              imageLocked={!canGenerateImage}
              imagesFull={imageUrls.length >= MAX_IMAGES}
              onImage={(url) => setImageUrls((prev) => appendImages(prev, [url]))}
              tagsOn={tagsOn}
              setTagsOn={setTagsOn}
            />
            {menu}
          </>
        }
        post={
          <>
            {/* The counter, once it matters: the last 20 characters, and past the limit. */}
            {remaining <= 20 && (
              <span className={`t-meta me-3 ${counterToneClass(remaining)}`}>{remaining}</span>
            )}
            <Button type="button" variant="primary" size="compact" disabled={!canSubmit} onClick={handleSubmit}>
              {t('post-button', { defaultValue: 'Post' })}
            </Button>
          </>
        }
        footer={
          <>
            {savedNote}
            {draftBanner}
            {dropHint}
            <EmojiPickerPopover
              open={emojiOpen}
              onClose={closeEmoji}
              anchorRef={menuBtnRef}
              side="bottom"
              onSelect={insertEmoji}
            />
            {dialogs}
          </>
        }
      >
        {tagsOn && <TagSuggest value={content} onChange={setContent} />}
        {attachments}
      </ComposerRow>
    );
  }

  return (
    <div className="relative px-4 py-3" {...rootHandlers}>
      {dropHint}
      {draftBanner}
      <div className="flex gap-3">
        {/* Avatar */}
        <ComposerAvatar
          image={resolvedUser?.image || session.user.image}
          name={resolvedUser?.name || session.user.name}
        />

        {/* Compose area */}
        <div className="flex-1 min-w-0">
          <MentionTextarea
            aria-label={t('compose-placeholder', { defaultValue: "What's on your mind?" })}
            ref={textareaRef}
            id="compose-box"
            value={content}
            onChange={setContent}
            placeholder={t('compose-placeholder', { defaultValue: "What's on your mind?" })}
            rows={3}
            // X1: no hard cap outside communities — a longer draft is offered as a
            // thread below, and the Post button stays blocked while it is over the
            // limit, so an over-length single post still cannot be sent.
            maxLength={communityId ? MAX_RMHARK_LENGTH : undefined}
            // Recessed text well (§8.3): .surface-field carries the border, radius and
            // inner shadow; accent border on focus is the input affordance.
            // `block`: a textarea is inline-block by default, so its wrapper
            // reserved ~6px of baseline descender space under it — a gap nobody
            // meant, and the last 6px of layout shift when this composer replaced
            // its placeholder (which has no wrapper) on the feed.
            className="block w-full surface-field text-site-text placeholder:text-site-text-muted text-base resize-none px-3 py-2 outline-none transition-colors focus:border-site-accent"
            onKeyDown={submitOnModEnter}
          />

          <ComposeAssist value={content} onChange={setContent} />

          <TagSuggest value={content} onChange={setContent} />

          {attachments}
          {fileInput}
          {savedNote}

          <div className="flex items-center justify-between mt-2">
            <div className="flex items-center gap-2">
              {/* Character counter */}
              <span className={`text-xs font-mono ${counterToneClass(remaining)}`}>
                {remaining}
              </span>
            </div>

            <div className="flex items-center gap-1.5">
              {/* AI draft button */}
              <AIGenerateButton
                request={{ mode: 'post', draft: content }}
                onGenerated={(text) => setContent(text)}
                title={t('ai-generate-title', { defaultValue: 'Generate a reply with AI' })}
              />

              {/* AI image button — locked (greyed + upgrade nudge) below Pro */}
              <AIImageButton
                draft={content}
                locked={!canGenerateImage}
                disabled={imageUrls.length >= MAX_IMAGES}
                onGenerated={(url) => setImageUrls((prev) => appendImages(prev, [url]))}
              />

              {/* Emoji picker — sits next to the GIF/poll (+) menu */}
              <EmojiPickerButton direction="down" onSelect={insertEmoji} />

              {/* Plus button — image upload, GIF, poll, draft, schedule. */}
              {menu}

              <Button variant="default" size="compact" disabled={!canSubmit} onClick={handleSubmit}>
                {submitting
                  ? t('posting', { defaultValue: 'Posting…' })
                  : t('post-button', { defaultValue: 'Post' })}
              </Button>
            </div>
          </div>
        </div>
      </div>

      {dialogs}
    </div>
  );
}
